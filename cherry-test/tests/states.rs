//! Save states and battery RAM on Cherry's own ROMs: a state taken mid-run and loaded later
//! continues exactly as the uninterrupted run (same frames, same machine), keeps the cart's ROM,
//! and refuses data that is not a state.

use cherry_core::Sms;

fn run(sms: &mut Sms, frames: u32) {
    for _ in 0..frames {
        sms.run_frame();
    }
}

#[test]
fn a_state_continues_exactly() {
    for name in ["hello", "vdptest"] {
        let mut sms = cherry_test::open(&cherry_test::own_rom(name)).unwrap();
        run(&mut sms, 7);
        let state = sms.save_state();
        run(&mut sms, 50);
        let want = (cherry_test::frame_hash(&sms), sms.save_state());
        // a different machine state, then back
        run(&mut sms, 13);
        sms.load_state(&state).unwrap();
        assert_eq!(sms.save_state(), state, "{name}: the state loads as it was saved");
        run(&mut sms, 50);
        assert_eq!((cherry_test::frame_hash(&sms), sms.save_state()), want, "{name}: the run after loading");
    }
}

#[test]
fn a_loaded_state_shows_its_picture() {
    let mut sms = cherry_test::open(&cherry_test::own_rom("hello")).unwrap();
    run(&mut sms, 60);
    let (hash, state) = (cherry_test::frame_hash(&sms), sms.save_state());
    let mut fresh = cherry_test::open(&cherry_test::own_rom("hello")).unwrap();
    fresh.load_state(&state).unwrap();
    assert_eq!(cherry_test::frame_hash(&fresh), hash);
}

#[test]
fn bad_states_leave_the_machine_alone() {
    let mut sms = cherry_test::open(&cherry_test::own_rom("hello")).unwrap();
    run(&mut sms, 5);
    let before = sms.save_state();
    assert!(sms.load_state(b"nonsense").is_err());
    assert!(sms.load_state(&before[..before.len() / 2]).is_err(), "a cut state");
    assert_eq!(sms.save_state(), before);
}

#[test]
fn battery_ram_round_trips() {
    let mut sms = cherry_test::open(&cherry_test::own_rom("hello")).unwrap();
    assert!(sms.save_ram().is_none(), "hello never maps cart RAM");
    let mut file = vec![0u8; 0x2000];
    file[0x123] = 0x5A;
    sms.load_save_ram(&file);
    assert!(!sms.take_save_dirty(), "loading the file is not a change");
    let ram = sms.save_ram().expect("a battery file makes it a battery cart");
    assert_eq!((ram.len(), ram[0x123]), (0x8000, 0x5A));
}
