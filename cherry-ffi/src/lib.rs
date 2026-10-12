//! Cherry's C ABI for the Fruit Basket mobile apps: `fb_cherry_*`, as specified by
//! fruit-basket-ios `docs/CORE-ABI.md`: all of v1.0 and v1.1, nothing of v1.2 (one screen, no
//! touch, no lid) and none of v1.3's PlayStation calls, plus one Cherry extra
//! (`fb_cherry_create_named`: the file name picks the system and region, as on the desktop). The
//! mapping is `docs/ffi-v1.3.md`. This crate is an rlib; each app's one native library links it.
//! Never add frontend dependencies here: it must build for aarch64-apple-ios(-sim) and
//! aarch64-linux-android.
//!
//! Every function accepts a NULL core and returns an error or zero. No panic crosses the
//! boundary: each body runs under `catch_unwind`, and a panic poisons the core, so every later
//! call returns `FB_ERR_PANIC` or zero until `fb_cherry_destroy`.
//!
//! The frame is the picture as a TV shows it (cherry-core `Sms::screen_size`): a Master System's
//! always 256 x 224 (a 192-line game centred between 16-line bands of the border colour, a
//! 224-line one filling it), a Game Gear's its 160 x 144 window; converted here once per frame
//! into a buffer whose pointer never moves. Sound: the PSG (and the YM2413 on a Japanese
//! Master System) resampled by cherry-core straight to 48 kHz, paced by the CPU clock.
//!
//! # Safety
//!
//! The functions are `unsafe` because they take raw pointers. Every pointer must be NULL or valid
//! for the documented length for the duration of the call; a core must come from
//! `fb_cherry_create` / `fb_cherry_create_named`, not yet destroyed, and be used from one thread
//! at a time. A state buffer goes back through `fb_cherry_buffer_free` with the length it was
//! returned with.

#![allow(clippy::missing_safety_doc)] // the shared contract above covers every function

use std::cell::Cell;
use std::collections::VecDeque;
use std::ffi::{CStr, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};

use cherry_core::bus::button;
use cherry_core::cart::{Cart, System};
use cherry_core::{CPU_HZ, CYCLES_PER_FRAME, Sms, vdp};

pub const ABI_VERSION: u32 = 1;
/// The minor CORE-ABI version (the revision Cherry was mapped against; see the crate docs).
pub const ABI_MINOR: u32 = 3;
/// The core's version string, for the apps' about screens.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// What `fb_cherry_audio_read` produces.
pub const SAMPLE_RATE: u32 = 48_000;
/// The audio ring keeps at most this many stereo frames (200 ms); older ones are dropped.
pub const AUDIO_CAP: usize = SAMPLE_RATE as usize / 5;
/// The Master System's picture, every frame (the TV's: the 192-line picture inside the border),
/// and its TV pixel aspect (the dot clock is the master clock over 10: 8/7, as the desktop shows
/// it).
pub const SMS_BASE: (u32, u32) = (vdp::WIDTH as u32, cherry_core::SCREEN_H as u32);
/// The largest picture the core hands over: 256 x 224 RGBA.
pub const MAX_FRAME_BYTES: usize = (SMS_BASE.0 * SMS_BASE.1 * 4) as usize;
pub const SMS_TV_PAR: (u32, u32) = (8, 7);
/// The Game Gear's LCD window, square pixels.
pub const GG_BASE: (u32, u32) = (vdp::GG_W as u32, vdp::GG_H as u32);
/// The CPU clock over 262 lines of 228 cycles (about 59.92 Hz; already in lowest terms).
pub const FPS: (u32, u32) = (CPU_HZ, CYCLES_PER_FRAME);
/// Cart RAM: the Sega mapper's two 16K banks (most carts have 8K, mirrored), always reported.
pub const SRAM_BYTES: usize = 0x8000;
/// Cherry's state format: magic, version, the cart's identity, then the machine.
pub const STATE_MAGIC: [u8; 4] = *b"CHRY";
pub const STATE_VERSION: u32 = cherry_core::STATE_VERSION;
/// The smallest image accepted: one 8 KB bank (after a copier header).
pub const MIN_ROM: usize = 0x2000;
/// The largest: 4 MB.
pub const MAX_ROM: usize = 4 << 20;

// CORE-ABI input mask bits (by position: A the right-hand button, B the left-hand one).
const MASK_A: u32 = 1 << 0;
const MASK_B: u32 = 1 << 1;
const MASK_START: u32 = 1 << 3;
const MASK_RIGHT: u32 = 1 << 4;
const MASK_LEFT: u32 = 1 << 5;
const MASK_UP: u32 = 1 << 6;
const MASK_DOWN: u32 = 1 << 7;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FbStatus {
    Ok = 0,
    ErrArg = 1,
    ErrRom = 2,
    ErrBios = 3,
    ErrState = 4,
    ErrSave = 5,
    ErrPanic = 6,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FbInfo {
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub sample_rate: u32,
    pub ports: u32,
}

/// CORE-ABI v1.1 `FbDisplayFlags`, unchanged (fbcore's `assert_v1_1_types!`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FbDisplayFlags {
    DisplayVariableSize = 1 << 0,
}

/// CORE-ABI v1.1 `FbDisplay`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FbDisplay {
    pub base_width: u32,
    pub base_height: u32,
    pub max_width: u32,
    pub max_height: u32,
    pub tv_par_num: u32,
    pub tv_par_den: u32,
    pub flags: u32,
}

/// FNV-1a 64: the cart's identity in a state, and the ABI golden's hash.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// The CORE-ABI mask as the machine's pad bits (Up, Down, Left, Right, 1, 2) and Pause / Start.
pub fn pad_bits(mask: u32) -> (u8, bool) {
    let map = [
        (MASK_UP, button::UP),
        (MASK_DOWN, button::DOWN),
        (MASK_LEFT, button::LEFT),
        (MASK_RIGHT, button::RIGHT),
        (MASK_B, button::B1),
        (MASK_A, button::B2),
    ];
    let bits = map.iter().filter(|(m, _)| mask & m != 0).fold(0, |b, (_, p)| b | p);
    (bits, mask & MASK_START != 0)
}

/// One emulated Master System or Game Gear behind an opaque `FbCore*`.
pub struct FbCore {
    sms: Sms,
    cart: Cart,
    poisoned: Cell<bool>,
    /// The cart's identity: FNV-1a of the ROM as loaded (copier header dropped, padded).
    cart_id: u64,
    /// RGBA8888, allocated once at 256 x 224; the frame at `frame` size, tightly packed.
    rgba: Vec<u8>,
    frame: (u32, u32),
    audio: VecDeque<[i16; 2]>,
    chunk: Vec<[i16; 2]>,
    /// The game wrote cart RAM since the app last read it.
    sram_dirty: Cell<bool>,
    /// Host inputs, re-applied after reset and state load: the masks of ports 0 and 1.
    mask: [u32; 2],
}

impl FbCore {
    fn new(cart: Cart) -> FbCore {
        let mut sms = Sms::new(&cart, false);
        sms.set_audio_rate(SAMPLE_RATE);
        let mut core = FbCore {
            cart_id: fnv1a(&cart.rom),
            sms,
            cart,
            poisoned: Cell::new(false),
            rgba: vec![0; MAX_FRAME_BYTES],
            frame: (0, 0),
            audio: VecDeque::with_capacity(AUDIO_CAP),
            chunk: Vec::with_capacity(2048),
            sram_dirty: Cell::new(false),
            mask: [0; 2],
        };
        core.apply_host_inputs();
        core.convert_frame();
        core
    }

    fn gg(&self) -> bool {
        self.cart.system == System::Gg
    }

    /// Hands the app's buttons to the machine: port 0 is pad 1 (and Pause / the GG's Start), port
    /// 1 pad 2 (Master System only).
    fn apply_host_inputs(&mut self) {
        let (p1, start) = pad_bits(self.mask[0]);
        let (p2, _) = pad_bits(self.mask[1]);
        self.sms.set_pad(0, p1);
        self.sms.set_pad(1, if self.gg() { 0 } else { p2 });
        self.sms.set_pause(start);
    }

    /// Power cycle: a fresh machine with the same cart, keeping cart RAM and the host inputs.
    fn reset(&mut self) {
        let ram = self.sms.bus.cart_ram.clone();
        let used = self.sms.bus.cart_ram_used;
        self.sms = Sms::new(&self.cart, false);
        self.sms.set_audio_rate(SAMPLE_RATE);
        self.sms.bus.cart_ram = ram;
        self.sms.bus.cart_ram_used = used;
        self.audio.clear();
        self.apply_host_inputs();
        self.convert_frame();
    }

    fn state_save(&self) -> Vec<u8> {
        let machine = self.sms.save_state();
        let mut out = Vec::with_capacity(16 + machine.len());
        out.extend_from_slice(&STATE_MAGIC);
        out.extend_from_slice(&STATE_VERSION.to_le_bytes());
        out.extend_from_slice(&self.cart_id.to_le_bytes());
        out.extend_from_slice(&machine);
        out
    }

    /// A state holds the whole machine, cart RAM included: a load puts cart RAM back as it was
    /// (`docs/ffi-v1.3.md` "States and cart RAM"), and marks it dirty when that changed it. The
    /// host inputs are re-applied.
    fn load_state(&mut self, data: &[u8]) -> FbStatus {
        let Some(machine) = parse_state(data, self.cart_id) else { return FbStatus::ErrState };
        let before = fnv1a(&self.sms.bus.cart_ram);
        if self.sms.load_state(machine).is_err() {
            return FbStatus::ErrState;
        }
        self.sms.set_audio_rate(SAMPLE_RATE);
        if fnv1a(&self.sms.bus.cart_ram) != before {
            self.sram_dirty.set(true);
        }
        self.audio.clear();
        self.apply_host_inputs();
        self.convert_frame();
        FbStatus::Ok
    }

    fn convert_frame(&mut self) {
        let (w, h) = self.sms.screen_size();
        let border = self.sms.border();
        let rgba = |p: u32| [(p >> 16) as u8, (p >> 8) as u8, p as u8, 0xFF];
        for (y, out) in self.rgba[..w * h * 4].chunks_exact_mut(w * 4).enumerate() {
            match self.sms.screen_row(y) {
                Some(row) => {
                    for (o, &p) in out.as_chunks_mut::<4>().0.iter_mut().zip(row) {
                        o.copy_from_slice(&rgba(p));
                    }
                }
                None => {
                    for o in out.as_chunks_mut::<4>().0 {
                        o.copy_from_slice(&rgba(border));
                    }
                }
            }
        }
        self.frame = (w as u32, h as u32);
    }

    fn run_frame(&mut self) {
        self.sms.run_frame();
        if self.sms.take_save_dirty() {
            self.sram_dirty.set(true);
        }
        self.sms.drain_audio(&mut self.chunk);
        self.audio.extend(self.chunk.drain(..));
        let excess = self.audio.len().saturating_sub(AUDIO_CAP);
        self.audio.drain(..excess);
        self.convert_frame();
    }
}

const _: () = assert!(CYCLES_PER_FRAME == 262 * vdp::CYCLES_PER_LINE);

/// Splits a state into its machine bytes, if its magic, version and cart match.
fn parse_state(data: &[u8], cart_id: u64) -> Option<&[u8]> {
    fn take(d: &[u8], n: usize) -> Option<(&[u8], &[u8])> {
        (d.len() >= n).then(|| d.split_at(n))
    }
    let (magic, rest) = take(data, 4)?;
    let (version, rest) = take(rest, 4)?;
    let (id, machine) = take(rest, 8)?;
    let ok = magic == STATE_MAGIC
        && u32::from_le_bytes(version.try_into().ok()?) == STATE_VERSION
        && u64::from_le_bytes(id.try_into().ok()?) == cart_id;
    ok.then_some(machine)
}

/// Loads an image as a cart: 8 KB to 4 MB in whole 8 KB banks (a 512-byte copier header is
/// dropped first); anything else is refused. `ext` and `name` as the desktop: the extension
/// picks the system, the name's tags the region; without them the header decides.
fn load_cart(rom: &[u8], ext: Option<&str>, name: Option<&str>) -> Option<Cart> {
    let body = if rom.len() % 0x2000 == 512 { rom.len() - 512 } else { rom.len() };
    if !(MIN_ROM..=MAX_ROM).contains(&body) || body % 0x2000 != 0 {
        return None;
    }
    let mut cart = Cart::load(rom, ext).ok()?;
    if let Some(n) = name {
        cart.apply_name_region(n);
    }
    Some(cart)
}

/// The machine behind a core, for this crate's tests (not part of the C ABI).
#[doc(hidden)]
pub fn machine(core: &FbCore) -> &Sms {
    &core.sms
}

/// The machine behind a core, mutable, for this crate's tests (not part of the C ABI).
#[doc(hidden)]
pub fn machine_mut(core: &mut FbCore) -> &mut Sms {
    &mut core.sms
}

/// Run `f` on a live core: `dead` for NULL or a poisoned core, and on a panic (which poisons it).
unsafe fn with_ref<T>(core: *const FbCore, dead: T, f: impl FnOnce(&FbCore) -> T) -> T {
    let Some(c) = (unsafe { core.as_ref() }) else { return dead };
    if c.poisoned.get() {
        return dead;
    }
    match catch_unwind(AssertUnwindSafe(|| f(c))) {
        Ok(v) => v,
        Err(_) => {
            c.poisoned.set(true);
            dead
        }
    }
}

unsafe fn with_mut<T>(core: *mut FbCore, dead: T, f: impl FnOnce(&mut FbCore) -> T) -> T {
    let Some(c) = (unsafe { core.as_mut() }) else { return dead };
    if c.poisoned.get() {
        return dead;
    }
    match catch_unwind(AssertUnwindSafe(|| f(&mut *c))) {
        Ok(v) => v,
        Err(_) => {
            c.poisoned.set(true);
            dead
        }
    }
}

/// The status for a call on `core` that cannot run: NULL is a bad argument, poisoned a panic.
unsafe fn dead_status(core: *const FbCore) -> FbStatus {
    if core.is_null() { FbStatus::ErrArg } else { FbStatus::ErrPanic }
}

/// The status for a bad argument: `FB_ERR_ARG`, or `FB_ERR_PANIC` if the core is poisoned.
unsafe fn bad_arg(core: *const FbCore) -> FbStatus {
    match unsafe { core.as_ref() } {
        Some(c) if c.poisoned.get() => FbStatus::ErrPanic,
        _ => FbStatus::ErrArg,
    }
}

unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> Option<&'a [u8]> {
    if ptr.is_null() || len == 0 { None } else { Some(unsafe { std::slice::from_raw_parts(ptr, len) }) }
}

fn give(core: Option<FbCore>, status: FbStatus, out: *mut FbStatus) -> *mut FbCore {
    let (ptr, status) = match core {
        Some(c) => (Box::into_raw(Box::new(c)), FbStatus::Ok),
        None => (std::ptr::null_mut(), status),
    };
    if let Some(out) = unsafe { out.as_mut() } {
        *out = status;
    }
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn fb_cherry_abi_version() -> u32 {
    ABI_VERSION
}

/// v1.1+: 3.
#[unsafe(no_mangle)]
pub extern "C" fn fb_cherry_abi_minor() -> u32 {
    ABI_MINOR
}

/// Create a core from a cart image in memory (`.sms` / `.gg`; a 512-byte copier header is
/// dropped). The header decides the system (region codes 5-7 are a Game Gear) and the region; a
/// cart without one is an export Master System. `fb_cherry_create_named` takes the file name
/// instead, as the desktop does. `bios` is ignored (Cherry never uses one); pass NULL/0. An image
/// under 8 KB, over 4 MB or not whole 8 KB banks is `FB_ERR_ROM`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_create(
    rom: *const u8,
    rom_len: usize,
    _bios: *const u8,
    _bios_len: usize,
    out: *mut FbStatus,
) -> *mut FbCore {
    let Some(rom) = (unsafe { bytes(rom, rom_len) }) else { return give(None, FbStatus::ErrArg, out) };
    let core = catch_unwind(|| load_cart(rom, None, None).map(FbCore::new));
    give(core.ok().flatten(), FbStatus::ErrRom, out)
}

/// Cherry. `fb_cherry_create` with the image's file name (UTF-8, no directories needed): its
/// extension picks the system (`.gg` a Game Gear, `.sms` a Master System, any case; otherwise
/// the header), its tags the region (a name tagged Japan only, "(Japan)", "(JP)", "(J)", is
/// Japan; any other leaves the header's region), exactly as the desktop frontend. A Japanese
/// Master System has the FM unit. A NULL name is `fb_cherry_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_create_named(
    rom: *const u8,
    rom_len: usize,
    file_name: *const c_char,
    out: *mut FbStatus,
) -> *mut FbCore {
    let Some(rom) = (unsafe { bytes(rom, rom_len) }) else { return give(None, FbStatus::ErrArg, out) };
    let name = if file_name.is_null() {
        None
    } else {
        match unsafe { CStr::from_ptr(file_name) }.to_str() {
            Ok(n) => Some(n.rsplit(['/', '\\']).next().unwrap_or(n).to_owned()),
            Err(_) => return give(None, FbStatus::ErrArg, out),
        }
    };
    let core = catch_unwind(|| {
        let ext = name.as_deref().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_owned());
        load_cart(rom, ext.as_deref(), name.as_deref()).map(FbCore::new)
    });
    give(core.ok().flatten(), FbStatus::ErrRom, out)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_destroy(core: *mut FbCore) {
    if !core.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(core) })));
    }
}

/// The picture (256 x 224, or the Game Gear's 160 x 144), 3579545/59736 fps (about 59.92 Hz),
/// 48 kHz, two ports on a Master System, one on a Game Gear.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_info(core: *const FbCore) -> FbInfo {
    unsafe {
        with_ref(core, FbInfo::default(), |c| {
            let (width, height) = if c.gg() { GG_BASE } else { SMS_BASE };
            FbInfo { width, height, fps_num: FPS.0, fps_den: FPS.1, sample_rate: SAMPLE_RATE, ports: if c.gg() { 1 } else { 2 } }
        })
    }
}

/// v1.1. Constant: a Master System is 256 x 224 (base and max: every frame), TV pixel aspect
/// 8/7; a Game Gear is 160 x 144, square. Both fixed size.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_display(core: *const FbCore) -> FbDisplay {
    unsafe {
        with_ref(core, FbDisplay::default(), |c| {
            if c.gg() {
                FbDisplay {
                    base_width: GG_BASE.0,
                    base_height: GG_BASE.1,
                    max_width: GG_BASE.0,
                    max_height: GG_BASE.1,
                    tv_par_num: 1,
                    tv_par_den: 1,
                    flags: 0,
                }
            } else {
                FbDisplay {
                    base_width: SMS_BASE.0,
                    base_height: SMS_BASE.1,
                    max_width: SMS_BASE.0,
                    max_height: SMS_BASE.1,
                    tv_par_num: SMS_TV_PAR.0,
                    tv_par_den: SMS_TV_PAR.1,
                    flags: 0,
                }
            }
        })
    }
}

/// v1.1. The frame `fb_cherry_framebuffer` holds: always 256 x 224 (Master System) or 160 x 144
/// (Game Gear). A NULL or poisoned core writes 0 x 0. NULL pointers are skipped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_frame_size(core: *const FbCore, width: *mut u32, height: *mut u32) {
    let (w, h) = unsafe { with_ref(core, (0, 0), |c| c.frame) };
    if let Some(p) = unsafe { width.as_mut() } {
        *p = w;
    }
    if let Some(p) = unsafe { height.as_mut() } {
        *p = h;
    }
}

/// Power cycle. Cart RAM and the buttons stay as they were.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_reset(core: *mut FbCore) -> FbStatus {
    let dead = unsafe { dead_status(core) };
    unsafe {
        with_mut(core, dead, |c| {
            c.reset();
            FbStatus::Ok
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_run_frame(core: *mut FbCore) -> FbStatus {
    let dead = unsafe { dead_status(core) };
    unsafe {
        with_mut(core, dead, |c| {
            c.run_frame();
            FbStatus::Ok
        })
    }
}

/// The frame, RGBA8888, `frame_size` pixels, row stride width * 4. The pointer is the same for
/// the core's lifetime (a 256 x 224 buffer).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_framebuffer(core: *const FbCore) -> *const u8 {
    unsafe { with_ref(core, std::ptr::null(), |c| c.rgba.as_ptr()) }
}

/// Stereo frames at 48 kHz, interleaved L, R.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_audio_read(core: *mut FbCore, out: *mut i16, max_frames: usize) -> usize {
    if out.is_null() || max_frames == 0 {
        return 0;
    }
    unsafe {
        with_mut(core, 0, |c| {
            let n = max_frames.min(c.audio.len());
            let dst = std::slice::from_raw_parts_mut(out.cast::<[i16; 2]>(), n);
            for (d, s) in dst.iter_mut().zip(c.audio.drain(..n)) {
                *d = s;
            }
            n
        })
    }
}

/// Port 0 is pad 1, port 1 pad 2 (Master System only). By position: bit 0 A = button 2 (the
/// right-hand one), 1 B = button 1, 3 Start = Pause (Master System, an NMI on the press) or the
/// Game Gear's Start (port 0), 4-7 the D-pad. Other ports and bits are ignored. A host input:
/// kept across reset and state load.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_set_input(core: *mut FbCore, port: u32, mask: u32) {
    if port > 1 {
        return;
    }
    unsafe {
        with_mut(core, (), |c| {
            c.mask[port as usize] = mask;
            c.apply_host_inputs();
        })
    }
}

/// Cart RAM: 32768 bytes, always reported (a cart's battery RAM is 8K or 16K at its start; the
/// game decides whether it uses it).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_sram_size(core: *const FbCore) -> usize {
    unsafe { with_ref(core, 0, |_| SRAM_BYTES) }
}

/// Copies cart RAM (up to `cap` bytes) and clears its dirty flag.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_sram_read(core: *const FbCore, out: *mut u8, cap: usize) -> usize {
    if out.is_null() || cap == 0 {
        return 0;
    }
    unsafe {
        with_ref(core, 0, |c| {
            let n = cap.min(SRAM_BYTES);
            std::slice::from_raw_parts_mut(out, n).copy_from_slice(&c.sms.bus.cart_ram[..n]);
            c.sram_dirty.set(false);
            n
        })
    }
}

/// Replaces cart RAM with exactly 32768 bytes (`FB_ERR_SAVE` otherwise). Call after create,
/// before the first frame.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_sram_write(core: *mut FbCore, data: *const u8, len: usize) -> FbStatus {
    let dead = unsafe { dead_status(core) };
    if data.is_null() {
        return unsafe { bad_arg(core) };
    }
    if len != SRAM_BYTES {
        return unsafe { with_ref(core, dead, |_| FbStatus::ErrSave) };
    }
    let data = unsafe { std::slice::from_raw_parts(data, len) };
    unsafe {
        with_mut(core, dead, |c| {
            c.sms.load_save_ram(data);
            c.sram_dirty.set(false);
            FbStatus::Ok
        })
    }
}

/// True if the game wrote cart RAM (or a state load changed it) since the app last read it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_sram_dirty(core: *const FbCore) -> bool {
    unsafe { with_ref(core, false, |c| c.sram_dirty.get()) }
}

/// Cherry's own versioned state (magic `CHRY`, version, the cart's identity, the machine with its
/// cart RAM), about 90 KB. Free it with `fb_cherry_buffer_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_state_save(core: *mut FbCore, out: *mut *mut u8, out_len: *mut usize) -> FbStatus {
    let dead = unsafe { dead_status(core) };
    if out.is_null() || out_len.is_null() {
        return unsafe { bad_arg(core) };
    }
    unsafe {
        with_mut(core, dead, |c| {
            let buf = c.state_save().into_boxed_slice();
            *out_len = buf.len();
            *out = Box::into_raw(buf).cast::<u8>();
            FbStatus::Ok
        })
    }
}

/// See `fb_cherry_state_save`. A state from another cart or another version, or garbage, is
/// `FB_ERR_STATE` and changes nothing. **Cart RAM comes back as the state had it** (a load rolls a
/// battery save back; `sram_dirty` turns true when that changed it); the buttons are re-applied.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_state_load(core: *mut FbCore, data: *const u8, len: usize) -> FbStatus {
    let dead = unsafe { dead_status(core) };
    let Some(data) = (unsafe { bytes(data, len) }) else {
        return unsafe { bad_arg(core) };
    };
    unsafe { with_mut(core, dead, |c| c.load_state(data)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_cherry_buffer_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_match_core_abi() {
        use std::mem::{align_of, size_of};
        assert_eq!((size_of::<FbInfo>(), align_of::<FbInfo>()), (24, 4));
        assert_eq!((size_of::<FbDisplay>(), align_of::<FbDisplay>()), (28, 4));
        assert_eq!(size_of::<FbStatus>(), 4);
        assert_eq!(FbDisplayFlags::DisplayVariableSize as u32, 1);
    }

    #[test]
    fn fps_is_in_lowest_terms() {
        fn gcd(a: u32, b: u32) -> u32 {
            if b == 0 { a } else { gcd(b, a % b) }
        }
        assert_eq!(gcd(FPS.0, FPS.1), 1);
        assert_eq!(FPS, (3_579_545, 59_736));
    }

    #[test]
    fn the_mask_maps_by_position() {
        assert_eq!(pad_bits(MASK_A), (button::B2, false));
        assert_eq!(pad_bits(MASK_B), (button::B1, false));
        assert_eq!(pad_bits(MASK_UP | MASK_RIGHT | MASK_START), (button::UP | button::RIGHT, true));
        // Select, R, L, X, Y and anything past are ignored
        assert_eq!(pad_bits(!(MASK_A | MASK_B | MASK_START | MASK_RIGHT | MASK_LEFT | MASK_UP | MASK_DOWN)), (0, false));
    }

    #[test]
    fn states_name_their_cart() {
        let mut s = STATE_MAGIC.to_vec();
        s.extend_from_slice(&STATE_VERSION.to_le_bytes());
        s.extend_from_slice(&7u64.to_le_bytes());
        s.push(1);
        assert_eq!(parse_state(&s, 7), Some(&[1u8][..]));
        assert_eq!(parse_state(&s, 8), None);
        assert_eq!(parse_state(&s[..10], 7), None);
    }

    #[test]
    fn images_are_whole_banks() {
        assert!(load_cart(&[0; 0x1000], None, None).is_none(), "4 KB");
        assert!(load_cart(&[0; 0x2001], None, None).is_none(), "not whole banks");
        assert!(load_cart(&[0; 0x2000], None, None).is_some(), "8 KB");
        assert!(load_cart(&[0; 0x8000 + 512], None, None).is_some(), "copier header");
    }
}
