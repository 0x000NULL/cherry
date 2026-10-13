//! tests/compat.toml: the exit titles from CHERRY_ROMS (skipped when it is unset; never required).
//! Each file's sha1 must match, its header must carry the pinned product and region codes, it
//! must boot as the pinned system, and it must run its frames. Shots (`[[title.shot]]`) with a
//! `hash` must hash exactly; one without is waiting for its contact-sheet review
//! and prints its hash. A `[title.power_cycle]` boots the cart again with the battery RAM the
//! first run left (the run must have used it) and plays its own input and shots: a game's save
//! surviving the power-off. The same input without the battery RAM must end on another picture. `CHERRY_COMPAT_ONLY=<name>` narrows the run; `CHERRY_COMPAT_DUMP=<dir>`
//! writes every shot as `<name>-<frame>.png` there (never under CHERRY_ROMS).

use cherry_core::Sms;
use cherry_core::cart::System;
use std::path::Path;

#[derive(serde::Deserialize)]
struct Compat {
    title: Vec<Title>,
}

#[derive(serde::Deserialize)]
struct Title {
    name: String,
    file: String,
    sha1: String,
    system: String,
    product: u32,
    region_code: u8,
    #[serde(default)]
    shot: Vec<Shot>,
    #[serde(default)]
    #[allow(dead_code)]
    pending: Option<String>,
    /// The region override (`"japan"` / `"export"`), as the frontend's setting gives it.
    #[serde(default)]
    region: Option<String>,
    /// The region the file name and header give before any override, checked.
    #[serde(default)]
    region_from_name: Option<String>,
    /// An input script, relative to tests/inputs.
    #[serde(default)]
    input: Option<String>,
    #[serde(default)]
    power_cycle: Option<PowerCycle>,
}

/// A second boot with the first run's battery RAM.
#[derive(serde::Deserialize)]
struct PowerCycle {
    input: String,
    shot: Vec<Shot>,
}

#[derive(serde::Deserialize)]
struct Shot {
    frame: u32,
    #[serde(default)]
    hash: Option<String>,
}

/// Frames to run a title with no pinned shots: ten seconds.
const SMOKE_FRAMES: u32 = 600;

#[test]
fn compat_titles() {
    let Some(roms) = cherry_test::roms_dir() else {
        eprintln!("skip: CHERRY_ROMS unset");
        return;
    };
    let ws = cherry_test::workspace();
    let dump = std::env::var_os("CHERRY_COMPAT_DUMP").map(std::path::PathBuf::from);
    if let Some(d) = &dump {
        assert!(!d.starts_with(&roms), "CHERRY_COMPAT_DUMP must not be under CHERRY_ROMS");
        std::fs::create_dir_all(d).unwrap();
    }
    let compat: Compat = toml::from_str(&std::fs::read_to_string(ws.join("tests/compat.toml")).unwrap()).unwrap();
    let only = std::env::var("CHERRY_COMPAT_ONLY").ok();
    let mut failures = Vec::new();
    for t in &compat.title {
        if only.as_deref().is_some_and(|o| o != t.name) {
            continue;
        }
        if let Err(e) = check(&roms, &ws, t, dump.as_deref()) {
            failures.push(format!("{}: {e}", t.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn check(roms: &Path, ws: &Path, t: &Title, dump: Option<&Path>) -> Result<(), String> {
    let path = roms.join(&t.file);
    let (bytes, ext) = cherry_test::read_image(&path).map_err(|e| e.to_string())?;
    let sha1 = sha1_smol::Sha1::from(&bytes).digest().to_string();
    if sha1 != t.sha1 {
        return Err(format!("sha1 {sha1}, want {}", t.sha1));
    }
    let mut cart = cherry_core::cart::Cart::load(&bytes, Some(&ext)).map_err(|e| e.to_string())?;
    cart.apply_name_region(&path.file_name().unwrap_or_default().to_string_lossy());
    if let Some(want) = &t.region_from_name {
        let got = if cart.region == cherry_core::cart::Region::Japan { "japan" } else { "export" };
        if got != want {
            return Err(format!("region from the name and header: {got}, want {want}"));
        }
    }
    match t.region.as_deref() {
        Some("japan") => cart.region = cherry_core::cart::Region::Japan,
        Some("export") => cart.region = cherry_core::cart::Region::Export,
        Some(r) => return Err(format!("unknown region {r}")),
        None => {}
    }
    let h = cart.header.as_ref().ok_or("no header")?;
    if (h.product, h.region_code) != (t.product, t.region_code) {
        return Err(format!("header product {} region {:X}, want {} {:X}", h.product, h.region_code, t.product, t.region_code));
    }
    let want = match t.system.as_str() {
        "sms" => System::Sms,
        "gg" => System::Gg,
        s => return Err(format!("unknown system {s}")),
    };
    if cart.system != want {
        return Err(format!("boots as {:?}, want {want:?}", cart.system));
    }
    // NTSC or PAL by the file name (Micro Machines (Europe) runs PAL)
    let pal = cherry_test::is_pal(&path, &cart);
    let mut sms = Sms::new(&cart, pal);
    let mut bad = Vec::new();
    play(&mut sms, ws, t.input.as_deref(), &t.shot, &t.name, dump, &mut bad)?;
    if let Some(pc) = &t.power_cycle {
        let ram = sms.save_ram().ok_or("the first run never used the battery RAM")?.to_vec();
        let mut again = Sms::new(&cart, pal);
        again.load_save_ram(&ram);
        let name = format!("{}-power-cycle", t.name);
        let last = play(&mut again, ws, Some(&pc.input), &pc.shot, &name, dump, &mut bad)?;
        let frames = pc.shot.iter().map(|s| s.frame).max().unwrap_or(SMOKE_FRAMES);
        let mut blank = Sms::new(&cart, pal);
        run_frames(&mut blank, ws, &pc.input, frames)?;
        if last == Some(cherry_test::frame_hash(&blank)) {
            bad.push("the power-cycle run ends the same without the battery RAM".into());
        }
    }
    if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
}

/// Runs an input script (relative to tests/inputs) for the frames of the last of `shots`
/// (SMOKE_FRAMES without any), checking and dumping each shot. Returns the last frame's hash.
fn play(
    sms: &mut Sms,
    ws: &Path,
    input: Option<&str>,
    shots: &[Shot],
    name: &str,
    dump: Option<&Path>,
    bad: &mut Vec<String>,
) -> Result<Option<u64>, String> {
    let script = match input {
        Some(f) => cherry_test::InputScript::load(&ws.join("tests/inputs").join(f)).map_err(|e| e.to_string())?,
        None => cherry_test::InputScript::default(),
    };
    let frames = shots.iter().map(|s| s.frame).max().unwrap_or(SMOKE_FRAMES);
    cherry_test::run_with_input(sms, &script, frames, |f, s| {
        for shot in shots.iter().filter(|s| s.frame == f) {
            let got = format!("{:016x}", cherry_test::frame_hash(s));
            if let Some(d) = dump
                && let Err(e) = cherry_test::write_png(s, &d.join(format!("{name}-{f}.png")))
            {
                bad.push(e.to_string());
            }
            match &shot.hash {
                Some(want) if *want != got => bad.push(format!("{name} frame {f}: {got}, want {want}")),
                Some(_) => {}
                None => eprintln!("{name} frame {f}: {got} (not pinned)"),
            }
        }
    })
    .map_err(|e| e.to_string())?;
    Ok(Some(cherry_test::frame_hash(sms)))
}

/// Runs an input script for `frames` frames.
fn run_frames(sms: &mut Sms, ws: &Path, input: &str, frames: u32) -> Result<(), String> {
    let script = cherry_test::InputScript::load(&ws.join("tests/inputs").join(input)).map_err(|e| e.to_string())?;
    cherry_test::run_with_input(sms, &script, frames, |_, _| {}).map_err(|e| e.to_string())
}
