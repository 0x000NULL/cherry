//! Cherry's test harness library: opening carts, running, hashing and dumping the picture, for
//! the headless runner, the `cherry-test` CLI and the integration tests.

pub mod cpm;

use cherry_core::Sms;
use cherry_core::cart::{Cart, Region, System};
use std::io::Read;
use std::path::{Path, PathBuf};

/// `CHERRY_TESTS_REQUIRED=1`: a missing test directory is a failure, not a skip (CI sets it).
pub fn tests_required() -> bool {
    std::env::var("CHERRY_TESTS_REQUIRED").as_deref() == Ok("1")
}

/// Whether test file `p` must be present: `tests_required()`, except that `CHERRY_SKIP_SMSPOWER=1`
/// (CI: SMS Power! refuses GitHub-hosted runners) makes the files it hosts (flubba/, enik2/) optional.
pub fn file_required(p: &Path) -> bool {
    let smspower = p.components().any(|c| c.as_os_str() == "flubba" || c.as_os_str() == "enik2");
    tests_required() && !(smspower && std::env::var("CHERRY_SKIP_SMSPOWER").as_deref() == Ok("1"))
}

/// A directory from env var `var`, relative paths taken from the workspace root. `None` when
/// unset (tests skip), unless `required` and `CHERRY_TESTS_REQUIRED=1`. `CHERRY_ROMS`
/// (commercial carts) is never required.
fn env_dir(var: &str, required: bool) -> Option<PathBuf> {
    match std::env::var_os(var) {
        Some(d) => {
            let p = PathBuf::from(d);
            Some(if p.is_relative() { workspace().join(p) } else { p })
        }
        None => {
            if required && tests_required() {
                panic!("{var} is unset and CHERRY_TESTS_REQUIRED=1");
            }
            None
        }
    }
}

/// The workspace root.
pub fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The downloaded test-ROM directory (`CHERRY_TESTS_DIR`, filled by `scripts/fetch-tests.ps1`).
pub fn tests_dir() -> Option<PathBuf> {
    env_dir("CHERRY_TESTS_DIR", true)
}

/// The commercial cart directory (`CHERRY_ROMS`, with `sms\` and `gg\`). Read only: never write
/// files beside the carts.
pub fn roms_dir() -> Option<PathBuf> {
    env_dir("CHERRY_ROMS", false)
}

/// The cart extensions Cherry runs.
pub const EXTENSIONS: [&str; 3] = ["sms", "gg", "sg"];

/// Reads a cart image: the file itself, or the first `.sms`/`.gg`/`.sg` inside a `.zip`. Returns
/// the bytes and the extension that decides the system.
pub fn read_image(path: &Path) -> anyhow::Result<(Vec<u8>, String)> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if ext != "zip" {
        let bytes = std::fs::read(path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        return Ok((bytes, ext));
    }
    let f = std::fs::File::open(path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    let mut zip = zip::ZipArchive::new(f)?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let name = entry.name()?.to_string();
        let inner = Path::new(&name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if EXTENSIONS.contains(&inner.as_str()) {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes)?;
            return Ok((bytes, inner));
        }
    }
    anyhow::bail!("{}: no .sms, .gg or .sg inside", path.display())
}

/// Loads a cart (see [`read_image`]), with the region the file name's tags name over the
/// header's ([`Cart::apply_name_region`]).
pub fn load_cart(path: &Path) -> anyhow::Result<Cart> {
    let (bytes, ext) = read_image(path)?;
    let mut cart = Cart::load(&bytes, Some(&ext)).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    cart.apply_name_region(&path.file_name().unwrap_or_default().to_string_lossy());
    Ok(cart)
}

/// Whether the cart at `path` runs PAL: the file name's rule ([`cherry_core::cart::pal_from_name`],
/// the frontend's TV system Auto; COMPAT "TV system").
pub fn is_pal(path: &Path, cart: &Cart) -> bool {
    cherry_core::cart::pal_from_name(&path.file_name().unwrap_or_default().to_string_lossy(), cart.system)
}

/// Powers on a machine with the cart at `path`, NTSC or PAL by its file name ([`is_pal`]).
pub fn open(path: &Path) -> anyhow::Result<Sms> {
    let cart = load_cart(path)?;
    Ok(Sms::new(&cart, is_pal(path, &cart)))
}

/// Opens `path` and runs `frames` frames with no input.
pub fn run(path: &Path, frames: u32) -> anyhow::Result<Sms> {
    let mut sms = open(path)?;
    let mut sound = Vec::new();
    for _ in 0..frames {
        sms.run_frame();
        sms.drain_audio(&mut sound);
        sound.clear();
    }
    Ok(sms)
}

/// The picture as (width, height, RGBA bytes).
pub fn picture(sms: &Sms) -> (u32, u32, Vec<u8>) {
    let (w, h) = sms.frame_size();
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for &p in sms.frame_row(y) {
            rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 0xFF]);
        }
    }
    (w as u32, h as u32, rgba)
}

/// xxh3 of the width, height (u32 LE each) and RGBA bytes: the frame hashes of golden.toml and
/// compat.toml.
pub fn frame_hash(sms: &Sms) -> u64 {
    let (w, h, rgba) = picture(sms);
    let mut buf = Vec::with_capacity(8 + rgba.len());
    buf.extend_from_slice(&w.to_le_bytes());
    buf.extend_from_slice(&h.to_le_bytes());
    buf.extend_from_slice(&rgba);
    xxhash_rust::xxh3::xxh3_64(&buf)
}

/// The picture as a TV shows it (`Sms::screen_size`: a Master System's 256 x 224 with the border
/// bands; what cherry-ffi and the desktop window show), as RGBA.
pub fn screen_picture(sms: &Sms) -> (u32, u32, Vec<u8>) {
    let (w, h) = sms.screen_size();
    let b = sms.border();
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        match sms.screen_row(y) {
            Some(row) => row.iter().for_each(|&p| rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 0xFF])),
            None => (0..w).for_each(|_| rgba.extend_from_slice(&[(b >> 16) as u8, (b >> 8) as u8, b as u8, 0xFF])),
        }
    }
    (w as u32, h as u32, rgba)
}

/// Writes the picture as a PNG.
pub fn write_png(sms: &Sms, path: &Path) -> anyhow::Result<()> {
    write_rgba_png(picture(sms), path)
}

/// Writes the TV picture ([`screen_picture`]) as a PNG.
pub fn write_screen_png(sms: &Sms, path: &Path) -> anyhow::Result<()> {
    write_rgba_png(screen_picture(sms), path)
}

fn write_rgba_png((w, h, rgba): (u32, u32, Vec<u8>), path: &Path) -> anyhow::Result<()> {
    let f = std::fs::File::create(path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&rgba)?;
    Ok(())
}

/// One line saying what was loaded: system, region, size, header.
pub fn boot_line(path: &Path, cart: &Cart) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let system = match cart.system {
        System::Sms => "SMS",
        System::Gg => "GG",
        System::Sg => "SG-1000",
    };
    let region = match cart.region {
        Region::Japan => "Japan",
        Region::Export => "export",
    };
    let header = match &cart.header {
        Some(h) => format!(
            "header at {:04X}h: product {}, version {}, region code {:X}, size code {:X}, checksum {:04X}h",
            h.offset, h.product, h.version, h.region_code, h.size_code, h.checksum
        ),
        None => "no header".to_string(),
    };
    format!("{name}: {system} {region}, {} KB, {header}", cart.rom.len() / 1024)
}

/// Scripted input (TOML): `[[step]]` tables with `at` (frame), `buttons`, `frames` (default 1),
/// and optionally `every` + `until` to repeat.
#[derive(serde::Deserialize, Default, Clone)]
pub struct InputScript {
    #[serde(default)]
    pub step: Vec<Step>,
}

#[derive(serde::Deserialize, Clone)]
pub struct Step {
    pub at: u32,
    #[serde(default)]
    pub buttons: Vec<String>,
    #[serde(default = "one")]
    pub frames: u32,
    /// Repeat every this many frames ...
    pub every: Option<u32>,
    /// ... up to this frame (exclusive; required with `every`).
    pub until: Option<u32>,
}

impl Step {
    /// The step is held during `frame`.
    pub fn covers(&self, frame: u32) -> bool {
        match (self.every, self.until) {
            (Some(n), Some(end)) if n > 0 => frame >= self.at && frame < end && (frame - self.at) % n < self.frames,
            _ => frame >= self.at && frame < self.at + self.frames,
        }
    }
}

fn one() -> u32 {
    1
}

impl InputScript {
    pub fn load(path: &Path) -> anyhow::Result<InputScript> {
        let text = std::fs::read_to_string(path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        Ok(toml::from_str(&text)?)
    }

    /// The buttons held during `frame` (see [`button_bit`]).
    pub fn buttons(&self, frame: u32) -> anyhow::Result<u16> {
        let mut held = 0;
        for s in &self.step {
            if s.covers(frame) {
                for b in &s.buttons {
                    held |= button_bit(b).ok_or_else(|| anyhow::anyhow!("unknown button {b}"))?;
                }
            }
        }
        Ok(held)
    }
}

/// Button names: UP DOWN LEFT RIGHT B1 B2 (also "1", "2") for player 1 in bits 0-5, PAUSE (SMS)
/// or START (GG) in bit 6, and the same pad names with a `P2_` prefix for player 2 in bits 8-13.
pub fn button_bit(name: &str) -> Option<u16> {
    const NAMES: [&str; 6] = ["UP", "DOWN", "LEFT", "RIGHT", "B1", "B2"];
    let n = name.to_ascii_uppercase();
    if n == "PAUSE" || n == "START" {
        return Some(0x40);
    }
    let (base, n) = match n.strip_prefix("P2_") {
        Some(rest) => (8, rest.to_string()),
        None => (0, n),
    };
    let n = match n.as_str() {
        "1" => "B1",
        "2" => "B2",
        s => s,
    };
    let i = NAMES.iter().position(|&x| x == n)?;
    Some(1 << (base + i))
}

/// Applies a [`button_bit`] mask to the machine.
pub fn set_buttons(sms: &mut Sms, held: u16) {
    sms.set_pad(0, held as u8 & 0x3F);
    sms.set_pad(1, (held >> 8) as u8 & 0x3F);
    sms.set_pause(held & 0x40 != 0);
}

/// Runs `frames` frames with an input script, calling `each(frame_number, sms)` after each one
/// (frame numbers start at 1). The sound is dropped (tests/audio.rs checks it).
pub fn run_with_input(sms: &mut Sms, script: &InputScript, frames: u32, each: impl FnMut(u32, &mut Sms)) -> anyhow::Result<()> {
    run_with_input_sound(sms, script, frames, None, each)
}

/// [`run_with_input`], keeping the sound in `sound` when given.
pub fn run_with_input_sound(
    sms: &mut Sms,
    script: &InputScript,
    frames: u32,
    mut sound: Option<&mut Vec<[i16; 2]>>,
    mut each: impl FnMut(u32, &mut Sms),
) -> anyhow::Result<()> {
    let mut drop = Vec::new();
    for f in 0..frames {
        set_buttons(sms, script.buttons(f)?);
        sms.run_frame();
        match sound.as_deref_mut() {
            Some(s) => sms.drain_audio(s),
            None => {
                sms.drain_audio(&mut drop);
                drop.clear();
            }
        }
        each(f + 1, sms);
    }
    Ok(())
}

/// Writes 16-bit stereo PCM as a WAV file.
pub fn write_wav(path: &Path, sound: &[[i16; 2]], rate: u32) -> anyhow::Result<()> {
    let data = (sound.len() * 4) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&2u16.to_le_bytes()); // stereo
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for s in sound {
        b.extend_from_slice(&s[0].to_le_bytes());
        b.extend_from_slice(&s[1].to_le_bytes());
    }
    std::fs::write(path, b).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))
}

/// Cherry's own test ROM `name`: tests/roms/bin/<name>.sms, committed (built from
/// tests/roms/<name> by scripts/build-test-roms; CI rebuilds and diffs it).
pub fn own_rom(name: &str) -> PathBuf {
    let p = workspace().join("tests").join("roms").join("bin").join(format!("{name}.sms"));
    assert!(p.is_file(), "{} is missing", p.display());
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_steps_and_names() {
        let s: InputScript = toml::from_str(
            "[[step]]\nat = 10\nbuttons = [\"b1\"]\nframes = 2\nevery = 5\nuntil = 21\n\
             [[step]]\nat = 3\nbuttons = [\"PAUSE\", \"p2_right\"]\nframes = 2\n",
        )
        .unwrap();
        let held: Vec<u32> = (0..30).filter(|&f| s.buttons(f).unwrap() != 0).collect();
        assert_eq!(held, vec![3, 4, 10, 11, 15, 16, 20]);
        assert_eq!(s.buttons(3).unwrap(), 0x40 | 0x800);
        assert_eq!(button_bit("2"), Some(0x20));
        assert_eq!(button_bit("SELECT"), None);
    }
}
