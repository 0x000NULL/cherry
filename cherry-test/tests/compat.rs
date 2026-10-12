//! tests/compat.toml: the exit titles from CHERRY_ROMS (skipped when it is unset; never required).
//! Each file's sha1 must match, its header must carry the pinned product and region codes, it
//! must boot as the pinned system, and it must run its frames. Shots (`[[title.shot]]`) with a
//! `hash` must hash exactly; one without is waiting for its contact-sheet review
//! and prints its hash. `CHERRY_COMPAT_ONLY=<name>` narrows the run; `CHERRY_COMPAT_DUMP=<dir>`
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
    let script = match &t.input {
        Some(f) => cherry_test::InputScript::load(&ws.join("tests/inputs").join(f)).map_err(|e| e.to_string())?,
        None => cherry_test::InputScript::default(),
    };
    let frames = t.shot.iter().map(|s| s.frame).max().unwrap_or(SMOKE_FRAMES);
    let mut sms = Sms::new(&cart, false);
    let mut bad = Vec::new();
    cherry_test::run_with_input(&mut sms, &script, frames, |f, s| {
        for shot in t.shot.iter().filter(|s| s.frame == f) {
            let got = format!("{:016x}", cherry_test::frame_hash(s));
            if let Some(d) = dump
                && let Err(e) = cherry_test::write_png(s, &d.join(format!("{}-{f}.png", t.name)))
            {
                bad.push(e.to_string());
            }
            match &shot.hash {
                Some(want) if *want != got => bad.push(format!("frame {f}: {got}, want {want}")),
                Some(_) => {}
                None => eprintln!("{} frame {f}: {got} (not pinned)", t.name),
            }
        }
    })
    .map_err(|e| e.to_string())?;
    if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
}
