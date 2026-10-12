//! Cherry: a Sega Master System / Mark III / Game Gear emulator core.
//!
//! [`Sms`] is the machine: the Z80 ([`cpu::z80`], self-contained) and the [`bus::Bus`] around it
//! (mapper, RAM, I/O, [`vdp`], [`psg`]). Carts boot straight in with the state the BIOS leaves
//! (no BIOS, ever): see [`Sms::new`].

pub mod bus;
pub mod cart;
pub mod cpu;
pub mod psg;
pub mod vdp;

use bus::Bus;
use cart::{Cart, System};
use cpu::z80::Z80;

/// CPU cycles per frame: 262 or 313 lines of 228.
pub const CYCLES_PER_FRAME: u32 = 262 * vdp::CYCLES_PER_LINE;
pub const CYCLES_PER_FRAME_PAL: u32 = 313 * vdp::CYCLES_PER_LINE;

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

    /// Battery-backed cart RAM, if the program has used it.
    pub fn save_ram(&self) -> Option<&[u8]> {
        self.bus.cart_ram_used.then_some(&self.bus.cart_ram[..])
    }
}
