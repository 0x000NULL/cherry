//! Cherry: a Sega Master System / Mark III / Game Gear emulator core.
//!
//! [`Sms`] is the machine: the Z80 ([`cpu::z80`], self-contained) and the [`bus::Bus`] around it
//! (mapper, RAM, I/O, [`vdp`], [`psg`]). Carts boot straight in with the state the BIOS leaves
//! (no BIOS, ever): see [`Sms::new`].

pub mod bus;
pub mod cart;
pub mod cpu;
pub mod opll;
pub mod psg;
pub mod vdp;

use bus::Bus;
use cart::{Cart, System};
use cpu::z80::Z80;

/// The Z80's clock: the master crystal (53.6931 MHz NTSC, 53.2034 MHz PAL) over 15 (SMS Power!
/// "Clock Rate").
pub const CPU_HZ: u32 = 3_579_545;
pub const CPU_HZ_PAL: u32 = 3_546_893;

/// CPU cycles per frame: 262 or 313 lines of 228.
pub const CYCLES_PER_FRAME: u32 = 262 * vdp::CYCLES_PER_LINE;
pub const CYCLES_PER_FRAME_PAL: u32 = 313 * vdp::CYCLES_PER_LINE;

/// The height of a Master System's TV picture ([`Sms::screen_size`]).
pub const SCREEN_H: usize = 224;

/// The layout of [`Sms::save_state`]'s bytes, which carry no version of their own: the frontend's
/// slot header and cherry-ffi's state header record this number. Raise it whenever the machine's
/// serialized structures change, so older states are refused, not misread.
pub const STATE_VERSION: u32 = 6;

#[derive(Clone)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub struct Sms {
    pub cpu: Z80,
    pub bus: Bus,
    /// The Pause button (SMS): pressing it raises an NMI.
    pause: bool,
    /// Frames run since power-on.
    pub frame: u64,
}

impl Sms {
    /// Powers on with `cart` inserted, as the BIOS would leave the machine on handing over
    /// (Cherry's choices where nothing documents it are listed in COMPAT "Boot state"):
    /// - port 3E = ABh on SMS (the snail-maze BIOS and an SMS 2 with Alex Kidd), A8h on GG (a
    ///   Majesco GG), and the same value at C000h (the BIOS keeps it there);
    /// - mapper FFFC-FFFF = 00, 00, 01, 02 (the 315-5235's power-up state);
    /// - the Z80: PC 0, SP DFF0h, IM 1, interrupts off, the other registers 0;
    /// - VDP: Mode 4, display off, the usual table addresses.
    pub fn new(cart: &Cart, pal: bool) -> Self {
        let mut bus = Bus::new(cart, pal);
        let mem_ctrl = if cart.system == System::Gg { 0xA8 } else { 0xAB };
        bus.mem_ctrl = mem_ctrl;
        bus.ram[0] = mem_ctrl;
        bus.vdp.regs[..11].copy_from_slice(&[0x36, 0x80, 0xFF, 0xFF, 0xFF, 0xFF, 0xFB, 0x00, 0x00, 0x00, 0xFF]);
        let mut cpu = Z80::new();
        cpu.set_af(0);
        cpu.set_bc(0);
        cpu.set_de(0);
        cpu.set_hl(0);
        cpu.ix = 0;
        cpu.iy = 0;
        cpu.af_ = 0;
        cpu.bc_ = 0;
        cpu.de_ = 0;
        cpu.hl_ = 0;
        cpu.sp = 0xDFF0;
        cpu.im = 1;
        Sms { cpu, bus, pause: false, frame: 0 }
    }

    /// Runs to the end of the next frame (the VDP's last line). Bounded by two frames of cycles
    /// in case the VDP's frame never ends (it always does).
    pub fn run_frame(&mut self) {
        let limit = self.bus.cycles + 2 * CYCLES_PER_FRAME_PAL as u64;
        while !self.bus.frame_done && self.bus.cycles < limit {
            self.cpu.int_line = self.bus.irq_line();
            self.cpu.step(&mut self.bus);
        }
        self.bus.frame_done = false;
        self.frame += 1;
    }

    /// The machine runs at PAL timing (313 lines, 50 Hz).
    pub fn pal(&self) -> bool {
        self.bus.vdp.pal
    }

    /// Player `n`'s buttons ([`bus::button`] bits, pressed = 1).
    pub fn set_pad(&mut self, n: usize, buttons: u8) {
        self.bus.pads[n] = buttons;
    }

    /// Pause (SMS: an NMI on the press) or Start (GG).
    pub fn set_pause(&mut self, down: bool) {
        if self.bus.system == System::Gg {
            self.bus.start = down;
        } else {
            if down && !self.pause {
                self.cpu.nmi();
            }
            self.pause = down;
        }
    }

    /// The picture's size: 256 x (192, 224 or 240) on SMS, 160 x 144 on GG.
    pub fn frame_size(&self) -> (usize, usize) {
        if self.bus.system == System::Gg { (vdp::GG_W, vdp::GG_H) } else { (vdp::WIDTH, self.bus.vdp.frame_height as usize) }
    }

    /// Row `y` of the picture (0x00RRGGBB per pixel).
    pub fn frame_row(&self, y: usize) -> &[u32] {
        let fb = &self.bus.vdp.fb;
        if self.bus.system == System::Gg {
            let o = (y + vdp::GG_Y) * vdp::WIDTH + vdp::GG_X;
            &fb[o..o + vdp::GG_W]
        } else {
            &fb[y * vdp::WIDTH..(y + 1) * vdp::WIDTH]
        }
    }

    /// The picture as a TV shows it, the frame the apps and the desktop window draw: a Master
    /// System's is always 256 x [`SCREEN_H`] (224), a Game Gear's its 160 x 144 window. On a TV
    /// the Master System's 192-line picture sits inside the border, and the 224-line mode uses
    /// more of the same screen: so a 192-line frame is centred, 16 border lines above and below,
    /// a 224-line frame fills it, and a 240-line frame (no NTSC title uses it) shows its middle
    /// 224 lines. Every line keeps its height.
    pub fn screen_size(&self) -> (usize, usize) {
        if self.bus.system == System::Gg { (vdp::GG_W, vdp::GG_H) } else { (vdp::WIDTH, SCREEN_H) }
    }

    /// Row `y` of [`Sms::screen_size`]'s picture: the VDP's line, or `None` on a border line,
    /// which shows [`Sms::border`].
    pub fn screen_row(&self, y: usize) -> Option<&[u32]> {
        let (_, h) = self.frame_size();
        if self.bus.system == System::Gg {
            return Some(self.frame_row(y));
        }
        // the frame's first line on the screen: 16 for 192 lines, 0 for 224, -8 for 240
        let top = (SCREEN_H as isize - h as isize) / 2;
        let line = y as isize - top;
        (0..h as isize).contains(&line).then(|| self.frame_row(line as usize))
    }

    /// The border's colour (the backdrop: CRAM entry 16 + register 7's low nibble), 0x00RRGGBB, as
    /// it stands at the end of the frame.
    pub fn border(&self) -> u32 {
        self.bus.vdp.color(16 + (self.bus.vdp.regs[7] & 0x0F) as usize)
    }

    /// The sound made since the last call (stereo, at [`Sms::set_audio_rate`]'s rate, 44.1 kHz
    /// by default), appended to `out`.
    pub fn drain_audio(&mut self, out: &mut Vec<[i16; 2]>) {
        self.bus.psg.drain(out);
    }

    /// The host's sample rate.
    pub fn set_audio_rate(&mut self, rate: u32) {
        self.bus.psg.set_rate(rate);
    }

    /// Battery-backed cart RAM, if the program has used it.
    pub fn save_ram(&self) -> Option<&[u8]> {
        self.bus.cart_ram_used.then_some(&self.bus.cart_ram[..])
    }

    /// Cart RAM changed since the last call (the frontend then writes the battery file).
    pub fn take_save_dirty(&mut self) -> bool {
        std::mem::take(&mut self.bus.cart_ram_dirty)
    }

    /// Puts a battery file's contents in cart RAM (a short file fills the start, a long one is
    /// cut at 32K). Done at power-on, before the first frame: the cart then counts as having a
    /// battery save.
    pub fn load_save_ram(&mut self, data: &[u8]) {
        let n = data.len().min(self.bus.cart_ram.len());
        self.bus.cart_ram[..n].copy_from_slice(&data[..n]);
        self.bus.cart_ram_used |= n > 0;
        self.bus.cart_ram_dirty = false;
    }
}

/// Save states: bincode of the whole machine except the ROM (a state belongs to its cart). The
/// layout has no version of its own; the frontend's slot header and cherry-ffi's state header
/// carry [`STATE_VERSION`], raised whenever these structures change.
#[cfg(feature = "savestate")]
impl Sms {
    pub fn save_state(&self) -> Vec<u8> {
        bincode::serialize(self).expect("the machine serialises")
    }

    /// Loads a state made by [`Sms::save_state`] for the same cart. The machine is untouched
    /// when the data does not decode or does not fit this cart (sizes, system).
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        let mut s: Sms = bincode::deserialize(data).map_err(|e| format!("not a Cherry state: {e}"))?;
        let b = &s.bus;
        let v = &b.vdp;
        let sizes = [b.ram.len(), b.cart_ram.len(), v.vram.len(), v.cram.len(), v.fb.len()];
        if sizes != [0x2000, 0x8000, 0x4000, 64, vdp::WIDTH * vdp::MAX_HEIGHT] {
            return Err(format!("a state with the wrong memory sizes {sizes:?}"));
        }
        if b.system != self.bus.system {
            return Err(format!("a {:?} state, this cart runs as {:?}", b.system, self.bus.system));
        }
        s.bus.rom = std::mem::take(&mut self.bus.rom);
        s.bus.vdp.timing = self.bus.vdp.timing;
        s.bus.remap();
        *self = s;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sms(system: &str) -> Sms {
        Sms::new(&Cart::load(&[0u8; 0x8000], Some(system)).unwrap(), false)
    }

    #[test]
    fn the_screen_centres_the_frame_in_the_border() {
        let mut s = sms("sms");
        assert_eq!(s.screen_size(), (256, 224));
        // 192 lines: 16 border lines, the frame, 16 more
        assert!(s.screen_row(15).is_none() && s.screen_row(208).is_none());
        assert_eq!(s.screen_row(16).unwrap().as_ptr(), s.frame_row(0).as_ptr());
        assert_eq!(s.screen_row(207).unwrap().as_ptr(), s.frame_row(191).as_ptr());
        // 224 lines fill it; 240 show the middle 224
        s.bus.vdp.frame_height = 224;
        assert_eq!(s.screen_row(0).unwrap().as_ptr(), s.frame_row(0).as_ptr());
        assert_eq!(s.screen_row(223).unwrap().as_ptr(), s.frame_row(223).as_ptr());
        s.bus.vdp.frame_height = 240;
        assert_eq!(s.screen_row(0).unwrap().as_ptr(), s.frame_row(8).as_ptr());
        assert_eq!(s.screen_row(223).unwrap().as_ptr(), s.frame_row(231).as_ptr());
        // the border is the backdrop: CRAM 16 + register 7
        s.bus.vdp.cram[16 + 3] = 0x30; // SMS: 00BBGGRR, blue at full
        s.bus.vdp.regs[7] = 0x03;
        assert_eq!(s.border(), 0x0000FF);
        // a Game Gear's screen is its window
        let g = sms("gg");
        assert_eq!(g.screen_size(), (160, 144));
        assert_eq!(g.screen_row(0).unwrap().as_ptr(), g.frame_row(0).as_ptr());
    }
}
