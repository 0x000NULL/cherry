//! The YM2413 (OPLL): nine two-operator FM channels, or six plus five rhythm voices, in the
//! Japanese Master System and the Mark III's FM Sound Unit.
//!
//! Sources (docs/CLEAN-ROOM.md): Yamaha's YM2413 datasheet and Application Manual (registers,
//! MUL, KSR, KSL, TL, FB, rates, the envelope diagrams, fsam = fM / 72, the rhythm slots, the
//! rhythm outputs doubled), andete's measurement notes on SMS Power! (the 10.9 phase counter
//! and its step, the log-sine / exponent path and its 9-bit output, 128 envelope levels of
//! 0.375 dB, the rate timing and its 4-8 / 5-8 / 6-8 / 7-8 step patterns, the attack levels, the
//! damp phase, AM and vibrato, the modulator-to-carrier and feedback scaling, the modulator's
//! missing release, the register aliases), and the instrument ROM as dumped from a chip
//! (`tables.rs`, made by scripts/make-opll-tables.py). What was not measured is Cherry's own
//! design, listed in docs/COMPAT.md "YM2413": the rhythm voices' phases and noise, the step
//! patterns above rate 51, the damp rate's end, the FM / PSG mix level.
//!
//! The chip makes one sample every 72 master clocks (49,716 Hz from 3.579545 MHz); the console
//! clocks it from the CPU's clock. Each sample, every operator advances its phase and envelope;
//! an operator's output is exp(logsin(phase) + attenuation), addition in the log domain being
//! multiplication by the envelope. [`Opll::run`] steps the chip with the CPU and keeps the last
//! sample in [`Opll::level`] for the mixer (psg.rs) to box-filter with the PSG.

#[rustfmt::skip]
mod tables;

use tables::{ATTACK_NEXT, EXP, KSL, LOGSIN, PATCHES};

/// Master clocks per sample.
pub const CLOCKS_PER_SAMPLE: u32 = 72;

/// MUL, doubled (Yamaha's Table III-1: 1/2, 1, 2, ... 10, 10, 12, 12, 15, 15).
const ML2: [u32; 16] = [1, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 20, 24, 24, 30, 30];

/// Which of every 8 envelope events step, by the rate's low 2 bits (andete 2015-03-20/27,
/// 2016-02-10: 4, 5, 6, 7 of 8; long-short patterns 1-1, 3 long 2 short, 1 long 2 short,
/// 6 short 1 long; 4-of-8 starts on a 0; 5 OR 6 gives 7).
const STEPS: [[u8; 8]; 4] = [[0, 1, 0, 1, 0, 1, 0, 1], [0, 1, 0, 1, 1, 1, 0, 1], [0, 1, 1, 1, 0, 1, 1, 1], [0, 1, 1, 1, 1, 1, 1, 1]];

/// Rates 56-59 step every sample plus these (8, 10, 12, 14 steps in 8 samples: twice rates
/// 52-55; Cherry's arrangement).
const EXTRA: [[u8; 8]; 4] = [[0, 0, 0, 0, 0, 0, 0, 0], [0, 0, 0, 1, 0, 0, 0, 1], [0, 1, 0, 1, 0, 1, 0, 1], [0, 1, 1, 1, 0, 1, 1, 1]];

/// The damp phase's rate (Yamaha's diagram: DP 10 ms for 0 to 48 dB, the decay time of rate
/// 48) and the level that ends it (andete: "closer to -45dB").
const DAMP_RATE: u8 = 12;
const DAMP_END: u8 = 120;

/// The highest attenuation.
const EG_MAX: u8 = 127;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub enum EgState {
    /// After key-on, the envelope falls to near silence before the attack.
    Damp,
    Attack,
    Decay,
    /// The sustain level (sustained tones) or the first release (percussive tones).
    Sustain,
    /// Key off: a released carrier (a modulator keeps its state, andete 2015-12-31).
    #[default]
    Release,
}

#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub struct Op {
    /// The 10.9 fixed-point phase counter (19 bits).
    pub phase: u32,
    /// The envelope's attenuation, 0-127 (0.375 dB a step).
    pub eg: u8,
    pub state: EgState,
    pub key: bool,
    /// The last two outputs (a modulator's feedback), +-2047.
    out: [i32; 2],
}

#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub struct Channel {
    /// The 9-bit F-number.
    pub fnum: u16,
    pub block: u8,
    pub key: bool,
    pub sus: bool,
    /// The instrument (0 = the user patch) and volume (3 dB steps), register 30h-38h.
    pub inst: u8,
    pub vol: u8,
    /// The modulator's output the carrier hears (the previous sample's: the two run a step
    /// apart, andete 2015-12-03).
    mod_out: i32,
}

/// One operator's settings, decoded from a patch's eight bytes.
#[derive(Clone, Copy, Debug)]
struct Params {
    am: bool,
    vib: bool,
    /// EG-TYP: 1 sustained, 0 percussive.
    sustained: bool,
    ksr: bool,
    mul: u8,
    ksl: u8,
    /// The modulator's total level (0.75 dB steps).
    tl: u8,
    /// The half-sine waveform.
    half: bool,
    fb: u8,
    ar: u8,
    dr: u8,
    sl: u8,
    rr: u8,
}

impl Params {
    fn modulator(p: &[u8; 8]) -> Self {
        Params {
            am: p[0] & 0x80 != 0,
            vib: p[0] & 0x40 != 0,
            sustained: p[0] & 0x20 != 0,
            ksr: p[0] & 0x10 != 0,
            mul: p[0] & 0x0F,
            ksl: p[2] >> 6,
            tl: p[2] & 0x3F,
            half: p[3] & 0x08 != 0,
            fb: p[3] & 0x07,
            ar: p[4] >> 4,
            dr: p[4] & 0x0F,
            sl: p[6] >> 4,
            rr: p[6] & 0x0F,
        }
    }

    fn carrier(p: &[u8; 8]) -> Self {
        Params {
            am: p[1] & 0x80 != 0,
            vib: p[1] & 0x40 != 0,
            sustained: p[1] & 0x20 != 0,
            ksr: p[1] & 0x10 != 0,
            mul: p[1] & 0x0F,
            ksl: p[3] >> 6,
            tl: 0,
            half: p[3] & 0x10 != 0,
            fb: 0,
            ar: p[5] >> 4,
            dr: p[5] & 0x0F,
            sl: p[7] >> 4,
            rr: p[7] & 0x0F,
        }
    }
}

/// The chip.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub struct Opll {
    /// The register the last address write selected.
    pub addr: u8,
    /// The user patch, registers 00h-07h.
    pub user: [u8; 8],
    /// Register 0Eh: rhythm mode (bit 5) and the BD SD TOM TC HH keys (bits 4-0).
    pub rhythm: u8,
    pub test: u8,
    pub ch: [Channel; 9],
    /// Operators, two per channel: 2n the modulator, 2n + 1 the carrier.
    pub op: [Op; 18],
    /// The global counter: envelope timing, AM and vibrato.
    counter: u32,
    /// The rhythm voices' noise.
    noise: u32,
    /// Master clocks toward the next sample.
    sub: u32,
    /// The last sample: melody plus doubled rhythm, carrier units (+-255 a voice).
    pub level: i32,
}

impl Default for Opll {
    fn default() -> Self {
        Opll::new()
    }
}

impl Opll {
    /// The chip after IC: every register 0.
    pub fn new() -> Self {
        Opll {
            addr: 0,
            user: [0; 8],
            rhythm: 0,
            test: 0,
            ch: [Channel::default(); 9],
            op: [Op { eg: EG_MAX, ..Op::default() }; 18],
            counter: 0,
            noise: 1,
            sub: 0,
            level: 0,
        }
    }

    /// Port F0h: the register address.
    pub fn write_addr(&mut self, v: u8) {
        self.addr = v;
    }

    /// Port F1h: data for the addressed register.
    pub fn write_data(&mut self, v: u8) {
        self.write_reg(self.addr, v);
    }

    /// Writes a register. 19h-1Fh, 29h-2Fh and 39h-3Fh alias the channel registers nine
    /// below (andete 2015-12-16).
    pub fn write_reg(&mut self, r: u8, v: u8) {
        match r {
            0x00..=0x07 => self.user[r as usize] = v,
            0x0E => {
                self.rhythm = v & 0x3F;
                self.update_keys();
            }
            0x0F => self.test = v,
            0x10..=0x1F => {
                let c = &mut self.ch[(r - 0x10) as usize % 9];
                c.fnum = c.fnum & 0x100 | v as u16;
            }
            0x20..=0x2F => {
                let c = &mut self.ch[(r - 0x20) as usize % 9];
                c.fnum = c.fnum & 0xFF | ((v & 1) as u16) << 8;
                c.block = (v >> 1) & 7;
                c.key = v & 0x10 != 0;
                c.sus = v & 0x20 != 0;
                self.update_keys();
            }
            0x30..=0x3F => {
                let c = &mut self.ch[(r - 0x30) as usize % 9];
                c.inst = v >> 4;
                c.vol = v & 0x0F;
            }
            _ => {}
        }
    }

    fn rhythm_mode(&self) -> bool {
        self.rhythm & 0x20 != 0
    }

    /// Recomputes each operator's key from the channel keys and, in rhythm mode, 0Eh's bits;
    /// a key-on edge starts the damp phase.
    fn update_keys(&mut self) {
        for i in 0..18 {
            let mut key = self.ch[i / 2].key;
            if self.rhythm_mode() {
                // BD: slots 13 and 16; HH 14, SD 17, TOM 15, TC 18 (Yamaha's Table III-9)
                key |= match i {
                    12 | 13 => self.rhythm & 0x10 != 0,
                    14 => self.rhythm & 0x01 != 0,
                    15 => self.rhythm & 0x08 != 0,
                    16 => self.rhythm & 0x04 != 0,
                    17 => self.rhythm & 0x02 != 0,
                    _ => false,
                };
            }
            let op = &mut self.op[i];
            if key && !op.key {
                op.state = EgState::Damp;
            }
            op.key = key;
        }
    }

    /// The patch a channel plays.
    fn patch(&self, c: usize) -> [u8; 8] {
        match self.ch[c].inst {
            0 => self.user,
            n => PATCHES[n as usize],
        }
    }

    /// Advances the chip by `clocks` master clocks, a sample each 72.
    #[inline]
    pub fn run(&mut self, clocks: u32) {
        self.sub += clocks;
        while self.sub >= CLOCKS_PER_SAMPLE {
            self.sub -= CLOCKS_PER_SAMPLE;
            self.level = self.sample();
        }
    }

    /// One sample of every channel.
    pub fn sample(&mut self) -> i32 {
        self.counter = self.counter.wrapping_add(1);
        // the noise: a 23-bit maximal LFSR (taps 23, 18), a step a sample (Cherry's design)
        let fb = (self.noise >> 22 ^ self.noise >> 17) & 1;
        self.noise = (self.noise << 1 | fb) & 0x7F_FFFF;
        let am = self.am_level();
        let rhythm = self.rhythm_mode();
        let mut melody = 0;
        let melodic = if rhythm { 6 } else { 9 };
        for c in 0..melodic {
            let p = self.patch(c);
            melody += self.fm_pair(c, &Params::modulator(&p), &Params::carrier(&p), am);
        }
        if !rhythm {
            return melody;
        }
        // bass drum: an FM pair on channel 7, volume from 36h's low nibble
        let bd = PATCHES[16];
        let mut drums = self.fm_pair(6, &Params::modulator(&bd), &Params::carrier(&bd), am);
        // the other four are single operators on channels 8 and 9, each heard (they all release
        // on key-off), volumes from 37h and 38h: HH and TOM the high nibbles, SD and TC the low
        let (hh_sd, tom_tc) = (PATCHES[17], PATCHES[18]);
        let (hh, sd) = (Params::modulator(&hh_sd), Params::carrier(&hh_sd));
        let (tom, tc) = (Params::modulator(&tom_tc), Params::carrier(&tom_tc));
        let (c7, c8) = (self.ch[7], self.ch[8]);
        for (i, p, c) in [(14, &hh, &c7), (15, &sd, &c7), (16, &tom, &c8), (17, &tc, &c8)] {
            self.envelope(i, p, c, true);
            self.advance(i, p, c);
        }
        // the voices' phases: high hat and top cymbal ring-modulate the two operators' squares
        // (channel 8's high hat, channel 9's top cymbal; Yamaha: "a white noise generator with
        // several frequencies", 3:1 apart), the snare drum is its own tone with noise flipping
        // its sign, the tom a plain tone (Cherry's design)
        let n = self.noise & 1;
        let m = (self.op[14].phase >> 18 ^ self.op[17].phase >> 18) & 1;
        let square = |high: u32| if high != 0 { 0x100 } else { 0x300 };
        let voices = [
            (14, &hh, c7.inst, square(m ^ n)),
            (15, &sd, c7.vol, (self.op[15].phase >> 9) ^ n << 9),
            (16, &tom, c8.inst, self.op[16].phase >> 9),
            (17, &tc, c8.vol, square(m)),
        ];
        for (i, p, v, idx) in voices {
            let att = self.attenuation(i, p, &self.ch[i / 2], v as u32 * 8, am);
            drums += op_out(idx, att, p.half) >> 4;
        }
        melody + 2 * drums
    }

    /// One channel's modulator and carrier; the carrier's output (+-255).
    fn fm_pair(&mut self, c: usize, m: &Params, k: &Params, am: u32) -> i32 {
        let ch = self.ch[c];
        let (mi, ki) = (2 * c, 2 * c + 1);
        self.envelope(mi, m, &ch, false);
        self.envelope(ki, k, &ch, true);
        self.advance(mi, m, &ch);
        self.advance(ki, k, &ch);
        // the modulator, with feedback from its last two outputs (Yamaha's Table III-6: FB 1-7
        // is pi/16 .. 4pi)
        let mo = self.op[mi];
        let fb = if m.fb > 0 { (mo.out[0] + mo.out[1]) >> (8 - m.fb) } else { 0 };
        let idx = (mo.phase >> 9).wrapping_add(fb as u32);
        let att = self.attenuation(mi, m, &ch, m.tl as u32 * 2, am);
        let out = op_out(idx, att, m.half) >> 1;
        self.op[mi].out = [out, mo.out[0]];
        // the carrier, phase-modulated by the modulator's previous output (+-2047 moves the
        // phase +-4 periods: 8 pi)
        let idx = (self.op[ki].phase >> 9).wrapping_add((2 * ch.mod_out) as u32);
        let att = self.attenuation(ki, k, &ch, ch.vol as u32 * 8, am);
        let car = op_out(idx, att, k.half) >> 4;
        self.ch[c].mod_out = out;
        car
    }

    /// An operator's attenuation in envelope steps: envelope, level (TL or volume), key scale
    /// level and AM, at most 127.
    fn attenuation(&self, i: usize, p: &Params, ch: &Channel, level: u32, am: u32) -> u32 {
        let ksl = KSL[ch.block as usize][(ch.fnum >> 5) as usize] as u32;
        // KSL bits D7 D6: 00 none, 10 1.5 dB/oct, 01 3 dB/oct, 11 6 dB/oct (Table III-4)
        let ksl = match p.ksl {
            0 => 0,
            1 => ksl,
            2 => ksl / 2,
            _ => ksl * 2,
        };
        let am = if p.am { am } else { 0 };
        (self.op[i].eg as u32 + level + ksl + am).min(EG_MAX as u32)
    }

    /// Advances an operator's phase: step = (((2 fnum + vibrato) MUL2) << block) >> 2 (andete
    /// 2015-03-16: ((fnum MUL2) << block) >> 1 without vibrato).
    fn advance(&mut self, i: usize, p: &Params, ch: &Channel) {
        let pm = if p.vib { self.vibrato(ch.fnum) } else { 0 };
        let f = (2 * ch.fnum as i32 + pm) as u32;
        let step = ((f * ML2[p.mul as usize]) << ch.block) >> 2;
        let op = &mut self.op[i];
        op.phase = op.phase.wrapping_add(step) & 0x7_FFFF;
    }

    /// Vibrato: the F-number's top 3 bits f give 0, f/2, f, f/2, 0, -f/2, -f, -f/2, a step each
    /// 1024 samples (6.07 Hz; andete 2015-12-01 measured the row 0 +3 +7 +3 0 -3 -7 -3), added to
    /// twice the F-number: about 14 cents.
    fn vibrato(&self, fnum: u16) -> i32 {
        let f = (fnum >> 6) as i32;
        match (self.counter >> 10) & 7 {
            0 | 4 => 0,
            1 | 3 => f >> 1,
            2 => f,
            5 | 7 => -(f >> 1),
            _ => -f,
        }
    }

    /// AM: a triangle of 0-13 envelope steps (4.875 dB), a step each 64 samples over a
    /// 210-step cycle: 0 for 15 steps, 1-12 for 8 each way, 13 for 3 (3.7 Hz; andete 2015-11-28).
    fn am_level(&self) -> u32 {
        let i = (self.counter >> 6) % 210;
        // on a 0-26 scale: 0 (7), 1-25 up (4 each), 26 (3), 25-1 down (4 each); halved
        let v = match i {
            0..=6 => 0,
            7..=106 => 1 + (i - 7) / 4,
            107..=109 => 26,
            _ => 25 - (i - 110) / 4,
        };
        v >> 1
    }

    /// The effective rate: 4 R + Rks, at most 63; R = 0 stays 0 (Table III-2).
    fn rate(r: u8, p: &Params, ch: &Channel) -> u8 {
        if r == 0 {
            return 0;
        }
        let rks = if p.ksr { ch.block << 1 | (ch.fnum >> 8) as u8 } else { ch.block >> 1 };
        (4 * r + rks).min(63)
    }

    /// The envelope steps this sample at an effective rate.
    fn steps(&self, rate: u8) -> u8 {
        let c = self.counter;
        match rate {
            0..=3 => 0,
            60.. => 2,
            56..=59 => 1 + EXTRA[(rate & 3) as usize][(c & 7) as usize],
            52..=55 => STEPS[(rate & 3) as usize][(c & 7) as usize],
            _ => {
                let shift = 13 - rate / 4;
                if c & ((1 << shift) - 1) == 0 { STEPS[(rate & 3) as usize][((c >> shift) & 7) as usize] } else { 0 }
            }
        }
    }

    /// Steps an operator's envelope. `carrier`: key-off releases it (a modulator keeps going).
    fn envelope(&mut self, i: usize, p: &Params, ch: &Channel, carrier: bool) {
        let mut op = self.op[i];
        if carrier && !op.key {
            op.state = EgState::Release;
        }
        let decay = |eg: u8, n: u8| eg.saturating_add(n).min(EG_MAX);
        match op.state {
            EgState::Release => {
                // SUS on: RR 5; else a sustained tone's RR, a percussive tone's 7 (RR')
                let r = if ch.sus {
                    5
                } else if p.sustained {
                    p.rr
                } else {
                    7
                };
                op.eg = decay(op.eg, self.steps(Self::rate(r, p, ch)));
            }
            EgState::Damp => {
                op.eg = decay(op.eg, self.steps(Self::rate(DAMP_RATE, p, ch)));
                if op.eg >= DAMP_END {
                    op.state = EgState::Attack;
                    op.phase = 0;
                }
            }
            EgState::Attack => {
                let r = Self::rate(p.ar, p, ch);
                if r >= 60 {
                    op.eg = 0;
                } else {
                    for _ in 0..self.steps(r) {
                        op.eg = ATTACK_NEXT[op.eg as usize];
                    }
                }
                if op.eg == 0 {
                    op.state = EgState::Decay;
                }
            }
            EgState::Decay => {
                // the sustain level ends the decay on equality of the top 4 bits (andete
                // 2015-12-31: a level skipped past is never caught)
                if op.eg >> 3 == p.sl {
                    op.state = EgState::Sustain;
                } else {
                    op.eg = decay(op.eg, self.steps(Self::rate(p.dr, p, ch)));
                }
            }
            EgState::Sustain => {
                // a percussive tone keeps falling at RR (the first release)
                if !p.sustained {
                    op.eg = decay(op.eg, self.steps(Self::rate(p.rr, p, ch)));
                }
            }
        }
        self.op[i] = op;
    }
}

/// An operator's output for a 10-bit phase index and an attenuation in envelope steps, on a
/// +-4094 scale (a carrier is heard at >> 4: +-255, a modulator modulates at >> 1: +-2047).
/// The half-sine waveform silences the negative half.
#[inline]
pub fn op_out(idx: u32, att: u32, half: bool) -> i32 {
    let q = idx & 0x3FF;
    let neg = q & 0x200 != 0;
    if neg && half {
        return 0;
    }
    let i = if q & 0x100 != 0 { !q & 0xFF } else { q & 0xFF };
    let total = LOGSIN[i as usize] as u32 + att * 16;
    let shift = total >> 8;
    if shift >= 12 {
        return 0;
    }
    let v = (((EXP[(255 - (total & 0xFF)) as usize] as u32 + 1024) << 1) >> shift) as i32;
    if neg { -v } else { v }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A carrier's peak at an attenuation (a whole sine period).
    fn peak(att: u32) -> i32 {
        (0..1024).map(|i| op_out(i, att, false) >> 4).max().unwrap()
    }

    #[test]
    fn volume_steps_match_the_measured_amplitudes() {
        // andete 2015-03-11 / 2015-04-09: the peak for each volume 0-15
        let want = [255, 180, 127, 90, 63, 45, 31, 22, 15, 11, 7, 5, 3, 2, 1, 1];
        for (v, w) in want.iter().enumerate() {
            assert_eq!(peak(v as u32 * 8), *w, "volume {v}");
        }
    }

    #[test]
    fn envelope_levels_match_the_measured_amplitudes() {
        // andete 2015-03-27: the peak at envelope levels 0-127 (a sample of the table)
        for (eg, w) in
            [(0, 255), (1, 244), (5, 205), (13, 145), (16, 127), (28, 75), (39, 47), (53, 25), (71, 11), (95, 4), (112, 1), (127, 1)]
        {
            assert_eq!(peak(eg), w, "level {eg}");
        }
    }

    #[test]
    fn half_sine_silences_the_second_half() {
        assert!((0..512).any(|i| op_out(i, 0, true) > 0));
        assert!((512..1024).all(|i| op_out(i, 0, true) == 0));
    }

    /// A pure sine on channel 0: the user patch with the modulator at TL 63 (andete's setup).
    fn sine(o: &mut Opll, car_mul: u8, fnum: u16, block: u8) {
        for (r, v) in [(0, 0x20), (1, 0x20 | car_mul), (2, 0x3F), (3, 0), (4, 0xFF), (5, 0xFF), (6, 0x0F), (7, 0x0F)] {
            o.write_reg(r, v);
        }
        o.write_reg(0x10, fnum as u8);
        o.write_reg(0x30, 0x00);
        o.write_reg(0x20, 0x10 | block << 1 | (fnum >> 8) as u8);
    }

    #[test]
    fn a_440_plays_at_the_manuals_pitch() {
        // Table III-8: A = 288 at block 4 (440 Hz at MUL 1; 437 Hz from 3.579545 MHz / 72)
        let mut o = Opll::new();
        sine(&mut o, 1, 288, 4);
        let s: Vec<i32> = (0..49_716).map(|_| o.sample()).collect();
        let tail = &s[4_000..];
        let rises = tail.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count() as f64;
        let hz = rises * 49_716.0 / tail.len() as f64;
        assert!((hz - 437.0).abs() < 2.0, "{hz:.1} Hz");
        let top = *tail.iter().max().unwrap();
        assert!((250..=255).contains(&top), "peak {top}");
    }

    #[test]
    fn decay_takes_the_manuals_time() {
        // rate 32 (DR 8, block 0, KSR 0): 0 to 48 dB in 163.49 ms = 8128 samples (Table III-7)
        let mut o = Opll::new();
        sine(&mut o, 1, 288, 0);
        o.write_reg(5, 0xF8); // carrier AR 15, DR 8
        o.write_reg(7, 0xFF); // SL 15: stop at 45 dB
        let mut n = 0;
        while o.op[1].state != EgState::Decay {
            o.sample();
            n += 1;
            assert!(n < 10_000);
        }
        let start = n;
        while o.op[1].state == EgState::Decay {
            o.sample();
            n += 1;
        }
        // 120 of the 127 steps (SL 15): 120 x 64 samples
        let took = n - start;
        assert!((120 * 64 - 64..=120 * 64 + 64).contains(&took), "{took} samples");
    }

    #[test]
    fn key_on_damps_then_attacks() {
        let mut o = Opll::new();
        sine(&mut o, 1, 288, 4);
        for _ in 0..2000 {
            o.sample();
        }
        assert_eq!((o.op[1].state, o.op[1].eg), (EgState::Sustain, 0), "SL 0: held at full level");
        // key off and on: the envelope falls to near silence first
        o.write_reg(0x20, 0x08);
        o.write_reg(0x20, 0x18);
        assert_eq!(o.op[1].state, EgState::Damp);
        let mut n = 0;
        while o.op[1].state == EgState::Damp {
            o.sample();
            n += 1;
        }
        // rate 12 x 4 + 1 (block 4): about 10 ms for 0-48 dB, so about 400 samples to 45 dB
        assert!((200..=800).contains(&n), "{n} samples of damp");
        assert!(o.op[1].eg >= DAMP_END);
    }

    #[test]
    fn registers_alias_nine_below() {
        let mut o = Opll::new();
        o.write_reg(0x19, 0xAB);
        assert_eq!(o.ch[0].fnum, 0xAB);
        o.write_reg(0x3F, 0x5C);
        assert_eq!((o.ch[6].inst, o.ch[6].vol), (5, 0xC));
    }

    #[test]
    fn rhythm_keys_and_the_drums_sound() {
        let mut o = Opll::new();
        // Yamaha's rhythm F-numbers (III-1-7), volumes at full, then every drum keyed
        for (r, v) in
            [(0x16, 0x20), (0x17, 0x50), (0x18, 0xC0), (0x26, 0x05), (0x27, 0x05), (0x28, 0x01), (0x36, 0x00), (0x37, 0x00), (0x38, 0x00)]
        {
            o.write_reg(r, v);
        }
        o.write_reg(0x0E, 0x3F);
        assert!(o.op[12..].iter().all(|op| op.key));
        let s: Vec<i32> = (0..4000).map(|_| o.sample()).collect();
        assert!(s.iter().any(|&x| x.abs() > 100), "the drums are heard");
        o.write_reg(0x0E, 0x20);
        assert!(o.op[12..].iter().all(|op| !op.key));
    }
}
