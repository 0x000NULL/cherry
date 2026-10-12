//! The sound: Cherry's psgtest.sms (tests/roms/psgtest) sets tone 0 to 0FEh at full volume, which
//! must be heard at 440.4 Hz (clock / (2 x 16 x 254)) at the full-volume level, on both sides,
//! for exactly the emulated time.

#[test]
fn psgtest_plays_440_hz() {
    let mut sms = cherry_test::open(&cherry_test::own_rom("psgtest")).unwrap();
    let mut sound = Vec::new();
    for _ in 0..60 {
        sms.run_frame();
        sms.drain_audio(&mut sound);
    }
    let want = sms.bus.cycles as f64 * 44_100.0 / cherry_core::CPU_HZ as f64;
    assert!((sound.len() as f64 - want).abs() < 1.0, "{} samples for {want}", sound.len());
    // the second half second: the DC blocker has settled
    let start = sound.len() / 2;
    let tail = &sound[start..];
    let rises = tail.windows(2).filter(|w| w[0][0] < 0 && w[1][0] >= 0).count();
    let secs = tail.len() as f64 / 44_100.0;
    let hz = rises as f64 / secs;
    assert!((hz - 440.4).abs() < 3.0, "{hz:.1} Hz");
    // a square wave of a quarter of full scale (one channel of four), centred
    let peak = tail.iter().map(|s| s[0].unsigned_abs()).max().unwrap();
    assert!((3500..=4600).contains(&peak), "peak {peak}");
    assert!(tail.iter().all(|s| s[0] == s[1]), "the Master System is mono: both sides alike");
}
