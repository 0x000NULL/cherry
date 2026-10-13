//! The VDP: 315-5124 (SMS / Mark III), 315-5246 (SMS 2) and the Game Gear's, in Mode 4.
//!
//! Source: Charles MacDonald, *Sega Master System VDP documentation* (2002-11-12): the ports,
//! the command word, the read buffer, status flags, CRAM (and the GG's 12-bit latch), the mode
//! table and extended heights, the registers, background scrolling and its locks, sprite parsing,
//! overflow and collision, the V counter tables and both interrupts.
//!
//! Rendering is per scanline, at the end of the line (registers as they stand then). The TMS9918
//! modes (0-3) show the backdrop until M7.

/// Which VDP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub enum Chip {
    /// 315-5124: Mark III and the first SMS. Register 2 bit 0 masks the name table row; only
    /// the first four sprites of a line zoom horizontally; no extended heights.
    Sms1,
    /// 315-5246: SMS 2 (and Cherry's default SMS): 224- and 240-line modes.
    Sms2,
    /// The Game Gear's VDP in GG mode: 12-bit CRAM, the 160x144 window.
    Gg,
}

pub const WIDTH: usize = 256;
/// The tallest picture (240-line mode).
pub const MAX_HEIGHT: usize = 240;
/// CPU cycles per line: 342 dots at 2/3 of a cycle each.
pub const CYCLES_PER_LINE: u32 = 228;
/// The VDP's time unit: half a master clock. A CPU cycle is 15 master clocks (30 units), a dot
/// 10 (20 units), an H count two dots (40 units), so every edge of both clocks falls on a unit.
pub const SUB: u32 = 30;
pub const DOT: u32 = 20;
/// A line in [`SUB`] units (342 dots).
pub const LINE_SUB: u32 = CYCLES_PER_LINE * SUB;

// The line's events, in units after the V counter's step (Cherry's line start), which is on H
// count F4h's second dot (dot 319 of 0-341 counting from H count 00h). FluBBa's SMS VDP Test
// measures them to the H count (its readme: the IRQs at F3h, the flags at F5h); the dot within
// the count and the CPU's sampling points (bus.rs) were fitted to its 55 checks (COMPAT "VDP
// timing").
const LINE_START_DOT: u32 = 319;
/// The frame IRQ: F3h's second dot, two dots before the step.
pub const FRAME_IRQ_POS: u32 = LINE_SUB - 2 * DOT;
/// The line IRQ: a dot later, F4h's first.
pub const LINE_IRQ_POS: u32 = LINE_SUB - DOT;
/// The INT and OVR flags: F5h's first dot, a dot after the step.
pub const FLAG_POS: u32 = DOT;
/// A collision at pixel x is seen at dot COL_DOT + x after the step (FluBBa: X 83h at 47h).
const COL_DOT: u32 = 36;
/// The Game Gear's window into the 256x192 picture.
pub const GG_X: usize = 48;
pub const GG_Y: usize = 24;
pub const GG_W: usize = 160;
pub const GG_H: usize = 144;

#[derive(Clone)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub struct Vdp {
    pub chip: Chip,
    pub pal: bool,
    pub regs: [u8; 16],
    pub vram: Vec<u8>,
    /// 32 bytes (SMS) or 64 (GG, little-endian 12-bit words).
    pub cram: Vec<u8>,
    addr: u16,
    code: u8,
    latch_second: bool,
    read_buf: u8,
    gg_cram_latch: u8,
    /// INT (bit 7), OVR (6), COL (5).
    status: u8,
    /// The frame and line interrupt outputs (pending until the control port is read).
    frame_irq: bool,
    line_irq: bool,
    /// The frame interrupt came at this line's end: the INT flag follows at H count F5h.
    frame_flag_due: bool,
    /// This line's sprites overflowed: OVR is set at H count F5h.
    ovr_due: bool,
    /// The line cycle at which this line's first sprite collision sets COL (u32::MAX: none).
    pub col_pos: u32,
    line_counter: u8,
    /// The line being generated, 0 .. lines per frame.
    pub line: u16,
    /// The vertical scroll in effect for this frame.
    vscroll: u8,
    /// The H counter latched by TH.
    pub h_latch: u8,
    /// The picture: 0x00RRGGBB, `WIDTH` wide, `height()` lines used.
    /// (Kept in save states: a loaded state shows its own picture.)
    pub fb: Vec<u32>,
    /// The active height the last finished frame was drawn at.
    pub frame_height: u16,
}

impl Vdp {
    pub fn new(chip: Chip, pal: bool) -> Self {
        Vdp {
            chip,
            pal,
            regs: [0; 16],
            vram: vec![0; 0x4000],
            cram: vec![0; 64],
            addr: 0,
            code: 0,
            latch_second: false,
            read_buf: 0,
            gg_cram_latch: 0,
            status: 0,
            frame_irq: false,
            line_irq: false,
            frame_flag_due: false,
            ovr_due: false,
            col_pos: u32::MAX,
            line_counter: 0xFF,
            line: 0,
            vscroll: 0,
            h_latch: 0,
            fb: vec![0; WIDTH * MAX_HEIGHT],
            frame_height: 192,
        }
    }

    /// Lines per frame: 262 (NTSC) or 313 (PAL).
    pub fn lines_per_frame(&self) -> u16 {
        if self.pal { 313 } else { 262 }
    }

    fn mode4(&self) -> bool {
        self.regs[0] & 0x04 != 0
    }

    /// The active height: 192, or 224/240 on the SMS 2 / GG VDP in Mode 4 with M2 set and M1 or
    /// M3 (not both). The GG in GG mode still runs the taller frame internally.
    pub fn height(&self) -> u16 {
        if self.chip == Chip::Sms1 || !self.mode4() || self.regs[0] & 0x02 == 0 {
            return 192;
        }
        match (self.regs[1] & 0x10 != 0, self.regs[1] & 0x08 != 0) {
            (true, false) => 224,
            (false, true) => 240,
            _ => 192,
        }
    }

    /// The V counter for the current line (MacDonald's tables).
    pub fn v_counter(&self) -> u8 {
        let l = self.line;
        let h = self.height();
        let v = match (self.pal, h) {
            (false, 192) if l > 0xDA => l - 6,
            (false, 224) if l > 0xEA => l - 6,
            (false, _) => l,
            (true, 192) if l > 0xF2 => l - 57,
            (true, 224) if l > 0x102 => l - 57,
            (true, 240) if l > 0x10A => l - 57,
            (true, _) => l,
        };
        v as u8
    }

    /// The H counter's upper eight bits at `pos` units into the line, whose start is where the V
    /// counter steps. The counter runs 00h-93h then E9h-FFh, a count every two dots (342 dots a
    /// line); the V counter steps at F4h (FluBBa's SMS VDP Test readme and its HCounterValues
    /// table, measured on an SMS).
    pub fn h_count(pos: u32) -> u8 {
        let v = ((LINE_START_DOT + pos / DOT) / 2) % 171;
        (if v > 0x93 { v + (0xE9 - 0x94) } else { v }) as u8
    }

    /// The VDP's IRQ output.
    pub fn irq(&self) -> bool {
        (self.frame_irq && self.regs[1] & 0x20 != 0) || (self.line_irq && self.regs[0] & 0x10 != 0)
    }

    // --- ports ----------------------------------------------------------------------------------

    pub fn write_control(&mut self, v: u8) {
        if !self.latch_second {
            self.addr = (self.addr & 0x3F00) | v as u16;
            self.latch_second = true;
            return;
        }
        self.latch_second = false;
        self.addr = (self.addr & 0x00FF) | ((v as u16 & 0x3F) << 8);
        self.code = v >> 6;
        match self.code {
            0 => {
                self.read_buf = self.vram[self.addr as usize];
                self.addr = (self.addr + 1) & 0x3FFF;
            }
            2 => {
                let r = (v & 0x0F) as usize;
                if r < 11 {
                    self.regs[r] = self.addr as u8;
                }
            }
            _ => {}
        }
    }

    pub fn read_status(&mut self) -> u8 {
        let s = self.status | 0x1F;
        self.status = 0;
        self.frame_irq = false;
        self.line_irq = false;
        self.latch_second = false;
        s
    }

    pub fn write_data(&mut self, v: u8) {
        self.latch_second = false;
        if self.code == 3 {
            if self.chip == Chip::Gg {
                let a = (self.addr & 0x3F) as usize;
                if a & 1 == 0 {
                    self.gg_cram_latch = v;
                } else {
                    self.cram[a - 1] = self.gg_cram_latch;
                    self.cram[a] = v & 0x0F;
                }
            } else {
                self.cram[(self.addr & 0x1F) as usize] = v & 0x3F;
            }
        } else {
            self.vram[self.addr as usize] = v;
        }
        self.read_buf = v;
        self.addr = (self.addr + 1) & 0x3FFF;
    }

    pub fn read_data(&mut self) -> u8 {
        self.latch_second = false;
        let v = self.read_buf;
        self.read_buf = self.vram[self.addr as usize];
        self.addr = (self.addr + 1) & 0x3FFF;
        v
    }

    // --- timing ---------------------------------------------------------------------------------

    /// [`LINE_IRQ_POS`], a dot before the V counter steps into the next line: the line counter
    /// runs for that line (decremented entering lines 0..=height, reloaded entering the others;
    /// an underflow raises the line interrupt, so a handler reads the V counter of the line it
    /// fired for: FluBBa's test).
    pub fn line_irq_point(&mut self) {
        let h = self.height();
        let l = self.line;
        let next = if l + 1 >= self.lines_per_frame() { 0 } else { l + 1 };
        if next <= h {
            let (c, under) = self.line_counter.overflowing_sub(1);
            self.line_counter = c;
            if under {
                self.line_counter = self.regs[10];
                self.line_irq = true;
            }
        } else {
            self.line_counter = self.regs[10];
        }
    }

    /// [`FRAME_IRQ_POS`], two dots before the step: entering line height + 1 (C1h at 192 lines)
    /// raises the frame interrupt (its handler reads V count C1h: FluBBa's test).
    pub fn frame_irq_point(&mut self) {
        let h = self.height();
        if self.line == h {
            self.frame_irq = true;
            self.frame_flag_due = true;
            self.frame_height = h;
        }
    }

    /// [`FLAG_POS`], H count F5h, a dot into the new line: the INT and OVR status flags (FluBBa's
    /// readme).
    pub fn flag_point(&mut self) {
        if self.ovr_due {
            self.ovr_due = false;
            self.status |= 0x40;
        }
        if self.frame_flag_due {
            self.frame_flag_due = false;
            self.status |= 0x80;
            self.frame_irq = true;
        }
    }

    /// The collision pixel's moment arrived: COL is set (at the pixel it occurs; FluBBa's test
    /// measures X 83h at H count 47h).
    pub fn collision_point(&mut self) {
        self.col_pos = u32::MAX;
        self.status |= 0x20;
    }

    /// H count F4h: the V counter steps into the next line, which is drawn now (the X scroll and
    /// the sprites were latched just before, at F3h). Returns true on entering the first line
    /// after the active display: the picture is complete (`run_frame` stops there).
    pub fn end_line(&mut self) -> bool {
        self.line += 1;
        if self.line >= self.lines_per_frame() {
            self.line = 0;
            self.vscroll = self.regs[9];
        }
        self.begin_line();
        self.line == self.height()
    }

    fn begin_line(&mut self) {
        let h = self.height();
        let l = self.line;
        self.col_pos = u32::MAX;
        let mut spr = [0u8; WIDTH];
        let display = self.regs[1] & 0x40 != 0 && self.mode4();
        if l < h {
            // Overflow counts with the display off too; collisions need it on.
            let (ovr, col) = self.eval_sprites(l as u8, &mut spr, true);
            self.ovr_due |= ovr;
            if display {
                self.set_collision(col);
            }
            self.render_line(l as usize, &spr);
        } else if display {
            // Sprites wrapped into the borders still collide (but never overflow).
            let (_, col) = self.eval_sprites(self.v_counter(), &mut spr, false);
            self.set_collision(col);
        }
    }

    fn set_collision(&mut self, x: Option<usize>) {
        if let Some(x) = x {
            self.col_pos = (COL_DOT + x as u32) * DOT;
        }
    }

    /// The sprites on line `y`: the first eight in the table (first-listed on top) drawn into
    /// `spr` as sprite colours (16-31, 0 = none). Returns (overflow, the first collision's x).
    fn eval_sprites(&self, y: u8, spr: &mut [u8; WIDTH], active: bool) -> (bool, Option<usize>) {
        let h = self.height();
        let tall = self.regs[1] & 0x02 != 0;
        let zoom = self.regs[1] & 0x01 != 0;
        let sh = if tall { 16 } else { 8 } * if zoom { 2 } else { 1 };
        let sat = ((self.regs[5] as usize) & 0x7E) << 7;
        let mut shown = 0;
        let mut overflow = false;
        let mut col: Option<usize> = None;
        for i in 0..64 {
            let sy = self.vram[sat + i];
            if h == 192 && sy == 0xD0 {
                break;
            }
            let dy = y.wrapping_sub(sy.wrapping_add(1)) as usize;
            if dy >= sh {
                continue;
            }
            if shown == 8 {
                overflow = active;
                break;
            }
            let hzoom = zoom && (self.chip != Chip::Sms1 || shown < 4);
            shown += 1;
            let mut sx = self.vram[sat + 0x80 + i * 2] as i32;
            if self.regs[0] & 0x08 != 0 {
                sx -= 8;
            }
            let mut n = self.vram[sat + 0x81 + i * 2] as usize;
            if self.regs[6] & 0x04 != 0 {
                n |= 0x100;
            }
            let line = if zoom { dy / 2 } else { dy };
            if tall {
                n &= !1;
            }
            let a = (n * 32 + line * 4) & 0x3FFF;
            let planes = [self.vram[a], self.vram[(a + 1) & 0x3FFF], self.vram[(a + 2) & 0x3FFF], self.vram[(a + 3) & 0x3FFF]];
            let w = if hzoom { 16 } else { 8 };
            for px in 0..w {
                let x = sx + px;
                if !(0..WIDTH as i32).contains(&x) {
                    continue;
                }
                let bit = 7 - if hzoom { px / 2 } else { px } as u32;
                let c = ((planes[0] >> bit) & 1)
                    | ((planes[1] >> bit) & 1) << 1
                    | ((planes[2] >> bit) & 1) << 2
                    | ((planes[3] >> bit) & 1) << 3;
                if c == 0 {
                    continue;
                }
                let x = x as usize;
                if spr[x] != 0 {
                    col = Some(col.map_or(x, |c| c.min(x)));
                } else {
                    spr[x] = 16 + c;
                }
            }
        }
        (overflow, col)
    }

    // --- rendering ------------------------------------------------------------------------------

    /// CRAM entry `i` (0-31) as 0x00RRGGBB.
    pub fn color(&self, i: usize) -> u32 {
        if self.chip == Chip::Gg {
            let lo = self.cram[i * 2];
            let hi = self.cram[i * 2 + 1];
            let r = (lo & 0x0F) as u32 * 17;
            let g = (lo >> 4) as u32 * 17;
            let b = (hi & 0x0F) as u32 * 17;
            (r << 16) | (g << 8) | b
        } else {
            let c = self.cram[i];
            let r = (c & 3) as u32 * 85;
            let g = ((c >> 2) & 3) as u32 * 85;
            let b = ((c >> 4) & 3) as u32 * 85;
            (r << 16) | (g << 8) | b
        }
    }

    fn render_line(&mut self, y: usize, spr: &[u8; WIDTH]) {
        let backdrop = self.color(16 + (self.regs[7] & 0x0F) as usize);
        let row = &mut [0u32; WIDTH];
        if self.regs[1] & 0x40 == 0 || !self.mode4() {
            row.fill(backdrop);
            self.fb[y * WIDTH..(y + 1) * WIDTH].copy_from_slice(row);
            return;
        }
        // Background: colour index (0-31) and priority per pixel.
        let mut bg = [0u8; WIDTH];
        let mut prio = [false; WIDTH];
        let h = self.height();
        let hscroll = if self.regs[0] & 0x40 != 0 && y < 16 { 0 } else { self.regs[8] };
        let fine = (hscroll & 7) as usize;
        let nt = if h == 192 { ((self.regs[2] as usize) & 0x0E) << 10 } else { (((self.regs[2] as usize) & 0x0C) << 10) | 0x0700 };
        let wrap = if h == 192 { 224 } else { 256 };
        for x in 0..WIDTH {
            let lock_v = self.regs[0] & 0x80 != 0 && x >= 24 * 8 + fine;
            let vs = if lock_v { 0 } else { self.vscroll as usize };
            let ry = (y + vs) % wrap;
            let mut trow = ry >> 3;
            // The 315-5124 ANDs register 2's bit 0 into the row's bit 4 (MacDonald, register 2).
            if self.chip == Chip::Sms1 && h == 192 && self.regs[2] & 1 == 0 {
                trow &= !0x10;
            }
            let bx = (x as u8).wrapping_sub(hscroll) as usize;
            let col = bx >> 3;
            let e = nt + (trow * 32 + col) * 2;
            let entry = u16::from_le_bytes([self.vram[e & 0x3FFF], self.vram[(e + 1) & 0x3FFF]]);
            let pat = (entry & 0x1FF) as usize;
            let py = if entry & 0x400 != 0 { 7 - (ry & 7) } else { ry & 7 };
            let bit = if entry & 0x200 != 0 { bx & 7 } else { 7 - (bx & 7) };
            let a = pat * 32 + py * 4;
            let c = ((self.vram[a] >> bit) & 1)
                | ((self.vram[a + 1] >> bit) & 1) << 1
                | ((self.vram[a + 2] >> bit) & 1) << 2
                | ((self.vram[a + 3] >> bit) & 1) << 3;
            bg[x] = c | if entry & 0x800 != 0 { 16 } else { 0 };
            prio[x] = entry & 0x1000 != 0 && c != 0;
        }
        for x in 0..WIDTH {
            let i = if spr[x] != 0 && !prio[x] { spr[x] } else { bg[x] };
            row[x] = self.color(i as usize);
        }
        if self.regs[0] & 0x20 != 0 {
            row[..8].fill(backdrop);
        }
        self.fb[y * WIDTH..(y + 1) * WIDTH].copy_from_slice(row);
    }
}
