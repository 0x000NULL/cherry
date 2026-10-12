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

/// Phantasy Star (Japan) on a Japanese machine finds the FM unit (port F2h), switches the PSG off
/// and plays its music on the YM2413 (CHERRY_ROMS; the M4 FM title).
#[test]
fn phantasy_star_japan_plays_fm() {
    let Some(roms) = cherry_test::roms_dir() else {
        eprintln!("CHERRY_ROMS unset: skipped");
        return;
    };
    let jp = roms.join("sms/Phantasy Star (JP) (1987) (Role Playing Game) (Sega Master System).sms");
    let mut sms = cherry_test::open(&jp).unwrap();
    let mut sound = Vec::new();
    for _ in 0..1200 {
        sms.run_frame();
        sms.drain_audio(&mut sound);
    }
    assert_eq!(sms.bus.audio_ctrl, 0x01, "FM on, PSG off");
    assert!(sms.bus.psg.mute);
    let fm = sms.bus.fm.as_ref().unwrap();
    assert!(fm.ch.iter().any(|c| c.key && c.inst != 0), "ROM instruments keyed");
    let tail = &sound[sound.len() / 2..];
    let rms = (tail.iter().map(|s| (s[0] as f64).powi(2)).sum::<f64>() / tail.len() as f64).sqrt();
    assert!(rms > 300.0, "the music is heard: rms {rms:.0}");
    // the same game on an export machine has no FM unit and plays the PSG
    let us = roms.join("sms/Phantasy Star (USA, Europe) (Rev A).sms");
    assert!(cherry_test::open(&us).unwrap().bus.fm.is_none());
}
