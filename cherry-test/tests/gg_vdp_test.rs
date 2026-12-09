//! enik2's Game Gear build of FluBBa's SMS VDP Test (`CHERRY_TESTS_DIR/enik2/VDPTEST_GG.sms`,
//! 2019-07-20; no licence stated, fetched from its author's post on SMS Power! by
//! scripts/fetch-tests, never redistributed). Its menu's "GG 2 ASIC" entry runs FluBBa's three
//! pages with the values enik2 measured on a 2-ASIC Game Gear (the original model) in SMS mode:
//! the V counter steps, the flags and the IRQs come later in the line than on a Master System.
//! Cherry's Game Gear machine runs it (the cart forced to a Game Gear) and reads each check's
//! result byte from C900h + n - 1, as vdp_test.rs.
//!
//! Every check must pass except those in `KNOWN_FAILING`, each documented in COMPAT "Game Gear VDP
//! Test" with its cause; the list only shrinks.

use cherry_core::Sms;
use cherry_core::cart::{Cart, System};

/// (result number, page): 1-19 data, 21-36 misc, 41-60 sprites.
const CHECKS: [usize; 55] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 41,
    42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60,
];

const KNOWN_FAILING: &[usize] = &[];

const NOT_RUN: u8 = 0xEE;
/// The frame showing the test's last page, "Testing X-Scroll latchtime / Column should be
/// straight": it writes register 8 on every line at H count F4h (before the latch: this line)
/// and F5h (after it: the next), so the column stays straight only with the latch in between.
const XSCROLL_FRAME: u32 = 2700;
const FRAMES: u32 = 2800;

#[test]
fn gg_2asic_vdp_test() {
    let Some(dir) = cherry_test::tests_dir() else {
        eprintln!("skip: CHERRY_TESTS_DIR unset");
        return;
    };
    let p = dir.join("enik2").join("VDPTEST_GG.sms");
    if !p.is_file() {
        assert!(!cherry_test::file_required(&p), "{} is missing (run scripts/fetch-tests.ps1)", p.display());
        eprintln!("skip: {} missing", p.display());
        return;
    }
    let (bytes, _) = cherry_test::read_image(&p).unwrap();
    let cart = Cart::load(&bytes, Some("gg")).unwrap();
    assert_eq!(cart.system, System::Gg);
    let mut sms = Sms::new(&cart, false);
    sms.bus.ram[0x0900..0x0900 + 60].fill(NOT_RUN);
    let script = cherry_test::InputScript::load(&cherry_test::workspace().join("tests/inputs/flubba-vdptest-gg2.toml")).unwrap();
    let mut column = Vec::new();
    cherry_test::run_with_input(&mut sms, &script, FRAMES, |f, m| {
        if f == XSCROLL_FRAME {
            // the column's left edge on each line below the text: the first dark pixel in x < 64
            for y in 16..192 {
                let row = &m.bus.vdp.fb[y * 256..y * 256 + 64];
                column.push(row.iter().position(|&p| (p >> 16 & 0xFF) + (p >> 8 & 0xFF) + (p & 0xFF) < 200));
            }
        }
    })
    .unwrap();
    let first = column[0];
    assert!(first.is_some() && column.iter().all(|&x| x == first), "the X-scroll column is not straight: {column:?}");
    let mut report = Vec::new();
    let mut bad = Vec::new();
    for n in CHECKS {
        let r = sms.bus.ram[0x0900 + n - 1];
        // "VCounter values" stores the standard it matched: 02h NTSC (a Game Gear).
        let pass = if n == 21 { r == 0x02 } else { r == 0 };
        let known = KNOWN_FAILING.contains(&n);
        report.push(format!("{n:2} {r:02x} {}", if pass { "ok" } else { "ERROR" }));
        if pass == known {
            bad.push(format!("{n}: {}", if pass { "passes now: take it off KNOWN_FAILING" } else { "fails" }));
        }
    }
    eprintln!("{}", report.join("\n"));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
