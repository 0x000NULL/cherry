//! The machine around the Z80: the Sega mapper, work RAM, cart RAM, the I/O port map, the pads,
//! and the clock that steps the VDP a line at a time.
//!
//! Sources: Charles MacDonald, *SMS/GG hardware notes* (2002-11-12) for the memory map, the port
//! maps (SMS 2 / GG decoding on A7, A6, A0), ports 3E/3F/DC/DD, the GG's ports 00-06 and region
//! detection through TH; SMS Power! "Mappers" for the Sega mapper (FFFC-FFFF, the fixed first 1K,
//! cart RAM banking).

use crate::cart::{Cart, Region, System};
use crate::cpu::z80::Z80Bus;
use crate::psg::Psg;
use crate::vdp::{CYCLES_PER_LINE, Chip, FLAG_CYCLE, IRQ_CYCLE, Vdp};

/// Pad buttons, as bits of [`Bus::pads`] (pressed = 1).
pub mod button {
    pub const UP: u8 = 0x01;
    pub const DOWN: u8 = 0x02;
    pub const LEFT: u8 = 0x04;
    pub const RIGHT: u8 = 0x08;
    /// Button 1 (TL).
    pub const B1: u8 = 0x10;
    /// Button 2 (TR).
    pub const B2: u8 = 0x20;
}

#[derive(Clone)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub struct Bus {
    #[cfg_attr(feature = "savestate", serde(skip))]
    pub rom: Vec<u8>,
    pub ram: Vec<u8>,
    /// 32K of cart RAM (most carts have 8K, mirrored), battery-backed.
    pub cart_ram: Vec<u8>,
    /// The program has mapped cart RAM in at least once: the cart has a battery save.
    pub cart_ram_used: bool,
    /// Cart RAM changed since the frontend last saved it.
    pub cart_ram_dirty: bool,
    /// The mapper registers FFFC-FFFF.
    pub map: [u8; 4],
    bank_off: [usize; 3],
    pub vdp: Vdp,
    pub psg: Psg,
    pub system: System,
    pub region: Region,
    /// Port 3E (memory control) and 3F (I/O control).
    pub mem_ctrl: u8,
    pub io_ctrl: u8,
    /// The GG's ports 00-06.
    pub gg_regs: [u8; 7],
    /// Player 1 and 2 buttons (pressed = 1, [`button`] bits).
    pub pads: [u8; 2],
    /// The GG's Start button.
    pub start: bool,
    /// CPU cycles since power-on.
    pub cycles: u64,
    /// The cycle within the current line.
    pub line_cycle: u32,
    /// Set when the VDP finished a frame; the runner clears it.
    pub frame_done: bool,
}

impl Bus {
    pub fn new(cart: &Cart, pal: bool) -> Self {
        let chip = match cart.system {
            System::Gg => Chip::Gg,
            _ => Chip::Sms2,
        };
        let mut b = Bus {
            rom: cart.rom.clone(),
            ram: vec![0; 0x2000],
            cart_ram: vec![0; 0x8000],
            cart_ram_used: false,
            cart_ram_dirty: false,
            map: [0, 0, 1, 2],
            bank_off: [0; 3],
            vdp: Vdp::new(chip, pal),
            psg: Psg::new(if pal { crate::CPU_HZ_PAL } else { crate::CPU_HZ }, 44_100),
            system: cart.system,
            region: cart.region,
            mem_ctrl: 0xAB,
            io_ctrl: 0xFF,
            gg_regs: [0xC0, 0x7F, 0xFF, 0x00, 0xFF, 0x00, 0xFF],
            pads: [0; 2],
            start: false,
            cycles: 0,
            line_cycle: 0,
            frame_done: false,
        };
        b.remap();
        b
    }

    /// Recomputes the three slots' ROM offsets from FFFD-FFFF.
    pub(crate) fn remap(&mut self) {
        let banks = self.rom.len() / 0x4000;
        for s in 0..3 {
            self.bank_off[s] = (self.map[s + 1] as usize % banks) * 0x4000;
        }
    }

    #[inline(always)]
    fn read_mem(&self, a: u16) -> u8 {
        let a = a as usize;
        match a {
            0x0000..=0x03FF => self.rom[a],
            0x0400..=0x3FFF => self.rom[self.bank_off[0] + a],
            0x4000..=0x7FFF => self.rom[self.bank_off[1] + (a - 0x4000)],
            0x8000..=0xBFFF => {
                if self.map[0] & 0x08 != 0 {
                    self.cart_ram[self.cart_ram_bank() + (a - 0x8000)]
                } else {
                    self.rom[self.bank_off[2] + (a - 0x8000)]
                }
            }
            _ => self.ram[a & 0x1FFF],
        }
    }

    fn cart_ram_bank(&self) -> usize {
        if self.map[0] & 0x04 != 0 { 0x4000 } else { 0 }
    }

    #[inline(always)]
    fn write_mem(&mut self, a: u16, v: u8) {
        match a {
            0x8000..=0xBFFF if self.map[0] & 0x08 != 0 => {
                let i = self.cart_ram_bank() + (a as usize - 0x8000);
                if self.cart_ram[i] != v {
                    self.cart_ram[i] = v;
                    self.cart_ram_dirty = true;
                }
            }
            0xC000..=0xFFFF => {
                self.ram[a as usize & 0x1FFF] = v;
                if a >= 0xFFFC {
                    self.map[(a - 0xFFFC) as usize] = v;
                    if a == 0xFFFC {
                        if v & 0x08 != 0 {
                            self.cart_ram_used = true;
                        }
                    } else {
                        self.remap();
                    }
                }
            }
            _ => {}
        }
    }

    /// Port DC: pad 1, and pad 2's up/down. Pressed buttons read 0.
    fn port_dc(&self) -> u8 {
        !(self.pads[0] & 0x3F | (self.pads[1] & 0x03) << 6)
    }

    /// Port DD: pad 2's rest, RESET (never pressed), and the TH pins: an output pin reads back its
    /// level on export machines and the inverse on Japanese ones (port 3F, MacDonald 4.).
    fn port_dd(&self) -> u8 {
        let p2 = !(self.pads[1] >> 2) & 0x0F;
        let th = |dir_bit: u8, out_bit: u8| -> u8 {
            if self.io_ctrl & dir_bit != 0 {
                1
            } else {
                let level = (self.io_ctrl & out_bit != 0) as u8;
                if self.region == Region::Japan { level ^ 1 } else { level }
            }
        };
        p2 | 0x30 | th(0x02, 0x20) << 6 | th(0x08, 0x80) << 7
    }

    /// Port 00 on the GG: Start (bit 7, 0 = pressed) and the region (bit 6, 1 = export).
    fn gg_port0(&self) -> u8 {
        (if self.start { 0 } else { 0x80 }) | if self.region == Region::Export { 0x40 } else { 0 }
    }

    /// The TH pins' levels for an I/O control value: an input pin is pulled high, an output pin
    /// is at its level.
    fn th_levels(c: u8) -> (bool, bool) {
        (c & 0x02 != 0 || c & 0x20 != 0, c & 0x08 != 0 || c & 0x80 != 0)
    }

    fn write_io_ctrl(&mut self, v: u8) {
        // TH rising on either port latches the H counter (the light gun's mechanism; FluBBa's
        // test: 0 -> 1 latches, 1 -> 0 does not).
        let (a0, b0) = Self::th_levels(self.io_ctrl);
        let (a1, b1) = Self::th_levels(v);
        if (!a0 && a1) || (!b0 && b1) {
            self.vdp.h_latch = Vdp::h_counter_at(self.line_cycle);
        }
        self.io_ctrl = v;
    }
}

impl Z80Bus for Bus {
    #[inline(always)]
    fn read(&mut self, a: u16) -> u8 {
        self.read_mem(a)
    }

    #[inline(always)]
    fn write(&mut self, a: u16, v: u8) {
        self.write_mem(a, v)
    }

    fn port_in(&mut self, port: u16) -> u8 {
        let p = port as u8;
        if self.system == System::Gg && p <= 0x06 {
            return if p == 0 { self.gg_port0() } else { self.gg_regs[p as usize] };
        }
        match p & 0xC1 {
            0x00 | 0x01 => 0xFF,
            0x40 => self.vdp.v_counter(),
            0x41 => self.vdp.h_latch,
            0x80 => self.vdp.read_data(),
            0x81 => self.vdp.read_status(),
            _ => {
                if self.mem_ctrl & 0x04 != 0 {
                    return 0xFF;
                }
                if self.system == System::Gg && !matches!(p, 0xC0 | 0xC1 | 0xDC | 0xDD) {
                    return 0xFF;
                }
                if p & 1 == 0 { self.port_dc() } else { self.port_dd() }
            }
        }
    }

    fn port_out(&mut self, port: u16, v: u8) {
        let p = port as u8;
        if self.system == System::Gg && p <= 0x06 {
            if p == 6 {
                self.psg.stereo = v;
            }
            if p != 0 {
                self.gg_regs[p as usize] = v;
            }
            return;
        }
        match p & 0xC1 {
            0x00 => self.mem_ctrl = v,
            0x01 => self.write_io_ctrl(v),
            0x40 | 0x41 => self.psg.write(v),
            0x80 => self.vdp.write_data(v),
            0x81 => self.vdp.write_control(v),
            _ => {}
        }
    }

    #[inline(always)]
    fn tick(&mut self, t: u32) {
        self.cycles += t as u64;
        self.psg.run(t);
        let before = self.line_cycle;
        self.line_cycle += t;
        if before < IRQ_CYCLE && self.line_cycle >= IRQ_CYCLE {
            self.vdp.irq_point();
        }
        if self.line_cycle >= CYCLES_PER_LINE {
            self.line_cycle -= CYCLES_PER_LINE;
            if self.vdp.end_line() {
                self.frame_done = true;
            }
            if self.line_cycle >= FLAG_CYCLE {
                self.vdp.flag_point();
            }
        } else if before < FLAG_CYCLE && self.line_cycle >= FLAG_CYCLE {
            self.vdp.flag_point();
        }
        if self.line_cycle >= self.vdp.col_cycle {
            self.vdp.collision_point();
        }
    }
}
