//! FluBBa's SMS VDP Test v1.31 (`CHERRY_TESTS_DIR/flubba/VDPTEST.sms`; no licence stated, fetched
//! from SMS Power! by scripts/fetch-tests, never redistributed). Its "SMS VDP Test" runs three
//! pages (data, misc, sprites) and stores each check's result at C900h + n - 1: 00h passes, FFh
//! fails. The bytes are preset to NOT_RUN, so a page that never ran cannot pass.
//!
//! Every check must pass except those in `KNOWN_FAILING`, each documented in COMPAT "SMS VDP
//! Test" with its cause. The list only shrinks: a known failure that starts passing fails this
//! test too, so it gets removed (with COMPAT updated) the moment it is fixed.

use cherry_core::Sms;

/// (result number, the check's name on screen), in screen order: results 1-19 are the data page,
/// 21-36 misc, 41-60 sprites (the test's own print order).
const CHECKS: [(usize, &str); 55] = [
    (1, "Normal read/write"),
    (2, "Read after code1 wr"),
    (3, "Read after code2 wr"),
    (4, "Read after code3 wr"),
    (5, "Write after code0 wr"),
    (6, "Write after code2 wr"),
    (7, "Write after code3 wr"),
    (8, "Mixed read/write"),
    (9, "VRAM wr set VDPbuffer"),
    (10, "CRAM wr set VDPbuffer"),
    (11, "1byte wr sets rd adr"),
    (12, "1byte wr sets wr adr"),
    (13, "1byte wr keeps wr mode"),
    (14, "Address wraps at $3FFF"),
    (15, "VRAM & CRAM share adr"),
    (16, "Rd VDPCtrl reset latch"),
    (17, "Rd VDPData reset latch"),
    (18, "Wr VDPData reset latch"),
    (19, "Unused regs, no effect"),
    (21, "VCounter values"),
    (22, "HCounter keeps value"),
    (23, "HC change on TH 0->1"),
    (24, "HCounter correct"),
    (25, "VCounter chg time"),
    (26, "VDP Register mirrors"),
    (27, "VDP data mirrors"),
    (28, "VDP ctrl mirrors"),
    (29, "VCounter mirrors"),
    (30, "HCounter mirrors"),
    (31, "Frame IRQ VCount"),
    (32, "Frame IRQ HCount"),
    (33, "Line IRQ VCount"),
    (34, "Line IRQ HCount"),
    (35, "VINT flag HCount"),
    (36, "VINT flag keept"),
    (41, "No sprite collision"),
    (42, "No disp, no spr col"),
    (43, "9th sprite no col"),
    (44, "Transp pixl, no col"),
    (45, "Offscreen X, no col"),
    (46, "Offscreen Y, col"),
    (47, "Sprite collision"),
    (48, "Colflag keept in vbl"),
    (49, "Spr col behind tile"),
    (50, "Spr col correct line"),
    (51, "Spr col many lines"),
    (52, "Spr col correct HC"),
    (53, "No sprite overflow"),
    (54, "No disp, spr ovr"),
    (55, "Offscreen Y, no ovr"),
    (56, "Sprite overflow"),
    (57, "Ovrflag keept in vbl"),
    (58, "Spr ovr correct line"),
    (59, "Spr ovr many lines"),
    (60, "Spr ovr correct HC"),
];

/// Cycle-exact H count checks, all off by a count or two (COMPAT "SMS VDP Test": where in an I/O
/// cycle the Z80 samples the port, and where in an instruction it samples /INT): M7.
const KNOWN_FAILING: &[usize] = &[
    32, // Frame IRQ HCount
    34, // Line IRQ HCount
    35, // VINT flag HCount
    52, // Spr col correct HC
    60, // Spr ovr correct HC
];

/// A result byte the test never wrote.
const NOT_RUN: u8 = 0xEE;
/// Frames to run: all three pages done.
const FRAMES: u32 = 2600;

#[test]
fn flubba_sms_vdp_test() {
    let Some(dir) = cherry_test::tests_dir() else {
        eprintln!("skip: CHERRY_TESTS_DIR unset");
        return;
    };
    let p = dir.join("flubba").join("VDPTEST.sms");
    if !p.is_file() {
        assert!(!cherry_test::tests_required(), "{} is missing (run scripts/fetch-tests.ps1)", p.display());
        eprintln!("skip: {} missing", p.display());
        return;
    }
    let mut sms: Sms = cherry_test::open(&p).unwrap();
    // Results not written stay NOT_RUN (zeroed RAM would read as a pass).
    sms.bus.ram[0x0900..0x0900 + 60].fill(NOT_RUN);
    // B1 on the menu's first entry ("SMS VDP Test"), then a button per results page: the sprite
    // page runs after the misc page's button and is on screen from about frame 2210.
    let script = cherry_test::InputScript::load(&cherry_test::workspace().join("tests/inputs/flubba-vdptest.toml")).unwrap();
    cherry_test::run_with_input(&mut sms, &script, FRAMES, |_, _| {}).unwrap();
    let mut report = Vec::new();
    let mut bad = Vec::new();
    for (n, name) in CHECKS {
        let r = sms.bus.ram[0x0900 + n - 1];
        // "VCounter values" stores the standard it matched: 01h PAL, 02h NTSC (Cherry runs NTSC).
        let pass = if n == 21 { r == 0x02 } else { r == 0 };
        let known = KNOWN_FAILING.contains(&n);
        report.push(format!("{n:2} {name:24} {r:02x} {}", if pass { "ok" } else { "ERROR" }));
        if pass == known {
            bad.push(format!("{n} {name}: {}", if pass { "passes now: take it off KNOWN_FAILING" } else { "fails" }));
        }
    }
    eprintln!("{}", report.join("\n"));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
