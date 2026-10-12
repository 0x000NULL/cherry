//! cherry-ffi against CORE-ABI (v1.0, v1.1 and Cherry's mapping in docs/ffi-v1.3.md), on Cherry's
//! own MIT test ROMs (tests/roms/bin): no commercial carts.

use std::ffi::CString;
use std::ptr::{null, null_mut};

use cherry_ffi::*;

fn rom(name: &str) -> Vec<u8> {
    std::fs::read(cherry_test::own_rom(name)).unwrap()
}

fn create(bytes: &[u8]) -> *mut FbCore {
    let mut st = FbStatus::ErrPanic;
    let c = unsafe { fb_cherry_create(bytes.as_ptr(), bytes.len(), null(), 0, &mut st) };
    assert_eq!(st, FbStatus::Ok);
    assert!(!c.is_null());
    c
}

fn create_named(bytes: &[u8], name: &str) -> *mut FbCore {
    let mut st = FbStatus::ErrPanic;
    let name = CString::new(name).unwrap();
    let c = unsafe { fb_cherry_create_named(bytes.as_ptr(), bytes.len(), name.as_ptr(), &mut st) };
    assert_eq!(st, FbStatus::Ok);
    c
}

fn frames(c: *mut FbCore, n: u32) {
    for _ in 0..n {
        assert_eq!(unsafe { fb_cherry_run_frame(c) }, FbStatus::Ok);
    }
}

fn size(c: *const FbCore) -> (u32, u32) {
    let (mut w, mut h) = (0, 0);
    unsafe { fb_cherry_frame_size(c, &mut w, &mut h) };
    (w, h)
}

/// The current frame's bytes.
fn picture(c: *const FbCore) -> Vec<u8> {
    let (w, h) = size(c);
    let p = unsafe { fb_cherry_framebuffer(c) };
    unsafe { std::slice::from_raw_parts(p, (w * h * 4) as usize) }.to_vec()
}

fn save(c: *mut FbCore) -> Vec<u8> {
    let (mut p, mut n) = (null_mut(), 0);
    assert_eq!(unsafe { fb_cherry_state_save(c, &mut p, &mut n) }, FbStatus::Ok);
    let v = unsafe { std::slice::from_raw_parts(p, n) }.to_vec();
    unsafe { fb_cherry_buffer_free(p, n) };
    v
}

fn load(c: *mut FbCore, s: &[u8]) -> FbStatus {
    unsafe { fb_cherry_state_load(c, s.as_ptr(), s.len()) }
}

fn destroy(c: *mut FbCore) {
    unsafe { fb_cherry_destroy(c) };
}

/// The ABI golden: hello.sms through fb_cherry_create, 60 frames, no input; FNV-1a 64 of the
/// 256 x 224 x 4 framebuffer bytes (review pending: docs/ffi-v1.3.md).
const GOLDEN: u64 = 0;

#[test]
fn versions() {
    assert_eq!(fb_cherry_abi_version(), 1);
    assert_eq!(fb_cherry_abi_minor(), 3);
}

#[test]
fn the_golden() {
    let c = create(&rom("hello"));
    frames(c, 60);
    assert_eq!(size(c), (256, 224));
    let pic = picture(c);
    assert!(pic.chunks(4).all(|p| p[3] == 0xFF), "A = 255");
    let fnv = fnv1a(&pic);
    eprintln!("hello.sms @60: FNV-1a 64 {fnv:016x}");
    if let Some(dir) = std::env::var_os("CHERRY_FFI_DUMP") {
        let f = std::fs::File::create(std::path::Path::new(&dir).join("ffi-hello-60.png")).unwrap();
        let mut enc = png::Encoder::new(f, 256, 224);
        enc.set_color(png::ColorType::Rgba);
        enc.write_header().unwrap().write_image_data(&pic).unwrap();
    }
    // golden.toml's reviewed hello @60, between 16-line bands of the border colour
    let m = machine(unsafe { &*c });
    assert_eq!(format!("{:016x}", cherry_test::frame_hash(m)), "ffe83157e1b67e01");
    let (_, _, vdp) = cherry_test::picture(m);
    assert_eq!(&pic[16 * 1024..208 * 1024], &vdp[..], "the VDP's 192 lines, 16 down");
    let b = m.border();
    let border = [(b >> 16) as u8, (b >> 8) as u8, b as u8, 0xFF];
    assert!(pic[..16 * 1024].chunks(4).chain(pic[208 * 1024..].chunks(4)).all(|p| p == border), "the bands");
    if GOLDEN != 0 {
        assert_eq!(fnv, GOLDEN);
    }
    destroy(c);
}

#[test]
fn info_and_display() {
    let sms = create(&rom("hello"));
    let i = unsafe { fb_cherry_info(sms) };
    assert_eq!(i, FbInfo { width: 256, height: 224, fps_num: 3_579_545, fps_den: 59_736, sample_rate: 48_000, ports: 2 });
    let d = unsafe { fb_cherry_display(sms) };
    let want = FbDisplay { base_width: 256, base_height: 224, max_width: 256, max_height: 224, tv_par_num: 8, tv_par_den: 7, flags: 0 };
    assert_eq!(d, want);
    let gg = create_named(&rom("hello"), "hello.gg");
    assert_eq!(unsafe { fb_cherry_info(gg) }.width, 160);
    assert_eq!(unsafe { fb_cherry_info(gg) }.ports, 1);
    let d = unsafe { fb_cherry_display(gg) };
    assert_eq!(d, FbDisplay { base_width: 160, base_height: 144, max_width: 160, max_height: 144, tv_par_num: 1, tv_par_den: 1, flags: 0 });
    frames(gg, 2);
    assert_eq!(size(gg), (160, 144));
    destroy(sms);
    destroy(gg);
}

#[test]
fn images_refused() {
    for (bytes, want) in [
        (vec![], FbStatus::ErrArg),
        (vec![0u8; 0x1000], FbStatus::ErrRom),
        (vec![0u8; 0x2001], FbStatus::ErrRom),
        (vec![0u8; (4 << 20) + 0x2000], FbStatus::ErrRom),
    ] {
        let mut st = FbStatus::Ok;
        let ptr = if bytes.is_empty() { null() } else { bytes.as_ptr() };
        let c = unsafe { fb_cherry_create(ptr, bytes.len(), null(), 0, &mut st) };
        assert!(c.is_null());
        assert_eq!(st, want, "{} bytes", bytes.len());
    }
    // a NULL status pointer is fine
    assert!(unsafe { fb_cherry_create(null(), 0, null(), 0, null_mut()) }.is_null());
}

#[test]
fn the_name_picks_system_and_region() {
    let jp = create_named(&rom("hello"), "dir/Hello (Japan).sms");
    let m = machine(unsafe { &*jp });
    assert!(m.bus.fm.is_some(), "a Japanese Master System has the FM unit");
    let us = create_named(&rom("hello"), "Hello (USA).SMS");
    assert!(machine(unsafe { &*us }).bus.fm.is_none());
    let gg = create_named(&rom("hello"), "Hello (World).GG");
    assert_eq!(unsafe { fb_cherry_info(gg) }.width, 160);
    // NULL name: the header decides (hello's says export Master System)
    let mut st = FbStatus::ErrPanic;
    let c = unsafe { fb_cherry_create_named(rom("hello").as_ptr(), 0x8000, null(), &mut st) };
    assert_eq!((st, unsafe { fb_cherry_info(c) }.width), (FbStatus::Ok, 256));
    for c in [jp, us, gg, c] {
        destroy(c);
    }
}

#[test]
fn audio_is_paced_by_the_cpu_clock() {
    // read after every frame, as the apps do
    let c = create(&rom("psgtest"));
    let mut buf = vec![0i16; 2 * 4096];
    let mut got = Vec::new();
    for _ in 0..60 {
        frames(c, 1);
        let n = unsafe { fb_cherry_audio_read(c, buf.as_mut_ptr(), 4096) };
        got.extend_from_slice(&buf[..2 * n]);
    }
    assert_eq!(unsafe { fb_cherry_audio_read(c, buf.as_mut_ptr(), 4096) }, 0, "all read");
    let cycles = machine(unsafe { &*c }).bus.cycles as f64;
    let want = cycles * 48_000.0 / 3_579_545.0;
    let n = got.len() as f64 / 2.0;
    assert!((n - want).abs() <= 1.0, "{n} frames for {want:.1}");
    assert!((n - 48_000.0).abs() / 48_000.0 < 0.02, "about a second");
    assert!(got[got.len() / 2..].iter().any(|&s| s.abs() > 1000), "psgtest's tone is heard");
    // unread audio stops at 200 ms
    frames(c, 60);
    assert_eq!(unsafe { fb_cherry_audio_read(c, buf.as_mut_ptr(), 4096) }, 4096);
    let mut left = 4096;
    let mut total = 4096;
    while left == 4096 {
        left = unsafe { fb_cherry_audio_read(c, buf.as_mut_ptr(), 4096) };
        total += left;
    }
    assert_eq!(total, AUDIO_CAP);
    destroy(c);
}

#[test]
fn the_224_line_mode_fills_the_same_frame() {
    let c = create(&rom("hello"));
    frames(c, 60);
    let ptr = unsafe { fb_cherry_framebuffer(c) };
    let banded = picture(c);
    // Mode 4 with M2 (register 0 bit 1) and M1 (register 1 bit 4): the 224-line mode
    let m = machine_mut(unsafe { &mut *c });
    m.bus.vdp.regs[0] |= 0x02;
    m.bus.vdp.regs[1] |= 0x10;
    frames(c, 2);
    assert_eq!(machine(unsafe { &*c }).frame_size(), (256, 224));
    assert_eq!(size(c), (256, 224), "the same frame size");
    assert_eq!(unsafe { fb_cherry_framebuffer(c) }, ptr, "the pointer never moves");
    // the VDP's 224 lines from the top: line 0 is the VDP's line 0, no band
    let (_, _, vdp) = cherry_test::picture(machine(unsafe { &*c }));
    assert!(picture(c) == vdp, "the VDP's 224 lines");
    assert!(picture(c) != banded, "no bands");
    destroy(c);
}

#[test]
fn buttons_reach_the_pads() {
    let c = create(&rom("hello"));
    unsafe { fb_cherry_set_input(c, 0, 1 | 1 << 6) }; // A, Up
    unsafe { fb_cherry_set_input(c, 1, 2 | 1 << 4) }; // B, Right
    unsafe { fb_cherry_set_input(c, 2, 0xFFF) }; // no port 2
    let m = machine(unsafe { &*c });
    use cherry_core::bus::button;
    assert_eq!(m.bus.pads, [button::B2 | button::UP, button::B1 | button::RIGHT]);
    // host inputs survive reset and a state load
    let s = save(c);
    assert_eq!(unsafe { fb_cherry_reset(c) }, FbStatus::Ok);
    assert_eq!(machine(unsafe { &*c }).bus.pads[0], button::B2 | button::UP);
    unsafe { fb_cherry_set_input(c, 0, 1 << 7) };
    assert_eq!(load(c, &s), FbStatus::Ok);
    assert_eq!(machine(unsafe { &*c }).bus.pads[0], button::DOWN);
    destroy(c);
    // the Game Gear's Start is port 0's Start; port 1 is not plugged in
    let gg = create_named(&rom("hello"), "hello.gg");
    unsafe { fb_cherry_set_input(gg, 0, 1 << 3) };
    unsafe { fb_cherry_set_input(gg, 1, 0xFF) };
    let m = machine(unsafe { &*gg });
    assert!(m.bus.start);
    assert_eq!(m.bus.pads[1], 0);
    destroy(gg);
}

#[test]
fn reset_boots_the_same_picture() {
    let c = create(&rom("hello"));
    frames(c, 60);
    let first = picture(c);
    assert_eq!(unsafe { fb_cherry_reset(c) }, FbStatus::Ok);
    frames(c, 60);
    assert_eq!(picture(c), first);
    destroy(c);
}

#[test]
fn states_round_trip_and_refuse_strangers() {
    let c = create(&rom("vdptest"));
    frames(c, 60);
    let s = save(c);
    assert_eq!(&s[..4], b"CHRY");
    frames(c, 60);
    let after = picture(c);
    assert_eq!(load(c, &s), FbStatus::Ok);
    frames(c, 60);
    assert_eq!(picture(c), after, "the same frames again");
    // another cart's state, another version, garbage, truncated: refused, nothing changes
    let other = create(&rom("hello"));
    frames(other, 10);
    let foreign = save(other);
    let mut old = s.clone();
    old[4..8].copy_from_slice(&(STATE_VERSION - 1).to_le_bytes());
    let before = picture(c);
    let cycles = machine(unsafe { &*c }).bus.cycles;
    for bad in [&foreign[..], &old[..], &[1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17][..], &s[..s.len() / 2]] {
        assert_eq!(load(c, bad), FbStatus::ErrState);
    }
    assert_eq!((picture(c), machine(unsafe { &*c }).bus.cycles), (before, cycles));
    destroy(c);
    destroy(other);
}

#[test]
fn cart_ram_and_states() {
    let c = create(&rom("hello"));
    assert_eq!(unsafe { fb_cherry_sram_size(c) }, 32768);
    let mut buf = vec![0u8; 32768];
    assert_eq!(unsafe { fb_cherry_sram_write(c, buf.as_ptr(), 8192) }, FbStatus::ErrSave);
    assert_eq!(unsafe { fb_cherry_sram_write(c, null(), 32768) }, FbStatus::ErrArg);
    buf[0] = 0x5A;
    buf[32767] = 0xA5;
    assert_eq!(unsafe { fb_cherry_sram_write(c, buf.as_ptr(), 32768) }, FbStatus::Ok);
    assert!(!unsafe { fb_cherry_sram_dirty(c) });
    let mut out = vec![0u8; 40000];
    assert_eq!(unsafe { fb_cherry_sram_read(c, out.as_mut_ptr(), out.len()) }, 32768);
    assert_eq!(&out[..32768], &buf[..]);
    // the game writes cart RAM: dirty until the app reads it
    frames(c, 1);
    let m = machine_mut(unsafe { &mut *c });
    m.bus.cart_ram[1] = 0x11;
    m.bus.cart_ram_dirty = true;
    frames(c, 1);
    assert!(unsafe { fb_cherry_sram_dirty(c) });
    unsafe { fb_cherry_sram_read(c, out.as_mut_ptr(), 32768) };
    assert!(!unsafe { fb_cherry_sram_dirty(c) });
    // a state holds cart RAM: loading it rolls cart RAM back, and says so
    let s = save(c);
    machine_mut(unsafe { &mut *c }).bus.cart_ram[2] = 0x22;
    assert_eq!(load(c, &s), FbStatus::Ok);
    assert_eq!(machine(unsafe { &*c }).bus.cart_ram[2], 0, "rolled back");
    assert!(unsafe { fb_cherry_sram_dirty(c) });
    unsafe { fb_cherry_sram_read(c, out.as_mut_ptr(), 32768) };
    // a reset keeps cart RAM
    assert_eq!(unsafe { fb_cherry_reset(c) }, FbStatus::Ok);
    assert_eq!(machine(unsafe { &*c }).bus.cart_ram[..2], [0x5A, 0x11]);
    // the same state again changes nothing: not dirty
    assert_eq!(load(c, &s), FbStatus::Ok);
    assert!(!unsafe { fb_cherry_sram_dirty(c) });
    destroy(c);
}

#[test]
fn null_safety() {
    let n: *mut FbCore = null_mut();
    unsafe {
        fb_cherry_destroy(n);
        assert_eq!(fb_cherry_info(n), FbInfo::default());
        assert_eq!(fb_cherry_display(n), FbDisplay::default());
        let (mut w, mut h) = (9, 9);
        fb_cherry_frame_size(n, &mut w, &mut h);
        assert_eq!((w, h), (0, 0));
        fb_cherry_frame_size(n, null_mut(), null_mut());
        assert_eq!(fb_cherry_reset(n), FbStatus::ErrArg);
        assert_eq!(fb_cherry_run_frame(n), FbStatus::ErrArg);
        assert!(fb_cherry_framebuffer(n).is_null());
        let mut a = [0i16; 8];
        assert_eq!(fb_cherry_audio_read(n, a.as_mut_ptr(), 4), 0);
        fb_cherry_set_input(n, 0, 1);
        assert_eq!(fb_cherry_sram_size(n), 0);
        let mut b = [0u8; 8];
        assert_eq!(fb_cherry_sram_read(n, b.as_mut_ptr(), 8), 0);
        assert_eq!(fb_cherry_sram_write(n, b.as_ptr(), 8), FbStatus::ErrArg);
        assert!(!fb_cherry_sram_dirty(n));
        let (mut p, mut len) = (null_mut(), 0);
        assert_eq!(fb_cherry_state_save(n, &mut p, &mut len), FbStatus::ErrArg);
        assert_eq!(fb_cherry_state_load(n, b.as_ptr(), 8), FbStatus::ErrArg);
        fb_cherry_buffer_free(null_mut(), 0);
        assert!(fb_cherry_create_named(null(), 0, null(), null_mut()).is_null());
        // a live core with NULL arguments
        let c = create(&rom("hello"));
        assert_eq!(fb_cherry_audio_read(c, null_mut(), 4), 0);
        assert_eq!(fb_cherry_sram_read(c, null_mut(), 4), 0);
        assert_eq!(fb_cherry_state_save(c, null_mut(), &mut len), FbStatus::ErrArg);
        assert_eq!(fb_cherry_state_load(c, null(), 4), FbStatus::ErrArg);
        destroy(c);
    }
}
