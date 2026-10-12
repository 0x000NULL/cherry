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

/// The layout of [`Sms::save_state`]'s bytes, which carry no version of their own: the frontend's
/// slot header and cherry-ffi's state header record this number. Raise it whenever the machine's
/// serialized structures change, so older states are refused, not misread.
pub const STATE_VERSION: u32 = 4;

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
            self.cpu.int_line = self.bus.vdp.irq();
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
        s.bus.remap();
        *self = s;
        Ok(())
    }
}
