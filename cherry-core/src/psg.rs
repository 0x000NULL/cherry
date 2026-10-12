//! The SN76489 PSG (Sega's integrated version) and the Game Gear's stereo port.
//!
//! Source: SMS Power! "SN76489" (the development page's text). The chip runs at the CPU clock
//! over 16. Three tone channels count a 10-bit register down and toggle their output each time
//! the counter reaches zero (tone values 0 and 1 hold the output high: the games' sample
//! playback). The noise channel reloads from 10h, 20h, 40h or tone 2's register and shifts a
//! 16-bit LFSR on each rising edge of its own output: white noise feeds back bits 0 and 3
//! (Sega's taps), periodic noise bit 0; writing the noise register resets the LFSR to 8000h.
//! Volumes are 2 dB steps, 15 silent. A data byte after a volume or noise latch updates that
//! register (Alex Kidd and Micro Machines rely on it); a tone latch updates the low 4 bits at
//! once.
//!
//! Output: [`Psg::run`] advances the chip with the CPU and box-filters it down to the host's
//! sample rate (each output sample is the mean of the PSG ticks it covers), mixed to stereo
//! through port 06h (the Game Gear's; FFh, both sides, on the Master System) and passed through
//! a DC blocker (the outputs swing 0..+1; the console's coupling capacitors centre them).
//! Samples are kept until [`Psg::drain`] takes them. The YM2413's output joins the mix through
//! [`Psg::ext`] (the bus sets it as the FM chip runs), so both share one resampler; [`Psg::mute`]
//! is the Japanese Master System's PSG off bit (port F2h).

/// The output level of each volume step (2 dB apart; 15 is silence), full scale 32767.
pub const VOLUME: [i32; 16] = [32767, 26028, 20675, 16422, 13045, 10362, 8231, 6568, 5193, 4125, 3277, 2603, 2067, 1642, 1304, 0];

/// CPU cycles per PSG tick.
pub const DIVIDER: u32 = 16;

/// The LFSR's state after a write to the noise register.
const LFSR_RESET: u16 = 0x8000;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub struct Psg {
    /// Tone periods (10-bit) for channels 0-2.
    pub tone: [u16; 3],
    /// The noise control: bit 2 white (1) / periodic (0), bits 0-1 the shift rate.
    pub noise: u8,
    /// Attenuation per channel (4-bit, 15 = off).
    pub vol: [u8; 4],
    /// The register the last latch byte selected: channel in bits 0-1, bit 4 set for its volume.
    latch: u8,
    /// The GG's port 06: bits 0-3 channels 0-3 on the right, bits 4-7 on the left.
    pub stereo: u8,
    counter: [u16; 4],
    /// Each channel's output bit (for noise: the counter's toggle; the LFSR's bit 0 is heard).
    flip: [bool; 4],
    lfsr: u16,
    /// CPU cycles toward the next PSG tick.
    sub: u32,
    /// The host's sample rate and the CPU clock, for the resampler.
    rate: u32,
    cpu_hz: u32,
    /// Resampler: `rate * DIVIDER` per PSG tick, a sample each `cpu_hz`.
    phase: u64,
    acc: [i64; 2],
    acc_n: u32,
    /// DC blocker state per side: the last input and output.
    dc: [(f32, f32); 2],
    /// Another source's level, added to both sides each tick (the FM chip; same scale as a
    /// channel's [`VOLUME`]).
    pub ext: i32,
    /// The PSG's own channels are not heard.
    pub mute: bool,
    /// Samples made since the last drain.
    #[cfg_attr(feature = "savestate", serde(skip))]
    out: Vec<[i16; 2]>,
}

impl Default for Psg {
    fn default() -> Self {
        Psg::new(crate::CPU_HZ, 44_100)
    }
}

impl Psg {
    /// A silent chip (Sega's power-up state: tones and noise 0, volumes 15) clocked from
    /// `cpu_hz`, making `rate` samples a second.
    pub fn new(cpu_hz: u32, rate: u32) -> Self {
        Psg {
            tone: [0; 3],
            noise: 0,
            vol: [0x0F; 4],
            latch: 0,
            stereo: 0xFF,
            counter: [0; 4],
            flip: [false; 4],
            lfsr: LFSR_RESET,
            sub: 0,
            rate,
            cpu_hz,
            phase: 0,
            acc: [0; 2],
            acc_n: 0,
            dc: [(0.0, 0.0); 2],
            ext: 0,
            mute: false,
            out: Vec::with_capacity(rate as usize / 10),
        }
    }

    /// The host's sample rate.
    pub fn set_rate(&mut self, rate: u32) {
        self.rate = rate;
    }

    /// A byte written to the PSG port: a latch/data byte (bit 7 set) or a data byte.
    pub fn write(&mut self, v: u8) {
        if v & 0x80 != 0 {
            self.latch = (v >> 5) & 3 | v & 0x10;
            self.set(v & 0x0F, true);
        } else {
            self.set(v & 0x3F, false);
        }
    }

    /// Writes `d` to the latched register: the low 4 bits (`low`, from a latch byte) or the
    /// high 6 bits of a tone, the whole of a volume or the noise control.
    fn set(&mut self, d: u8, low: bool) {
        let ch = (self.latch & 3) as usize;
        if self.latch & 0x10 != 0 {
            self.vol[ch] = d & 0x0F;
        } else if ch == 3 {
            self.noise = d & 0x07;
            self.lfsr = LFSR_RESET;
        } else if low {
            self.tone[ch] = (self.tone[ch] & 0x3F0) | (d & 0x0F) as u16;
        } else {
            self.tone[ch] = (self.tone[ch] & 0x00F) | ((d & 0x3F) as u16) << 4;
        }
    }

    /// Advances the chip by `cycles` CPU cycles, making samples as their time comes.
    #[inline]
    pub fn run(&mut self, cycles: u32) {
        self.sub += cycles;
        while self.sub >= DIVIDER {
            self.sub -= DIVIDER;
            self.tick();
        }
    }

    /// One PSG tick (CPU clock / 16), and its contribution to the current sample.
    fn tick(&mut self) {
        for ch in 0..3 {
            let c = &mut self.counter[ch];
            *c = c.saturating_sub(1);
            if *c == 0 {
                *c = self.tone[ch];
                self.flip[ch] = !self.flip[ch];
            }
        }
        let c = &mut self.counter[3];
        *c = c.saturating_sub(1);
        if *c == 0 {
            *c = match self.noise & 3 {
                0 => 0x10,
                1 => 0x20,
                2 => 0x40,
                _ => self.tone[2],
            };
            self.flip[3] = !self.flip[3];
            if self.flip[3] {
                let fb = if self.noise & 4 != 0 { (self.lfsr ^ self.lfsr >> 3) & 1 } else { self.lfsr & 1 };
                self.lfsr = self.lfsr >> 1 | fb << 15;
            }
        }
        // the mix: each channel's level while its output is high, to the sides port 06h names
        let mut side = [self.ext as i64; 2];
        for ch in 0..if self.mute { 0 } else { 4 } {
            let high = match ch {
                3 => self.lfsr & 1 != 0,
                _ => self.flip[ch] || self.tone[ch] <= 1,
            };
            if high {
                let level = VOLUME[self.vol[ch] as usize] as i64;
                if self.stereo & (0x10 << ch) != 0 {
                    side[0] += level;
                }
                if self.stereo & (1 << ch) != 0 {
                    side[1] += level;
                }
            }
        }
        self.acc[0] += side[0];
        self.acc[1] += side[1];
        self.acc_n += 1;
        self.phase += self.rate as u64 * DIVIDER as u64;
        if self.phase >= self.cpu_hz as u64 {
            self.phase -= self.cpu_hz as u64;
            self.emit();
        }
    }

    /// One output sample: the mean of the ticks since the last, DC-blocked, a quarter of the
    /// four channels' full scale.
    fn emit(&mut self) {
        let n = self.acc_n.max(1) as f32;
        let mut s = [0i16; 2];
        for (i, v) in s.iter_mut().enumerate() {
            let x = self.acc[i] as f32 / n / 4.0;
            let (x1, y1) = self.dc[i];
            let y = x - x1 + 0.9995 * y1;
            self.dc[i] = (x, y);
            *v = y.clamp(-32768.0, 32767.0) as i16;
        }
        self.acc = [0; 2];
        self.acc_n = 0;
        self.out.push(s);
    }

    /// Moves the samples made so far to the end of `out`.
    pub fn drain(&mut self, out: &mut Vec<[i16; 2]>) {
        out.append(&mut self.out);
    }

    /// Samples waiting to be drained.
    pub fn pending(&self) -> usize {
        self.out.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chip making one sample per PSG tick (the rate the clock gives), so tests see ticks.
    fn chip() -> Psg {
        Psg::new(DIVIDER * 1000, 1000)
    }

    fn ticks(p: &mut Psg, n: u32) -> Vec<[i16; 2]> {
        p.run(n * DIVIDER);
        let mut v = Vec::new();
        p.drain(&mut v);
        v
    }

    #[test]
    fn latch_and_data_bytes() {
        let mut p = chip();
        // SMS Power!'s example: tone 0 = 0FEh
        p.write(0b1000_1110);
        p.write(0b0000_1111);
        assert_eq!(p.tone[0], 0x0FE);
        // a data byte after a volume latch sets the volume (Alex Kidd relies on it)
        p.write(0b1011_0011);
        p.write(0b0000_0101);
        assert_eq!(p.vol[1], 5);
        // the noise register: 3 bits, by latch or data byte; either resets the LFSR
        p.write(0b1110_0101);
        assert_eq!(p.noise, 5);
        p.write(0b0000_0010);
        assert_eq!((p.noise, p.lfsr), (2, LFSR_RESET));
        // a tone latch changes the low 4 bits at once
        p.write(0b1100_0001);
        assert_eq!(p.tone[2] & 0x0F, 1);
    }

    #[test]
    fn a_tone_toggles_every_period() {
        let mut p = chip();
        p.write(0x80 | 0x05); // tone 0 = 5
        p.write(0x00);
        p.write(0x90); // volume 0 full
        let s = ticks(&mut p, 40);
        // high for 5 ticks, low for 5 (the DC blocker barely moves in 40 samples)
        let high: Vec<bool> = s.iter().map(|x| x[0] > 2000).collect();
        let edges = high.windows(2).filter(|w| w[0] != w[1]).count();
        assert!((7..=8).contains(&edges), "{edges} edges in 40 ticks: {high:?}");
    }

    #[test]
    fn tone_values_0_and_1_hold_the_output_high() {
        for t in [0u8, 1] {
            let mut p = chip();
            p.write(0x80 | t);
            p.write(0x00);
            p.write(0x90);
            let s = ticks(&mut p, 20);
            assert!(s[1..].windows(2).all(|w| w[1][0] <= w[0][0]), "a held level only decays through the DC blocker");
            assert!(s[1][0] > 7000, "{:?}", &s[..3]);
        }
    }

    #[test]
    fn white_noise_taps_bits_0_and_3() {
        let mut p = chip();
        p.write(0xE4); // white, rate 10h
        let start = p.lfsr;
        // the LFSR shifts once per 2 x 10h ticks
        p.run(0x20 * DIVIDER);
        let fb = (start ^ start >> 3) & 1;
        assert_eq!(p.lfsr, start >> 1 | fb << 15);
        // periodic noise: bit 0 alone, a 16-step loop from 8000h
        let mut q = chip();
        q.write(0xE0);
        q.run(16 * 0x20 * DIVIDER);
        assert_eq!(q.lfsr, LFSR_RESET);
    }

    #[test]
    fn port_06_routes_channels_to_the_sides() {
        let mut p = chip();
        p.write(0x80); // tone 0 = 0: held high
        p.write(0x00);
        p.write(0x90);
        p.stereo = 0x01; // channel 0 right only
        let s = ticks(&mut p, 4);
        assert_eq!(s[1][0], 0, "left is silent");
        assert!(s[1][1] > 7000);
    }

    #[test]
    fn samples_have_the_emulated_length() {
        let mut p = Psg::new(crate::CPU_HZ, 44_100);
        p.run(crate::CPU_HZ);
        assert!((44_099..=44_100).contains(&p.pending()), "{}", p.pending());
    }
}
