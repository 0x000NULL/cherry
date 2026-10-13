//! The machine around the Z80: the Sega mapper, work RAM, cart RAM, the I/O port map, the pads,
//! and the clock that steps the VDP a line at a time.
//!
//! Sources: Charles MacDonald, *SMS/GG hardware notes* (2002-11-12) for the memory map, the port
//! maps (SMS 2 / GG decoding on A7, A6, A0), ports 3E/3F/DC/DD, the GG's ports 00-06 and region
//! detection through TH; SMS Power! "Mappers" for the Sega mapper (FFFC-FFFF, the fixed first 1K,
//! cart RAM banking) and the Codemasters mapper (a register over each slot, banks 0, 1, 0 at
//! power-on, no fixed 1K, 4000h bit 7 putting 8K of cart RAM at A000-BFFF). The FM unit (a Japanese Master System, so a Japan-region SMS cart): ports
//! F0h / F1h write the YM2413's address and data, F2h is the audio control (MacDonald 7.; SMS
//! Power! "Audio Control Port": bit 0 FM on, bit 1 the PSG's mute, 00 PSG only, 01 FM only, 10
//! neither, 11 both; read back with the I/O chip off (3Eh bit 2) in bits 1-0, bits 7-5 a 12-bit
//! C-Sync counter's bits 11, 7, 3, counted here once a line).

use crate::cart::{Cart, Mapper, Region, System};
use crate::cpu::z80::Z80Bus;
use crate::opll::Opll;
use crate::psg::Psg;
use crate::vdp::{Chip, LINE_SUB, SUB, Vdp};

// Where the Z80 meets the VDP, in [`SUB`] units (half a master clock; 30 a CPU cycle) from the
// moment Cherry's Z80 makes an I/O access (3 T into the 4-T I/O cycle: T3's rising edge).
// Fitted to FluBBa's SMS VDP Test (COMPAT "VDP timing"); the Z80's own documented points are
// noted beside each.
/// An IN reads the VDP as it is at T3's rising edge (the Z80 latches the data half a T later).
const IN_AT: i32 = 0;
/// An OUT takes effect (the TH latch, a VDP write) half a T earlier, at Tw's falling edge.
const OUT_AT: i32 = -15;
/// The VDP's IRQ is seen by an instruction ending at least this long after it is raised: the Z80
/// samples /INT at the rising edge of the last T-state (1 T), plus the 2 T the VDP's /INT output
/// takes to reach it.
const INT_SEEN: i32 = 3 * SUB as i32;
/// How far the VDP runs behind the CPU between accesses, so that an access sampled earlier than
/// its call still finds the VDP before that point.
const LAG: u64 = 4 * SUB as u64;

/// The FM chip's level in the mix: a full-scale FM voice (+-255) at 48 of a PSG channel's 32767
/// full scale per unit, about 2 dB under a PSG channel at full volume (Cherry's choice, tuned by
/// ear on the listening pass; the console's real mix is not documented).
pub const FM_GAIN: i32 = 48;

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
    pub mapper: Mapper,
    /// The mapper registers: Sega's FFFC-FFFF (control, slots 0-2); Codemasters' slots in 1-3.
    pub map: [u8; 4],
    /// Codemasters: cart RAM at A000-BFFF (4000h bit 7).
    pub cm_ram: bool,
    bank_off: [usize; 3],
    pub vdp: Vdp,
    pub psg: Psg,
    /// The YM2413, when the machine has one (a Japan-region Master System).
    pub fm: Option<Opll>,
    /// Port F2h: bit 0 FM on, bit 1 PSG off (when bit 0 is clear).
    pub audio_ctrl: u8,
    /// The C-Sync counter port F2h reads back (12 bits).
    csync: u16,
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
    /// The VDP's time ([`SUB`] units since power-on) and its position in the line (units since
    /// the V counter's step).
    pub vdp_time: u64,
    pub vpos: u32,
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
            mapper: cart.mapper,
            map: match cart.mapper {
                Mapper::Sega => [0, 0, 1, 2],
                Mapper::Codemasters => [0, 0, 1, 0],
            },
            cm_ram: false,
            bank_off: [0; 3],
            vdp: Vdp::new(chip, pal),
            psg: Psg::new(if pal { crate::CPU_HZ_PAL } else { crate::CPU_HZ }, 44_100),
            fm: (cart.system == System::Sms && cart.region == Region::Japan).then(Opll::new),
            audio_ctrl: 0,
            csync: 0,
            system: cart.system,
            region: cart.region,
            mem_ctrl: 0xAB,
            io_ctrl: 0xFF,
            gg_regs: [0xC0, 0x7F, 0xFF, 0x00, 0xFF, 0x00, 0xFF],
            pads: [0; 2],
            start: false,
            cycles: 0,
            vdp_time: 0,
            vpos: 0,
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
            0x0000..=0x03FF if self.mapper == Mapper::Sega => self.rom[a],
            0x0000..=0x3FFF => self.rom[self.bank_off[0] + a],
            0x4000..=0x7FFF => self.rom[self.bank_off[1] + (a - 0x4000)],
            0x8000..=0xBFFF if self.mapper == Mapper::Codemasters => {
                if self.cm_ram && a >= 0xA000 {
                    self.cart_ram[a - 0xA000]
                } else {
                    self.rom[self.bank_off[2] + (a - 0x8000)]
                }
            }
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
        if self.mapper == Mapper::Codemasters {
            return self.write_codemasters(a, v);
        }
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

    /// A write with the Codemasters mapper: anywhere in a slot sets its bank; 4000h-7FFFh's bit 7
    /// also maps cart RAM over A000-BFFF, where writes then go to the RAM.
    fn write_codemasters(&mut self, a: u16, v: u8) {
        match a {
            0x0000..=0x3FFF => self.map[1] = v,
            0x4000..=0x7FFF => {
                self.map[2] = v & 0x7F;
                self.cm_ram = v & 0x80 != 0;
                self.cart_ram_used |= self.cm_ram;
            }
            0xA000..=0xBFFF if self.cm_ram => {
                let i = a as usize - 0xA000;
                if self.cart_ram[i] != v {
                    self.cart_ram[i] = v;
                    self.cart_ram_dirty = true;
                }
                return;
            }
            0x8000..=0xBFFF => self.map[3] = v,
            _ => {
                self.ram[a as usize & 0x1FFF] = v;
                return;
            }
        }
        self.remap();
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

    /// Port F2h written: FM and PSG on or off (00 PSG, 01 FM, 10 neither, 11 both).
    fn write_audio_ctrl(&mut self, v: u8) {
        self.audio_ctrl = v & 3;
        self.psg.mute = matches!(self.audio_ctrl, 1 | 2);
        if self.audio_ctrl & 1 == 0 {
            self.psg.ext = 0;
        }
    }

    /// Port F2h read with the I/O chip off.
    fn read_audio_ctrl(&self) -> u8 {
        let c = self.csync;
        ((c >> 11 & 1) << 7 | (c >> 7 & 1) << 6 | (c >> 3 & 1) << 5) as u8 | self.audio_ctrl
    }

    /// The CPU's time `d` units after now, on the VDP's clock.
    #[inline(always)]
    fn at(&self, d: i32) -> u64 {
        (self.cycles * SUB as u64).saturating_add_signed(d as i64 - self.vdp.timing.phase as i64)
    }

    /// Runs the VDP to `t` ([`SUB`] units), firing its line events in order: the INT and OVR
    /// flags, the collision, the IRQs, the next line. An event at a position is seen by an access
    /// sampled there.
    pub fn run_vdp(&mut self, t: u64) {
        if t <= self.vdp_time {
            return;
        }
        let mut d = t - self.vdp_time;
        self.vdp_time = t;
        let tm = self.vdp.timing;
        while d > 0 {
            let a = self.vpos;
            let b = a + d.min((LINE_SUB - a) as u64) as u32;
            d -= (b - a) as u64;
            if a < tm.flags && tm.flags <= b {
                self.vdp.flag_point();
            }
            let col = self.vdp.col_pos;
            if a < col && col <= b {
                self.vdp.collision_point();
            }
            if a < tm.x_latch && tm.x_latch <= b {
                self.vdp.x_scroll = self.vdp.regs[8];
            }
            if a < tm.frame_irq && tm.frame_irq <= b {
                self.vdp.frame_irq_point();
            }
            if a < tm.line_irq && tm.line_irq <= b {
                self.vdp.line_irq_point();
            }
            self.vpos = b;
            if b == LINE_SUB {
                self.vpos = 0;
                self.csync = (self.csync + 1) & 0xFFF;
                if self.vdp.end_line() {
                    self.frame_done = true;
                }
                if tm.flags == 0 {
                    // flags at the step itself (the Game Gear): with the new line
                    self.vdp.flag_point();
                }
            }
        }
    }

    /// The VDP's IRQ output where the Z80 samples /INT, ahead of the next instruction.
    pub fn irq_line(&mut self) -> bool {
        self.run_vdp(self.at(-INT_SEEN));
        self.vdp.irq()
    }

    fn write_io_ctrl(&mut self, v: u8) {
        // TH rising on either port latches the H counter (the light gun's mechanism; FluBBa's
        // test: 0 -> 1 latches, 1 -> 0 does not).
        let (a0, b0) = Self::th_levels(self.io_ctrl);
        let (a1, b1) = Self::th_levels(v);
        if (!a0 && a1) || (!b0 && b1) {
            self.vdp.h_latch = self.vdp.h_count(self.vpos);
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
        self.run_vdp(self.at(IN_AT));
        let p = port as u8;
        if self.system == System::Gg && p <= 0x06 {
            return if p == 0 { self.gg_port0() } else { self.gg_regs[p as usize] };
        }
        match p & 0xC1 {
            0x00 | 0x01 => 0xFF,
            0x40 => self.vdp.v_counter_at(self.vpos),
            0x41 => self.vdp.h_latch,
            0x80 => self.vdp.read_data(),
            0x81 => self.vdp.read_status(),
            _ => {
                if self.mem_ctrl & 0x04 != 0 {
                    return if p == 0xF2 && self.fm.is_some() { self.read_audio_ctrl() } else { 0xFF };
                }
                if self.system == System::Gg && !matches!(p, 0xC0 | 0xC1 | 0xDC | 0xDD) {
                    return 0xFF;
                }
                if p & 1 == 0 { self.port_dc() } else { self.port_dd() }
            }
        }
    }

    fn port_out(&mut self, port: u16, v: u8) {
        self.run_vdp(self.at(OUT_AT));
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
            _ => {
                if let Some(fm) = &mut self.fm {
                    match p {
                        0xF0 => fm.write_addr(v),
                        0xF1 => fm.write_data(v),
                        0xF2 => self.write_audio_ctrl(v),
                        _ => {}
                    }
                }
            }
        }
    }

    #[inline(always)]
    fn tick(&mut self, t: u32) {
        self.cycles += t as u64;
        if let Some(fm) = &mut self.fm {
            // clocked from the CPU's clock: a sample every 72
            fm.run(t);
            if self.audio_ctrl & 1 != 0 {
                self.psg.ext = fm.level * FM_GAIN;
            }
        }
        self.psg.run(t);
        self.run_vdp(self.at(0).saturating_sub(LAG));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bus(region: Region) -> Bus {
        let mut cart = Cart::load(&[0u8; 0x8000], Some("sms")).unwrap();
        cart.region = region;
        Bus::new(&cart, false)
    }

    /// Four 16K banks, each filled with its number, with a Codemasters header in bank 1.
    fn codemasters() -> Bus {
        let mut rom: Vec<u8> = (0..4u8).flat_map(|b| [b; 0x4000]).collect();
        rom[0x7FE0..0x7FF0].copy_from_slice(&[4, 0x31, 0x08, 0x93, 0x10, 0x59, 0x34, 0x12, 0xCC, 0xED, 0, 0, 0, 0, 0, 0]);
        let cart = Cart::load(&rom, Some("sms")).unwrap();
        assert_eq!(cart.mapper, Mapper::Codemasters);
        Bus::new(&cart, false)
    }

    #[test]
    fn the_codemasters_mapper() {
        let mut b = codemasters();
        // banks 0, 1, 0 at power-on
        assert_eq!((b.read(0x0000), b.read(0x4000), b.read(0x8000)), (0, 1, 0));
        // a write anywhere in a slot sets its bank; slot 0 has no fixed first 1K
        b.write(0x8000, 3);
        b.write(0x1234, 2);
        assert_eq!((b.read(0x0000), b.read(0x03FF), b.read(0xBFFF)), (2, 2, 3));
        // FFFC-FFFF are only RAM here
        b.write(0xFFFF, 0);
        assert_eq!(b.read(0x8000), 3);
        // 4000h's bit 7: cart RAM over A000-BFFF, ROM below
        b.write(0x4000, 0x81);
        assert_eq!(b.read(0x4000), 1);
        b.write(0xA000, 0x55);
        assert_eq!((b.read(0x9FFF), b.read(0xA000)), (3, 0x55));
        assert!(b.cart_ram_dirty);
        // a Sega-mapper cart keeps its first 1K fixed
        let mut rom: Vec<u8> = (0..4u8).flat_map(|b| [b; 0x4000]).collect();
        rom[0x7FE0] = 0;
        let mut s = Bus::new(&Cart::load(&rom, Some("sms")).unwrap(), false);
        s.write(0xFFFD, 2);
        assert_eq!((s.read(0x0000), s.read(0x0400)), (0, 2));
    }

    #[test]
    fn the_fm_unit_is_detected_through_port_f2() {
        let mut b = bus(Region::Japan);
        assert!(b.fm.is_some());
        // the I/O chip off (3Eh bit 2), then F2h reads back what was written in bits 1-0
        b.port_out(0x3E, 0xAB | 0x04);
        b.port_out(0xF2, 0x01);
        assert_eq!(b.port_in(0xF2) & 0x1F, 0x01);
        b.port_out(0xF2, 0x00);
        assert_eq!(b.port_in(0xF2) & 0x1F, 0x00);
        // an export machine has none: the write is lost, the read floats
        let mut e = bus(Region::Export);
        assert!(e.fm.is_none());
        e.port_out(0x3E, 0xAB | 0x04);
        e.port_out(0xF2, 0x01);
        assert_eq!(e.port_in(0xF2), 0xFF);
    }

    #[test]
    fn port_f2_switches_fm_and_psg() {
        let mut b = bus(Region::Japan);
        for (v, psg_muted) in [(0, false), (1, true), (2, true), (3, false)] {
            b.port_out(0xF2, v);
            assert_eq!(b.psg.mute, psg_muted, "F2h = {v}");
        }
        // with FM on, the chip's level reaches the mixer as it runs
        b.port_out(0xF2, 1);
        for (r, v) in [(0x01, 0x21), (0x02, 0x3F), (0x05, 0xF0), (0x10, 0x20), (0x30, 0x00), (0x20, 0x19)] {
            b.port_out(0xF0, r);
            b.port_out(0xF1, v);
        }
        let mut heard = false;
        for _ in 0..20_000 {
            b.tick(4);
            heard |= b.psg.ext != 0;
        }
        assert!(heard);
    }
}
