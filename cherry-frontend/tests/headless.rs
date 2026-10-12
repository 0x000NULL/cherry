//! The headless runner end to end: `cherry --headless --frames N --dump out.png hello.sms` exits
//! 0, prints a 16-digit frame hash and writes the picture at its own size; `--bench` prints its
//! one line; a broken image exits 2.

use std::process::Command;

const HELLO: &[u8] = include_bytes!("../../tests/roms/bin/hello.sms");

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cherry-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn headless_dumps_the_picture() {
    let dir = scratch("headless");
    let rom = dir.join("hello.sms");
    std::fs::write(&rom, HELLO).unwrap();
    let png = dir.join("out.png");
    let out =
        Command::new(env!("CARGO_BIN_EXE_cherry")).args(["--headless", "--frames", "60", "--dump"]).arg(&png).arg(&rom).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8(out.stdout).unwrap();
    // tests/golden.toml's hello at frame 60: the same hash through the frontend's runner
    assert_eq!(stdout.trim(), "ffe83157e1b67e01", "frame hash line: {stdout:?}");
    let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&png).unwrap()));
    let info = dec.read_info().unwrap();
    assert_eq!((info.info().width, info.info().height), (256, 192));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn bench_prints_one_line() {
    let dir = scratch("bench");
    let rom = dir.join("hello.sms");
    std::fs::write(&rom, HELLO).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_cherry")).args(["--bench", "90", "--no-audio"]).arg(&rom).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let line = String::from_utf8(out.stdout).unwrap();
    assert!(line.starts_with("bench \"hello\" frames=90 fps=") && line.contains(" p99=") && line.contains(" hash="), "{line}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn bad_image_exits_2() {
    let dir = scratch("badrom");
    let rom = dir.join("empty.sms");
    std::fs::write(&rom, []).unwrap();
    let st = Command::new(env!("CARGO_BIN_EXE_cherry")).arg("--headless").arg(&rom).status().unwrap();
    assert_eq!(st.code(), Some(2));
    std::fs::remove_dir_all(&dir).ok();
}
