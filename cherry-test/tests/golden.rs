//! tests/golden.toml: test-ROM screen goldens. Each `[[golden]]` runs its ROM (`own:<name>` for
//! Cherry's own tests/roms/bin/<name>.sms, `tests:<path>` under CHERRY_TESTS_DIR) with an optional input
//! script, and every `[[golden.shot]]` with a `hash` must match the frame hash exactly. A shot
//! without one is not pinned yet (it waits for its contact-sheet review): it runs
//! and prints its hash. A pinned shot with `pending` is checked like any other; the milestone it
//! names re-pins it. `CHERRY_GOLDEN_DUMP=<dir>` writes every shot as `<name>-<frame>.png`
//! there (the contact sheet); `CHERRY_GOLDEN_ONLY=<name>` narrows the run.

use cherry_core::Sms;
use std::path::PathBuf;

#[derive(serde::Deserialize)]
struct Goldens {
    #[serde(default)]
    golden: Vec<Golden>,
}

#[derive(serde::Deserialize)]
struct Golden {
    name: String,
    rom: String,
    /// An input script, relative to tests/inputs.
    #[serde(default)]
    input: Option<String>,
    shot: Vec<Shot>,
}

#[derive(serde::Deserialize)]
struct Shot {
    frame: u32,
    #[serde(default)]
    hash: Option<String>,
    /// Pinned, but known to change at this milestone (the screen shows known failures).
    #[serde(default)]
    #[allow(dead_code)]
    pending: Option<String>,
}

#[test]
fn golden_screens() {
    let ws = cherry_test::workspace();
    let goldens: Goldens = toml::from_str(&std::fs::read_to_string(ws.join("tests/golden.toml")).unwrap()).unwrap();
    let only = std::env::var("CHERRY_GOLDEN_ONLY").ok();
    let dump = std::env::var_os("CHERRY_GOLDEN_DUMP").map(PathBuf::from);
    if let Some(d) = &dump {
        std::fs::create_dir_all(d).unwrap();
    }
    let mut failures = Vec::new();
    for g in &goldens.golden {
        if only.as_deref().is_some_and(|o| o != g.name) {
            continue;
        }
        let rom = if let Some(name) = g.rom.strip_prefix("own:") {
            Some(cherry_test::own_rom(name))
        } else if let Some(rel) = g.rom.strip_prefix("tests:") {
            cherry_test::tests_dir().map(|d| d.join(rel)).filter(|p| {
                let ok = p.is_file();
                assert!(ok || !cherry_test::tests_required(), "{} is missing (run scripts/fetch-tests.ps1)", p.display());
                ok
            })
        } else {
            panic!("{}: rom must start with own: or tests:", g.name)
        };
        let Some(rom) = rom else {
            eprintln!("skip: {}", g.name);
            continue;
        };
        let script = match &g.input {
            Some(f) => cherry_test::InputScript::load(&ws.join("tests/inputs").join(f)).unwrap(),
            None => cherry_test::InputScript::default(),
        };
        let mut sms: Sms = cherry_test::open(&rom).unwrap();
        let frames = g.shot.iter().map(|s| s.frame).max().unwrap_or(0);
        cherry_test::run_with_input(&mut sms, &script, frames, |f, s| {
            for shot in g.shot.iter().filter(|s| s.frame == f) {
                let got = format!("{:016x}", cherry_test::frame_hash(s));
                if let Some(d) = &dump {
                    cherry_test::write_png(s, &d.join(format!("{}-{f}.png", g.name))).unwrap();
                }
                match &shot.hash {
                    Some(want) if *want != got => failures.push(format!("{} frame {f}: {got}, want {want}", g.name)),
                    Some(_) => {}
                    None => eprintln!("{} frame {f}: {got} (not pinned)", g.name),
                }
            }
        })
        .unwrap();
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
