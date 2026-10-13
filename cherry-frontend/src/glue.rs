//! How `cherry_core` plugs into the generic frontend traits: [`Console`] (the machine plus the
//! host's buttons, the picture and the sound), the slot and save traits through [`Machine`], and
//! the library's [`SmsPlatform`].
//!
//! The Master System's frame is 256 wide and 192 (or 224, 240) lines; the Game Gear's is 160 x
//! 144. The game window shows the frame itself (`screens::game`); everything else (slot pictures,
//! thumbnails, the library) works on a fixed 256x192 copy, [`Console::picture`]: the SMS frame
//! fitted into it, the Game Gear's at its own aspect, centred between black bars.
//!
//! Battery RAM is a raw 32 KB `.sav` per game (`<data dir>/cherry/saves/<stem>.sav`, never beside
//! the cart), the `SaveRam` of [`Machine`]. A state holds the cart RAM it was taken with (the
//! game may use it as work RAM too), so loading one does roll the battery file back to the
//! state's; the battery file follows the next time the game writes it.

use crate::library::{Art, Platform, RomInfo};
use crate::saves::SaveRam;
use crate::slots::{SlotFormat, Snapshot};
use anyhow::{Context, Result};
use cherry_core::Sms;
use cherry_core::cart::{Cart, Region, System};
use std::path::{Path, PathBuf};

/// The fixed picture of the frontend (slots, library art, thumbnails).
pub const PIC_W: usize = 256;
pub const PIC_H: usize = 192;

/// cherry-core's save-state format ([`cherry_core::STATE_VERSION`]): the slot header carries it,
/// so slots from an older layout are listed as an older version, not loaded.
pub const STATE_VERSION: u32 = cherry_core::STATE_VERSION;

/// Cherry's slot files: `CHRY`, [`STATE_VERSION`], a 256x192 BGR555 picture.
pub const SMS_SLOTS: SlotFormat =
    SlotFormat { magic: *b"CHRY", core_version: STATE_VERSION, emulator: env!("CARGO_PKG_VERSION"), frame_w: PIC_W, frame_h: PIC_H };

/// Where a session that quits mid-game keeps its place (`<cart>.s9.state`): past the eight
/// slots, so the slot lists never show it.
pub const RESUME_SLOT: u8 = 9;

/// The library's system tags.
pub const SYSTEM_SMS: &str = "sms";
pub const SYSTEM_GG: &str = "gg";

/// The battery file of `rom` in `saves_dir`: `<stem>.sav` (the stem of a `.zip` is the game's).
pub fn save_path(saves_dir: &Path, rom: &Path) -> PathBuf {
    let stem = rom.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "game".into());
    saves_dir.join(format!("{stem}.sav"))
}

/// The one-generation backup of a battery file: `<stem>.sav.bak` beside it.
pub fn backup_path(save: &Path) -> PathBuf {
    let mut name = save.file_name().unwrap_or_default().to_os_string();
    name.push(".bak");
    save.with_file_name(name)
}

/// 0RGB -> BGR555 (the top 5 of each 8 bits).
pub fn bgr555(p: u32) -> u16 {
    (((p >> 19) & 31) | ((p >> 11) & 31) << 5 | ((p >> 3) & 31) << 10) as u16
}

/// Loads a cart (`.sms`, `.gg`, `.sg`, or a `.zip` holding one) with the region the settings
/// override (`None`: the file name's tags, then the header; COMPAT "Region").
pub fn load_cart(image: &Path, region: Option<Region>) -> Result<Cart> {
    let mut cart = cherry_test::load_cart(image)?;
    if let Some(r) = region {
        cart.region = r;
    }
    Ok(cart)
}

/// The settings' overrides for the machine a cart boots: the region (`None`: the file name's
/// tags, then the header; COMPAT "Region") and the TV system (`Some(true)` PAL, `Some(false)`
/// NTSC, `None`: the file name's, cherry-core `pal_from_name`; COMPAT "TV system"). A Game Gear
/// is always NTSC.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Boot {
    pub region: Option<Region>,
    pub pal: Option<bool>,
}

/// A game in the frontend: the machine, the cart it plays (kept for a power cycle), the host's
/// buttons (re-applied after every reset and state load, CORE-ABI's rule (d)) and its last
/// picture.
pub struct Console {
    pub sms: Sms,
    /// The cart image.
    pub image: PathBuf,
    cart: Cart,
    /// The machine runs PAL (313 lines, 50 Hz).
    pal: bool,
    buttons: u16,
    frame: Vec<u32>,
    frame_w: usize,
    frame_h: usize,
}

impl Console {
    pub fn new(cart: Cart, image: &Path, pal: bool) -> Console {
        let pal = pal && cart.system != System::Gg;
        let mut sms = Sms::new(&cart, pal);
        sms.set_audio_rate(crate::config::AUDIO_RATE);
        let mut c = Console { sms, image: image.to_path_buf(), cart, pal, buttons: 0, frame: Vec::new(), frame_w: 0, frame_h: 0 };
        c.refresh_frame();
        c
    }

    /// Opens a cart image with the settings' overrides.
    pub fn open_with(image: &Path, m: Boot) -> Result<Console> {
        let cart = load_cart(image, m.region)?;
        let name = image.file_name().unwrap_or_default().to_string_lossy();
        let pal = m.pal.unwrap_or_else(|| cherry_core::cart::pal_from_name(&name, cart.system));
        Ok(Console::new(cart, image, pal))
    }

    /// Opens a cart image (the region and TV system from its name and header).
    pub fn open(image: &Path) -> Result<Console> {
        Console::open_with(image, Boot::default())
    }

    pub fn run_frame(&mut self) {
        self.sms.run_frame();
        self.refresh_frame();
    }

    /// The machine runs as a Game Gear.
    pub fn is_gg(&self) -> bool {
        self.sms.bus.system == System::Gg
    }

    /// Hands the host's buttons to pad 1 and the Pause / Start button.
    fn apply_pad(&mut self) {
        self.sms.set_pad(0, (self.buttons & 0x3F) as u8);
        self.sms.set_pause(self.buttons & crate::input::PAUSE != 0);
    }

    /// Take the picture as a TV shows it (cherry-core `Sms::screen_size`: a Master System's always
    /// 256 x 224, a 192-line game between bands of the border colour; the apps get the same frame
    /// through cherry-ffi).
    fn refresh_frame(&mut self) {
        let (w, h) = self.sms.screen_size();
        let border = self.sms.border();
        self.frame_w = w;
        self.frame_h = h;
        self.frame.clear();
        for y in 0..h {
            match self.sms.screen_row(y) {
                Some(row) => self.frame.extend_from_slice(row),
                None => self.frame.extend(std::iter::repeat_n(border, w)),
            }
        }
    }

    /// Audio made since the last call at `config::AUDIO_RATE` (the PSG, stereo on the Game
    /// Gear), appended to `out`.
    pub fn drain_audio(&mut self, out: &mut Vec<[i16; 2]>) {
        self.sms.drain_audio(out);
    }

    /// The buttons held (pad 1, `input::SMS_BUTTONS` order).
    pub fn set_buttons(&mut self, mask: u16) {
        self.buttons = mask & crate::input::ALL;
        self.apply_pad();
    }

    /// Power cycle: the same cart booted afresh; the cart RAM (contents, dirty and battery
    /// flags) and the host's buttons stay.
    pub fn reset(&mut self) -> Result<()> {
        let old = &self.sms.bus;
        let (ram, used, dirty) = (old.cart_ram.clone(), old.cart_ram_used, old.cart_ram_dirty);
        self.sms = Sms::new(&self.cart, self.pal);
        self.sms.set_audio_rate(crate::config::AUDIO_RATE);
        self.sms.bus.cart_ram = ram;
        self.sms.bus.cart_ram_used = used;
        self.sms.bus.cart_ram_dirty = dirty;
        self.apply_pad();
        self.refresh_frame();
        Ok(())
    }

    pub fn frame_count(&self) -> u64 {
        self.sms.frame
    }

    pub fn save_state(&self) -> Vec<u8> {
        self.sms.save_state()
    }

    /// Load a state (the machine is untouched on failure); the host's buttons are re-applied
    /// and the picture is the state's.
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        self.load_state_keep_picture(data)?;
        self.refresh_frame();
        Ok(())
    }

    /// [`Console::load_state`] without taking the state's picture (run-ahead shows the later one).
    pub fn load_state_keep_picture(&mut self, data: &[u8]) -> Result<(), String> {
        self.sms.load_state(data)?;
        self.sms.set_audio_rate(crate::config::AUDIO_RATE);
        self.apply_pad();
        Ok(())
    }

    /// The last frame as the console shows it: 0RGB, at its own size.
    pub fn frame(&self) -> (&[u32], usize, usize) {
        (&self.frame, self.frame_w, self.frame_h)
    }

    /// The frontend's picture (slot thumbnails, title captures), 256x192 0RGB: the VDP's frame
    /// without the border bands, fitted into it (each dot the average of the frame's dots it
    /// covers: a 224-line frame squeezed), the Game Gear's 160x144 at its own aspect (213x192)
    /// between black bars.
    pub fn picture_0rgb(&self) -> Vec<u32> {
        let (w, h) = self.sms.frame_size();
        let vdp: Vec<u32> = (0..h).flat_map(|y| self.sms.frame_row(y).iter().copied()).collect();
        picture_of(&vdp, w, h, self.is_gg())
    }

    /// The frontend's picture as BGR555 (slot files).
    pub fn picture(&self) -> Vec<u16> {
        self.picture_0rgb().into_iter().map(bgr555).collect()
    }

    /// The frontend's picture as packed RGB8 (the launcher's slot `.png`, title captures).
    pub fn picture_rgb(&self) -> Vec<u8> {
        self.picture_0rgb().into_iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect()
    }

    /// The cart's product code from its header (`7076`), else `SMS` / `GG`.
    pub fn code(&self) -> String {
        code_of(&self.cart)
    }

    /// Cart RAM changed since the last call.
    pub fn save_dirty(&mut self) -> bool {
        self.sms.take_save_dirty()
    }

    /// The cart RAM, once the game has used it (a battery cart).
    pub fn save_data(&self) -> Option<Vec<u8>> {
        self.sms.save_ram().map(<[u8]>::to_vec)
    }

    /// Put a battery file in cart RAM (short files fill the start, long ones are cut at 32 KB).
    pub fn load_save(&mut self, data: &[u8]) {
        self.sms.load_save_ram(data);
    }
}

/// The frontend's 256x192 picture of a `fw` x `fh` frame (see [`Console::picture_0rgb`]).
pub fn picture_of(src: &[u32], fw: usize, fh: usize, gg: bool) -> Vec<u32> {
    if !gg {
        return fit(src, fw, fh, PIC_W, PIC_H);
    }
    let w = (fw * PIC_H / fh.max(1)).min(PIC_W);
    let inner = fit(src, fw, fh, w, PIC_H);
    let x0 = (PIC_W - w) / 2;
    let mut out = vec![0u32; PIC_W * PIC_H];
    for y in 0..PIC_H {
        out[y * PIC_W + x0..y * PIC_W + x0 + w].copy_from_slice(&inner[y * w..(y + 1) * w]);
    }
    out
}

/// `fw` x `fh` 0RGB -> `dw` x `dh` 0RGB, each dot the box average of the source dots under it.
pub fn fit(src: &[u32], fw: usize, fh: usize, dw: usize, dh: usize) -> Vec<u32> {
    let mut out = vec![0u32; dw * dh];
    if fw == 0 || fh == 0 || src.len() < fw * fh {
        return out;
    }
    for y in 0..dh {
        let (y0, y1) = (y * fh / dh, ((y + 1) * fh / dh).max(y * fh / dh + 1));
        for x in 0..dw {
            let (x0, x1) = (x * fw / dw, ((x + 1) * fw / dw).max(x * fw / dw + 1));
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for sy in y0..y1.min(fh) {
                for &p in &src[sy * fw + x0..sy * fw + x1.min(fw)] {
                    r += p >> 16 & 0xFF;
                    g += p >> 8 & 0xFF;
                    b += p & 0xFF;
                    n += 1;
                }
            }
            let n = n.max(1);
            out[y * dw + x] = ((r + n / 2) / n) << 16 | ((g + n / 2) / n) << 8 | ((b + n / 2) / n);
        }
    }
    out
}

/// A running machine as the generic save and slot code sees it (the traits are foreign, so a
/// local wrapper carries the impls).
pub struct Machine<'a> {
    pub c: &'a mut Console,
    /// The picture as BGR555, made when `Snapshot::picture` first asks for it.
    picture: std::cell::OnceCell<Vec<u16>>,
}

impl<'a> Machine<'a> {
    pub fn new(c: &'a mut Console) -> Self {
        Machine { c, picture: std::cell::OnceCell::new() }
    }
}

impl Snapshot for Machine<'_> {
    fn save_state(&self) -> Vec<u8> {
        self.c.save_state()
    }
    fn load_state(&mut self, body: &[u8]) -> Result<(), String> {
        self.c.load_state(body)
    }
    fn frame_count(&self) -> u64 {
        self.c.frame_count()
    }
    fn picture(&self) -> &[u16] {
        self.picture.get_or_init(|| self.c.picture())
    }
    /// The slot's `.png` for the Fruit Basket launcher: the 256x192 picture.
    fn picture_rgb(&self) -> Option<Vec<u8>> {
        Some(self.c.picture_rgb())
    }
}

impl SaveRam for Machine<'_> {
    fn save_dirty(&mut self) -> bool {
        self.c.save_dirty()
    }
    fn save_data(&self) -> Option<Vec<u8>> {
        self.c.save_data()
    }
    fn load_save(&mut self, data: &[u8]) {
        self.c.load_save(data);
    }
}

/// The slots of `rom`.
pub fn scan_slots(rom: &Path) -> crate::slots::SlotSet {
    SMS_SLOTS.scan(rom)
}

/// The header's product code (`7076`), else the system (`SMS`, `GG`).
pub fn code_of(cart: &Cart) -> String {
    match &cart.header {
        Some(h) if h.product != 0 => h.product.to_string(),
        _ => system_tag(cart.system).to_string(),
    }
}

/// The library's save id: any cart may have battery RAM (the header does not say).
pub fn save_kind() -> String {
    "battery".to_string()
}

/// Longer save name for the library details row.
pub fn save_name(save: &str) -> &'static str {
    match save {
        "battery" => "battery save",
        _ => "no save",
    }
}

/// The system on a case's label.
pub fn system_tag(system: System) -> &'static str {
    match system {
        System::Sms => "SMS",
        System::Gg => "GG",
        System::Sg => "SG",
    }
}

/// The label on a case for the library's system tag ([`SYSTEM_GG`] or [`SYSTEM_SMS`]).
pub fn case_tag(tag: &str) -> &'static str {
    if tag == SYSTEM_GG { "GG" } else { "SMS" }
}

/// Frames a title capture runs (8 s of game time: past the Sega logo most carts open with).
pub const CAPTURE_FRAMES: u32 = 480;

/// The library's view of the Master System and Game Gear: `.sms`, `.gg`, `.sg` and `.zip`
/// images, tagged [`SYSTEM_SMS`] or [`SYSTEM_GG`] (the library's tabs), the header's product
/// code, slot pictures, and title captures run headless.
pub struct SmsPlatform;

/// A 256x192 BGR555 picture as art.
pub fn art_from_frame(fb: &[u16]) -> Art {
    Art::new(PIC_W, PIC_H, crate::pixels::bgr555_frame_rgb(&fb[..PIC_W * PIC_H]))
}

impl Platform for SmsPlatform {
    fn extensions(&self) -> &'static [&'static str] {
        &["sms", "gg", "sg", "zip"]
    }

    fn probe(&self, path: &Path) -> RomInfo {
        self.probe_system(path).0
    }

    /// The cart's header and system; an image that does not load has no tag.
    fn probe_system(&self, path: &Path) -> (RomInfo, String) {
        let rom_len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        match cherry_test::load_cart(path) {
            Ok(cart) => {
                let rom_len = cart.rom.len() as u64;
                let version = cart.header.as_ref().map_or(0, |h| h.version);
                let info =
                    RomInfo { rom_len, code: code_of(&cart), version, save: save_kind(), header_title: String::new(), unreadable: None };
                let tag = if cart.system == System::Gg { SYSTEM_GG } else { SYSTEM_SMS };
                (info, tag.to_string())
            }
            Err(e) => (RomInfo { rom_len, unreadable: Some(format!("{e:#}")), ..RomInfo::default() }, String::new()),
        }
    }

    fn slot_art(&self, rom: &Path) -> Option<Art> {
        SMS_SLOTS.scan(rom).latest().map(|m| art_from_frame(&m.frame_full[..]))
    }

    /// Run `rom` for [`CAPTURE_FRAMES`] and write the picture to `out` (temp file + rename).
    fn capture_title(&self, rom: &Path, out: &Path) -> Result<Art> {
        let mut c = Console::open(rom)?;
        for _ in 0..CAPTURE_FRAMES {
            c.sms.run_frame();
        }
        c.refresh_frame();
        let rgb = c.picture_rgb();
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let tmp = out.with_extension("png.tmp");
        std::fs::write(&tmp, crate::slots::encode_png(PIC_W, PIC_H, &rgb)?).with_context(|| format!("writing {}", tmp.display()))?;
        std::fs::rename(&tmp, out).with_context(|| format!("renaming {}", tmp.display()))?;
        Ok(Art::new(PIC_W, PIC_H, rgb))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::library::capture::read_png;
    use crate::library::scan::scan_collect;
    use crate::saves::SaveManager;
    use crate::slots::slot_path;
    use std::fs;

    /// Cherry's own hello.sms (tests/roms, MIT): HELLO CHERRY on paper and the Cherry sprite.
    pub const HELLO: &[u8] = include_bytes!("../../tests/roms/bin/hello.sms");

    pub fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cherry-frontend-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// `hello.sms` written as `<dir>/<name>`.
    pub fn hello_in(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        fs::write(&p, HELLO).unwrap();
        p
    }

    pub fn console() -> Console {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = temp_dir(&format!("console-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        Console::open(&hello_in(&dir, "hello.sms")).unwrap()
    }

    #[test]
    fn hello_shows_paper_after_a_while() {
        let mut c = console();
        for _ in 0..60 {
            c.run_frame();
        }
        let (f, w, h) = c.frame();
        assert_eq!((w, h), (256, 224), "the TV's picture: 192 lines inside the border");
        let paper = f.iter().filter(|&&p| p >> 16 > 0xE0).count();
        assert!(paper > f.len() / 2, "mostly Paper");
        let border = c.sms.border();
        assert!(f[..16 * 256].iter().chain(&f[208 * 256..]).all(|&p| p == border), "the bands");
        assert_eq!(c.picture_0rgb(), &f[16 * 256..208 * 256], "the thumbnail is the VDP's 192 lines");
    }

    #[test]
    fn fit_averages_and_gg_is_letterboxed() {
        let src: Vec<u32> = (0..512 * 384).map(|i| if i % 2 == 0 { 0xFF0000 } else { 0x000000 }).collect();
        let out = fit(&src, 512, 384, 256, 192);
        assert_eq!(out[0], 0x800000, "two dots, one red one black");
        assert!(fit(&[], 0, 0, 4, 4).iter().all(|&p| p == 0));
        let gg = picture_of(&vec![0xFFFFFF; 160 * 144], 160, 144, true);
        assert_eq!(gg.len(), PIC_W * PIC_H);
        // 160x144 at 192 lines is 213 wide: 21 black columns on the left, 22 on the right
        assert_eq!((gg[0], gg[20], gg[21], gg[21 + 212], gg[21 + 213]), (0, 0, 0xFFFFFF, 0xFFFFFF, 0));
    }

    #[test]
    fn carts_are_tagged_and_coded() {
        let dir = temp_dir("probe");
        let sms = hello_in(&dir, "Hello Test (World).sms");
        let gg = hello_in(&dir, "Hello Test (Japan).gg");
        fs::write(dir.join("Empty.sms"), b"").unwrap();
        let (info, tag) = SmsPlatform.probe_system(&sms);
        assert_eq!((info.code.as_str(), tag.as_str(), info.save.as_str()), ("SMS", "sms", "battery"), "hello's header has product 0");
        assert_eq!(SmsPlatform.probe_system(&gg).1, "gg", "the extension decides");
        let got = scan_collect(std::slice::from_ref(&dir), &[], &SmsPlatform);
        assert_eq!(got.len(), 3);
        assert!(got.iter().find(|e| e.path.ends_with("Empty.sms")).unwrap().unreadable.is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_zip_is_listed_and_boots() {
        let dir = temp_dir("zip");
        let path = dir.join("Hello (World).zip");
        let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        z.start_file("Hello (World).sms", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut z, HELLO).unwrap();
        z.finish().unwrap();
        assert!(SmsPlatform.extensions().contains(&"zip"));
        assert_eq!(SmsPlatform.probe_system(&path).1, "sms");
        let mut c = Console::open(&path).unwrap();
        c.run_frame();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn region_override_and_name_tags() {
        let dir = temp_dir("region");
        let jp = hello_in(&dir, "Hello (Japan).sms");
        assert_eq!(Console::open(&jp).unwrap().sms.bus.region, Region::Japan, "the name's tag");
        let export = Boot { region: Some(Region::Export), ..Boot::default() };
        assert_eq!(Console::open_with(&jp, export).unwrap().sms.bus.region, Region::Export, "the setting wins");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn slot_format_is_chry_and_resume_is_slot_9() {
        assert_eq!(&SMS_SLOTS.magic, b"CHRY");
        assert_eq!((SMS_SLOTS.frame_w, SMS_SLOTS.frame_h), (256, 192));
        assert!(RESUME_SLOT as usize > crate::slots::SLOTS, "outside the eight slots");
        let p = slot_path(Path::new("C:/Games/Alex Kidd (USA).sms"), RESUME_SLOT);
        assert_eq!(p, PathBuf::from("C:/Games/Alex Kidd (USA).s9.state"));
        assert_eq!(
            save_path(Path::new("D:/saves"), Path::new("E:/sms/Phantasy Star (USA).zip")),
            PathBuf::from("D:/saves/Phantasy Star (USA).sav")
        );
    }

    #[test]
    fn battery_ram_round_trips_through_its_file() {
        let d = temp_dir("sav");
        let sav = d.join("Hello.sav");
        let mut c = console();
        let mut mgr = SaveManager::new(sav.clone());
        assert!(!mgr.load(&mut Machine::new(&mut c)).unwrap(), "no battery file yet");
        assert!(c.save_data().is_none(), "hello never maps cart RAM");
        // what a game's save leaves: cart RAM written through the mapper
        c.sms.bus.cart_ram[5] = 0x42;
        c.sms.bus.cart_ram_used = true;
        c.sms.bus.cart_ram_dirty = true;
        mgr.poll(&mut Machine::new(&mut c));
        assert!(mgr.is_pending());
        assert!(mgr.flush(&mut Machine::new(&mut c)).unwrap());
        let on_disk = fs::read(&sav).unwrap();
        assert_eq!((on_disk.len(), on_disk[5]), (32 * 1024, 0x42));
        let mut fresh = console();
        assert!(SaveManager::new(sav.clone()).load(&mut Machine::new(&mut fresh)).unwrap());
        assert!(!fresh.save_dirty(), "loading does not dirty the RAM");
        assert_eq!(fresh.save_data().unwrap()[5], 0x42);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn slots_round_trip_a_real_machine() {
        use crate::slots::SlotError;
        let rom = temp_dir("slots-rt").join("game.sms");
        let mut c = console();
        for _ in 0..3 {
            c.run_frame();
        }
        let frame = c.frame_count();
        let meta = SMS_SLOTS.save(&Machine::new(&mut c), &rom, 2, 458).unwrap();
        assert_eq!((meta.slot, meta.frame, meta.play_secs), (2, frame, 458));
        assert!(meta.broken.is_none());
        assert_eq!(meta.frame_full, c.picture());
        let pic = read_png(&rom.with_file_name("game.s2.png")).expect("slot picture");
        assert_eq!((pic.w, pic.h, pic.rgb), (PIC_W, PIC_H, c.picture_rgb()));
        for _ in 0..5 {
            c.run_frame();
        }
        let m2 = SMS_SLOTS.load(&mut Machine::new(&mut c), &rom, 2).unwrap();
        assert_eq!((c.frame_count(), m2.frame), (frame, frame));
        // a future state version is listed, not loaded
        let mut bytes = SMS_SLOTS.encode(10, 0, 1, &vec![0u16; PIC_W * PIC_H], &c.save_state());
        bytes[32..36].copy_from_slice(&(STATE_VERSION + 1).to_le_bytes());
        fs::write(slot_path(&rom, 3), &bytes).unwrap();
        assert!(SMS_SLOTS.read_meta(&rom, 3).unwrap().broken.unwrap().contains("state format"));
        fs::write(slot_path(&rom, 4), b"nonsense").unwrap();
        assert!(matches!(SMS_SLOTS.load(&mut Machine::new(&mut c), &rom, 4), Err(SlotError::Corrupt(_))));
    }

    #[test]
    fn buttons_and_battery_survive_reset_and_load() {
        let mut c = console();
        c.set_buttons(crate::input::B1);
        c.run_frame();
        let s = c.save_state();
        c.sms.set_pad(0, 0);
        c.load_state(&s).unwrap();
        assert_eq!(c.sms.bus.pads[0], crate::input::B1 as u8, "the buttons as the host holds them");
        c.sms.bus.cart_ram[1] = 9;
        c.sms.bus.cart_ram_dirty = true;
        c.reset().unwrap();
        assert_eq!(c.frame_count(), 0, "a fresh boot");
        assert_eq!(c.sms.bus.pads[0], crate::input::B1 as u8);
        assert_eq!(c.sms.bus.cart_ram[1], 9, "the battery RAM stays across a power cycle");
        assert!(c.save_dirty(), "and is still owed to its file");
    }

    #[test]
    fn audio_has_the_emulated_length() {
        let mut c = console();
        let mut out = Vec::new();
        for _ in 0..60 {
            c.run_frame();
            c.drain_audio(&mut out);
        }
        let want = c.sms.bus.cycles as f64 * crate::config::AUDIO_RATE as f64 / cherry_core::CPU_HZ as f64;
        assert!((out.len() as f64 - want).abs() <= 1.0, "{} vs {want}", out.len());
    }

    #[test]
    fn colours_and_names() {
        assert_eq!(bgr555(0xFF0000), 0x001F);
        assert_eq!(bgr555(0x0000FF), 0x7C00);
        assert_eq!(save_name("none"), "no save");
        assert_eq!((system_tag(System::Sms), system_tag(System::Gg)), ("SMS", "GG"));
    }

    #[test]
    fn title_capture_and_cover_are_named_by_the_stem() {
        let dir = temp_dir("capture");
        let rom = hello_in(&dir, "Hello Test (World).sms");
        let captures = dir.join("cache").join("captures");
        let capture = captures.join("title.png");
        let art = SmsPlatform.capture_title(&rom, &capture).expect("title capture");
        assert_eq!((art.w, art.h), (PIC_W, PIC_H));
        crate::library::capture::write_cover(&captures, &rom, &capture);
        assert!(crate::library::capture::cover_path(&captures, &rom).is_file(), "the cover");
        let _ = fs::remove_dir_all(&dir);
    }
}
