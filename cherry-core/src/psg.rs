//! The SN76489 PSG. M0 keeps its registers; the tone, noise and mixing arrive in M4.

#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub struct Psg {
    /// Tone periods (10-bit) for channels 0-2 and the noise control in [3].
    pub tone: [u16; 4],
    /// Attenuation per channel (4-bit, 15 = off).
    pub vol: [u8; 4],
    /// The channel the last latch byte selected (bits 0-1), bit 7 set when it chose the volume.
    latch: u8,
    /// The GG's port 06: per-channel left/right enables.
    pub stereo: u8,
}

impl Psg {
    pub fn new() -> Self {
        Psg { tone: [0; 4], vol: [0x0F; 4], latch: 0, stereo: 0xFF }
    }

    /// A byte written to the PSG port: a latch/data byte (bit 7 set) or a data byte.
    pub fn write(&mut self, v: u8) {
        if v & 0x80 != 0 {
            self.latch = (v >> 5) & 3;
            let reg = self.latch;
            if v & 0x10 != 0 {
                self.vol[reg as usize] = v & 0x0F;
                self.latch |= 0x80;
            } else {
                let t = &mut self.tone[reg as usize];
                *t = (*t & 0x3F0) | (v & 0x0F) as u16;
            }
        } else {
            let ch = (self.latch & 3) as usize;
            if self.latch & 0x80 != 0 {
                self.vol[ch] = v & 0x0F;
            } else if ch == 3 {
                self.tone[3] = (v & 0x07) as u16;
            } else {
                self.tone[ch] = (self.tone[ch] & 0x00F) | ((v & 0x3F) as u16) << 4;
            }
        }
    }
}
