//! Cherry's own test ROMs (tests/roms, MIT, built by scripts/build-test-roms with WLA-DX).
//!
//! hello.sms (the app golden) must reach MainLoop (fixed at 0070h) and sit there on HALT, with the
//! frame interrupt counting every frame at C010h.

use cherry_core::Sms;

const MAIN_LOOP: u16 = 0x0070;
const FRAME_COUNT: usize = 0x0010; // C010h in work RAM

#[test]
fn hello_reaches_its_main_loop() {
    let Some(p) = cherry_test::own_rom("hello") else { return };
    let cart = cherry_test::load_cart(&p).unwrap();
    let h = cart.header.as_ref().expect("hello.sms has a header (.smstag)");
    assert_eq!((h.offset, h.region_code), (0x7FF0, 4));
    let mut sms = Sms::new(&cart, false);
    for _ in 0..60 {
        sms.run_frame();
    }
    let pc = sms.cpu.pc;
    assert!((MAIN_LOOP..MAIN_LOOP + 3).contains(&pc), "PC {pc:04x} is outside MainLoop");
    assert!(sms.cpu.halted || pc != MAIN_LOOP, "not waiting on HALT");
    let count = |s: &Sms| u16::from_le_bytes([s.bus.ram[FRAME_COUNT], s.bus.ram[FRAME_COUNT + 1]]);
    // Init clears the VRAM a byte at a time (about 11 frames); from then on every frame counts.
    let at60 = count(&sms);
    assert!(at60 >= 40, "only {at60} frame interrupts in 60 frames");
    for _ in 0..10 {
        sms.run_frame();
    }
    assert_eq!(count(&sms), at60 + 10, "one frame interrupt per frame");
    assert_eq!(sms.frame_size(), (256, 192));
}
