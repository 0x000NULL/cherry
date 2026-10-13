# Compatibility

Every test and title checked, with its result. Each failure states its cause. Goldens live in
`tests/golden.toml` (test ROMs) and `tests/compat.toml` (titles, with xxh3 frame checkpoints); a
golden is pinned only after its PNG has been reviewed.

**Shipped as v1.0.0 (2026-10-13).** **Summary (M8):** the Z80 passes every SingleStepTests case and both exercisers.
FluBBa's SMS VDP Test passes 55 of 55 in NTSC and in PAL; enik2's Game Gear build passes 55 of 55
on Cherry's Game Gear (the 2-ASIC model; the 1-ASIC Game Gear is not emulated: "Game Gear VDP
Test"). Cherry's own vdptest.sms passes 7 of 7, psgtest.sms plays 440 Hz. All eight exit titles
reach their reviewed in-play checkpoints ("Titles"), play on from power-on with a scripted pad
("Per title (M8)") and run far above full speed ("Speed (M8)"). Not emulated: the SG-1000 and the
TMS9918 legacy modes, the Korean mappers, the 1-ASIC Game Gear ("Known differences").

## Z80

| Suite | Result | Notes |
|---|---|---|
| SingleStepTests/z80 v1 @ ebe1875 | 1,604,000 / 1,604,000 | all 1604 files, all 1000 cases each: every register, WZ, Q, P, EI, IFFs, IM, RAM, I/O writes and the T-state count |
| zexdoc | 67 / 67 OK | 5,764,169,746 instructions, CP/M shim |
| zexall | 67 / 67 OK | undocumented flags included |

**Documented exclusions:** the SST cases' per-T-state bus pins (`cycles`: address, data, and the
r/w/m/i strobes) are not compared; only their count is. Cherry ticks the bus once per bus cycle,
with the access at a fixed T-state in it (`cpu/z80/mod.rs`): an opcode fetch at T3 of 4, memory
reads and writes at T3 of 3, I/O at T4 of 4. SST does not cover interrupt acceptance; the unit
tests in `cpu/z80/tests.rs` do (IM 1 after the EI delay and HALT: 13 T; NMI: 11 T, IFF2 kept).

IM 0 executes only RST opcodes from the bus (all the SMS and GG drive, FFh = RST 38h).

## Region

Japan or export is decided in this order: the settings override (frontend, M3), then the file
name's tags (No-Intro / RomM style: a parenthesised list naming only Japan, as `(Japan)`, `(JP)`
or `(J)`, means Japan; `(Japan, USA)` does not decide), then the header's region code (3/5 Japan,
4/6/7 export), else export. Many Japanese SMS carts carry export headers: Phantasy Star (Japan)
says region 4.

## TV system (M7)

A Master System runs NTSC (262 lines, 59.92 Hz) or PAL (313 lines, 49.70 Hz; the V counter's PAL
jumps, the PAL CPU clock 3.546893 MHz). Decided in this order: the frontend's setting (Settings ›
System › TV system: NTSC or PAL), else **Auto**: PAL when every region tag in the file name is a
PAL region (Europe, Australia, the European countries: `(Europe)`), NTSC otherwise: a name with
USA, Japan, World, Korea or **Brazil** (PAL-M is 60 Hz, NTSC timing) in it, or no tag at all
(cherry-core `cart::pal_from_name`; the rule since 2026-10-12). A Game Gear is always
NTSC (its LCD runs at 60 Hz everywhere). compat.rs, `cherry-test` (`--tv ntsc|pal` overrides) and
the frontend follow the same rule, so **Micro Machines (Europe) runs PAL**, as it shipped. The
pause panel says `· PAL`. FluBBa's SMS VDP Test passes 55 / 55 in PAL too (vdp_test.rs runs it
both ways; "VCounter values" finds PAL). cherry-ffi stays NTSC in v1.0 (docs/ffi-v1.3.md).

## Boot state

No BIOS: `Sms::new` sets what the BIOS would leave. Documented: port 3E = ABh (SMS; "a SMS with
the snail maze BIOS" and "a SMS 2 with Alex Kidd") or A8h (GG; "a Majesco Game Gear"), copied to
C000h (MacDonald, hardware notes 6.); mapper FFFC-FFFF = 00 00 01 02 (the 315-5235's power-up
state, SMS Power! "Mappers"). Cherry's choices, where nothing documents the value: SP = DFF0h,
IM 1, DI, the other Z80 registers 0; VDP registers 36 80 FF FF FF FF FB 00 00 00 FF (Mode 4,
display off, the usual table addresses); RAM otherwise 0. A cart that relies on other BIOS
leftovers gets a note here.

The SMS boots on the 315-5246 (SMS 2) VDP: extended heights on, no 315-5124 quirks. The
315-5124 (`Chip::Sms1`) is modelled for Japanese/Mark III use (a settings choice from M3).

## SMS VDP Test (FluBBa, v1.31)

`cherry-test/tests/vdp_test.rs` runs its "SMS VDP Test" (scripted: B1 at the menu, then a button
per page) and reads each check's result byte from RAM (C900h + n - 1). **55 / 55 pass** since M7
(2026-10-12); `KNOWN_FAILING` is empty. The result bytes are preset to EEh before the run, so a
check that never ran cannot pass: until 2026-10-12 the script stopped before the sprite page ran
and zeroed RAM read as 20 / 20 there.

| Page | Result |
|---|---|
| data (1-19) | 19 / 19 |
| misc (21-36) | 16 / 16 |
| sprites (41-60) | 20 / 20 |

The five that failed until M7 (32 Frame IRQ HCount, 34 Line IRQ HCount, 35 VINT flag HCount, 52
Spr col correct HC, 60 Spr ovr correct HC) all measure to the CPU cycle: each syncs to the line by
latching the H counter through TH in a 229-cycle loop (drifting a cycle a line until the latch
reads F1h or F2h), then either reads the status register a fixed number of cycles later (35, 52,
60: the flag must be clear at one cycle and set at the next) or HALTs and latches the H counter
again right after the interrupt (32, 34: 82h / 84h / 7Fh-80h after a frame IRQ, 88h / 8Ah /
85h-86h after a line IRQ, depending on the sync phase, which moves the wake-up across a HALT NOP).
They need the model below.

## VDP timing (M7)

The VDP runs on its own clock against the Z80's, at half a master clock's resolution (`vdp::SUB`:
a CPU cycle is 30 units, a dot 20, an H count 40), behind the CPU: every I/O access first runs it
to the access's sampling point (`Bus::run_vdp`), so a read or a TH latch sees the H counter, the
V counter and the status flags as they are at that moment, not at the access's whole cycle.

What comes from documentation (FluBBa's readme and its HCounterValues table, measured on an SMS;
Zilog's Z80 manual for the I/O and interrupt cycles):
- the H counter: 00h-93h then E9h-FFh, a count every two dots, 342 dots a line;
- the V counter steps at H count F4h; the IRQs are raised at F3h; the INT and OVR flags are set at
  F5h; a sprite collision is seen at its pixel (X 83h at H count 47h);
- the Z80's I/O cycle is T1 T2 Tw T3 (data read at T3's falling edge) and it samples /INT at the
  rising edge of an instruction's last T-state, including each NOP of a HALT.

What was **fitted** to the test's 55 checks (the dots within a count and the sampling points are
not documented; `cherry-core` `vdp.rs` and `bus.rs` constants; the search ran every combination of
the free parameters through the test and kept the sets passing all 55, then preferred the one
closest to the Z80's documented points):

| Parameter | Value |
|---|---|
| V counter step | F4h's second dot (Cherry's line start) |
| frame IRQ | F3h's second dot, 2 dots before the step |
| line IRQ | a dot later: F4h's first |
| INT / OVR flags | F5h's first dot |
| an IN sees the VDP | at T3's rising edge, half a T before the Z80 latches the data |
| an OUT takes effect (TH latch, VDP writes) | at Tw's falling edge, half a T before an IN's point |
| the IRQ reaches the Z80 | 2 T after it is raised: an instruction must end 3 T after the IRQ to see it (1 T for the Z80's sampling edge) |
| the VDP's phase | 3 master clocks into a CPU cycle (4 passes too) |
| X scroll latched (for the next line) | F3h's first dot: FluBBa's readme, "between ZClock -18 and -17" (sourced, not fitted: no SMS check measures it) |

The search (V counter dot, each IRQ's dot from F3h's first to F5h's second, the flags' dot, the IN
and OUT points from T1 to T3's falling edge, the IRQ delay from 0 to 2 T, the phase) found several
sets passing all 55; every one has the OUT half a T before the IN, and none has an IRQ delay under
1 T: with the documented sampling edge alone, 32 or 34 wake a HALT NOP (4 T) early. The others
move the IRQs a dot or two later with a shorter delay (for example the frame IRQ at F4h's first
dot, the line IRQ at the step, 1 T); nothing in the test separates a later IRQ from a slower /INT.
Cherry keeps the set with the IRQs nearest F3h, where FluBBa's readme puts them. Speed cost: about
11% of the core's (Sonic, 42.6x to 37.8x full speed on the workstation).

**The Game Gear** (2-ASIC; `vdp::Timing::GG`). Sourced from enik2's measurements (his readme in
the diff): the V counter changes on F6h's second dot, the INT and OVR flags at the same moment, a
collision at X 83h is seen at H count 49h (two counts later than on an SMS), the X scroll is
latched between F4h and F5h. Fitted, by the same search against his checks: the step itself on
F6h's second dot with the flags there (dot 323), the V counter's visible change a dot after it
(a dot later than his readme's figure: check 25 passes only so, with the IN's sampling point),
the frame IRQ on F5h's first dot and the line IRQ a dot later (the test passes with the frame IRQ
anywhere on dots 318-321 and the line IRQ on 319-323: the middles are kept; his readme leaves the
GG's IRQ H counts unregistered), the collision at dot 35 + x after the step (the only value
passing 52), the X scroll latched on F5h's first dot (the only one keeping the column straight),
the phase 0. The CPU's sampling points are the Master System's: it is the same Z80.

## Game Gear VDP Test (enik2's build of FluBBa's, 2019-07-20)

`cherry-test/tests/gg_vdp_test.rs` runs its menu's "GG 2 ASIC VDP SMS Mode Test" on Cherry's Game
Gear (the cart forced to a GG; `tests/inputs/flubba-vdptest-gg2.toml`, starting at frame 220: this
build's menu appears at about 170), reads the same 55 result bytes as vdp_test.rs, and checks its
last page, "Testing X-Scroll latchtime / Column should be straight", by finding the column's
left edge on every line (register 8 is written at H count F4h and F5h on each line; the column
stays straight only with the latch between them). **55 / 55 pass, the column is straight**;
`KNOWN_FAILING` is empty.

Cherry's Game Gear is the original **2-ASIC** model. The menu's "GG 1 ASIC" entry (the later
single-chip Game Gear, whose V counter changes a dot earlier and whose IRQs come at other H counts)
fails 25, 32 and 34 on it: that model is not emulated.

Before M7 the six GG-specific checks (25 VCounter chg time, 32 Frame IRQ HCount, 34 Line IRQ
HCount, 35 VINT flag HCount, 52 Spr col correct HC, 60 Spr ovr correct HC) failed: the Game Gear
ran the Master System's timing. No Game Gear title checkpoint moved with the change.

## Own test ROMs

| ROM | Result | Notes |
|---|---|---|
| `hello.sms` (app golden) | PASS | reaches MainLoop (0070h) on HALT with one frame interrupt a frame (`own_roms.rs`); Init's byte-at-a-time VRAM clear takes about 11 frames. Golden review at M2 |
| `vdptest.sms` (VDP) | 7 / 7 | self-checking (`own_roms.rs` reads its results at C100h): V counter steps over a frame (+1, DAh to D5h, 262 steps), the frame IRQ at V count C1h, the line IRQ (register 10 = 31) at 1Fh 3Fh 5Fh 7Fh 9Fh BFh and no more, OVR with 9 sprites on a line and not 8, COL with overlapping sprites and not side by side. Its report screen shows the scroll locks (top two rows unshifted, right eight columns unscrolled); golden review at M2 |
| `psgtest.sms` (PSG) | PASS | tone 0 at 0FEh, full volume (`audio.rs`): 440.4 Hz ±3 at the full-volume level (a quarter of full scale), both sides alike, and exactly the emulated time's worth of 44.1 kHz samples |

## Sound (M4)

The SN76489 runs at the CPU clock / 16, stepped with the bus clock; its output is box-filtered
to 44.1 kHz and DC-blocked (the chip's output is unipolar). Psg unit tests cover the latch and
data bytes (a data byte after a volume or noise latch is honoured), tone toggling, tone values 0
and 1 held high (sample playback relies on it), the white-noise taps, the GG stereo port (06h,
GG only; the SMS 2 ignores it) and the sample count. Spectrograms of Sonic (SMS and GG) and
Phantasy Star show clean harmonic notes, rests and the SEGA jingle.

## The picture (TV view)

The desktop window and cherry-ffi show a Master System frame as a TV does: always 256 x 224, a
192-line game centred between 16-line bands of the border colour (the backdrop, CRAM 16 + register
7), a 224-line game (Micro Machines) filling it, the unused 240-line mode cropped to its middle 224
(decided 2026-10-12; docs/ffi-v1.3.md "The picture"). The bands take the
backdrop as it stands at the end of the frame: a game that changes it mid-frame shows that colour
in both. The test hashes (golden.toml, compat.toml, `--dump`) and the slot thumbnails stay on the
VDP's own lines; `cherry-test --screen` writes the TV picture.

## YM2413

The FM unit is present on a Japan-region Master System (the cart's name or header, or the Region
setting). Phantasy Star (Japan) finds it through port F2h, switches to FM (F2h = 01h, the PSG
off) and plays ROM instruments in rhythm mode (audio.rs checks it; an export machine has no unit).
`opll/` unit tests: the log-sine / exponent path reproduces andete's measured peaks for all 16
volumes and for envelope levels 0-127 exactly; A (F-number 288, block 4) plays at 437 Hz (the
manual's 440 at 3.6 MHz); rate 32 decays in the manual's 64 samples a step; key-on damps, then
attacks; the 19h-1Fh / 29h-2Fh / 39h-3Fh aliases; the rhythm keys.

Where each value comes from:

| Part | Value | Source |
|---|---|---|
| Phase | 19-bit counter, step `((2 fnum + pm) x MUL2 << block) >> 2` | andete 2015-03-16 (measured repeat lengths and periods; `pm` 0) |
| Sine, exponent | 1024 steps, quarter-wave log-sine and 2^x tables, output +-255 (carrier), +-2047 (modulator) | andete 2015-03-11, 2015-04-09, 2015-12-03 (the 4-bit vs 1-bit drop) |
| Envelope | 128 levels, 0.375 dB; level x 16 in the log domain | andete 2015-03-20 (counted levels), 2015-04-09 |
| Rates | `4 R + Rks`, R = 0 stays; shift `13 - rate / 4`; rates 60-63: decay 2 a sample, attack instant | Yamaha Table III-2, III-7; andete 2015-03-20/27 (table regenerated from the measured structure) |
| Step patterns | 4/8 `01010101` (measured), 5/8 `01011101`, 6/8 `01110111`, 7/8 `01111111` | andete 2015-03-27 (segment patterns: 3 long 2 short, 1 long 2 short, 6 short 1 long), 2016-02-10 (4/8 starts on 0; 5 OR 6 = 7; 4 is in all) |
| Rates 52-59 | 52-55: the patterns every sample; 56-59: 1 a sample plus 0/2/4/6 of 8 | **Cherry's**: andete measured 52-59 not following the plain rule but the corrected tables were in code |
| Attack | 127 95 71 53 39 28 20 13 9 5 1 0, interpolated between | andete 2015-03-27 (measured); the fit is Cherry's |
| Damp | rate 12 (x4 + Rks) until level 120, then phase 0 and attack | Yamaha's diagram (DP 10 ms); andete 2015-12-03/31 ("closer to -45 dB"); the end level is **Cherry's** |
| Release | carrier only; SUS: 5, sustained: RR, percussive: 7 | Yamaha (SUS = RR 5; RR' 310 ms = rate 28; RS 1.2 s = rate 20); andete 2015-12-31 (modulator never releases) |
| Sustain | decay stops when level >> 3 == SL (equality) | andete 2015-12-24/31 |
| KSL | Table III-5 in 0.375 dB steps; bits 10 = half, 01 = table, 11 = double | Yamaha (andete 2015-12-16 confirmed the levels) |
| AM | 14-level triangle, 64 samples a step, 210 steps (3.7 Hz), level x 16 | andete 2015-11-28 (measured durations, depth 4.8 dB) |
| Vibrato | `f = fnum >> 6`: 0, f/2, f, f/2, 0, -f/2, -f, -f/2, 1024 samples a step, added to 2 fnum | andete 2015-12-01 (measured row 0 +3 +7 +3 0 -3 -7 -3, ~14 cents); the halving into `2 fnum` is Cherry's to give 14 cents |
| Modulation | carrier phase + 2 x the modulator's previous output | andete 2015-12-03 (x16 on the +-255 scale; one sample apart) |
| Feedback | `(out[n-1] + out[n-2]) >> (8 - FB)` | andete 2015-12-12 (sum of the last two); Yamaha Table III-6 (FB 7 = 4 pi) for the shift |
| Rhythm | slots, patches, volumes in 36h-38h, outputs doubled | Yamaha III-1-7, III-9, Figure III-3 (c); the ROM dump |
| Rhythm voices | HH: the square of (HH phase bit 18 XOR TC phase bit 18) XOR noise; TC: that square; SD: its own sine, sign flipped by noise; TOM: a plain sine; noise: 23-bit LFSR (taps 23, 18) | **Cherry's design** (the measurement page was code-heavy and skipped); to be judged on the listening pass |
| Mix | FM voice x 48 into the PSG's mixer (about 2 dB under a full PSG channel) | **Cherry's**, tuned by ear |

Listening pass (2026-10-12, M4 accepted): "All of the audio files sounded good": Sonic
(SMS), Phantasy Star US (PSG) and JP (FM) over the same scenes. The designed rhythm voices and
the FM / PSG level stay as they are.

Not emulated: the test register (0Fh), write timing (the 12 / 84 clock waits), the +0 / -0 DAC
levels, the DAC's non-linearity.

## Titles

sha1-checked against `CHERRY_ROMS/<system>/MANIFEST`; product and region codes pinned in
`tests/compat.toml`. Pinned title screens (M2, reviewed): Alex Kidd frame 480, Sonic (SMS) 240,
Sonic (GG) 480 (the GG window).

M5 (scripted, `tests/inputs`; hashes pinned after review of a82cb10): every
exit title in play. Sonic (SMS) frame 1400, Green Hill act 1 with three lives (`sonic-sms-play.toml`); Wonder
Boy III frame 1800, NEW GAME and the opening castle (`wonder-boy-iii-play.toml`; its password
screen is reached through CONTINUE); Micro Machines frame 3000, the Powerboats qualifying race
(`micro-machines-race.toml`: the Codemasters mapper, found by its 7FE0h header; the game runs in
the 224-line mode); Sonic (GG) frame 2100, Green Hill with 10 rings (`sonic-gg-play.toml`, after
the frame-480 title shot); Columns frame 1800, a game under way (`columns-play.toml`).
Not checkpointed: Shining Force (it boots to its intro; the Game Gear exit pick is
Columns *or* Shining Force) and Wonder Boy III's password (the US version has no battery save;
entering a password from a real run is on the optional hand-play list). Korean (MSX-style)
mappers are not implemented: v1.0 calls for them only if an exit title needs one, and none
does.

M3 (scripted, `tests/inputs`; hashes pinned after review of 8b2f999):
- **Alex Kidd** plays: button 1 at the title, then walking right, jumping and punching through
  level 1 (`alex-kidd-play.toml`, frame 1300). `cherry --bench 3600`: about 3,000 fps (50× full
  speed), p99 0.39 ms a frame; the window runs paced at 60 fps.
- **Phantasy Star** saves, powers off and Continues: START, the opening, the field menu's SAVE
  in Camineet (button 2 confirms), game 1, YES, the name "A", END (`phantasy-star-save.toml`,
  frame 4200); then a fresh power-on with only that run's battery RAM, CONTINUE, YES, game 1
  (`phantasy-star-continue.toml`): "CONTINUING GAME 1." and Alis in Camineet where she saved
  (frame 1300). The same input without the battery RAM must end elsewhere (compat.rs checks it).

| Title | System | Header | M0 (600 frames, no input) |
|---|---|---|---|
| Alex Kidd in Miracle World (Rev 1) | SMS | 5067 v1, region 4 | attract demo running |
| Sonic The Hedgehog | SMS | 7076, region 4 | runs |
| Phantasy Star (Rev A) | SMS | 9500 v3, region 4 | title screen (START / CONTINUE) |
| Phantasy Star (Japan), the M4 FM title | SMS | 9500 v0, region 4 (says export; the file name's "(JP)" makes it Japan) | runs |
| Wonder Boy III: The Dragon's Trap | SMS | 7026, region 4 | runs |
| Micro Machines (Europe) | SMS | product 0, region 4 | blank: Codemasters mapper (M5; runs since). M7 timing re-pin (reviewed): frame 3000 4b9b69495e843c1d (NTSC), the same scene and boat, only the AI race order differs with the VDP timing model. Runs PAL since M7 ("TV system"): frame 3000 a7b3fa538bbdc7f4 (reviewed), the same qualifying race |
| Sonic The Hedgehog (Japan, USA) | GG | 2408, region 6 | title screen |
| Columns (Rev 2) | GG | 2201, region 6 | title screen |
| Shining Force: The Sword of Hajya | GG | 2524, region 7 | intro text |

### Per title (M8)

Each title was played from power-on with a generic scripted pad for 5400 frames (90 s;
`cherry-test <cart> --frames 5400 --input tests/inputs/m8-play.toml --shots 1800,3600`, the Game
Gear titles with `m8-play-gg.toml`, which adds START early) and the shots reviewed
(tools/review/m8, gitignored), on top of the scripted checkpoints above. No title has a per-game
hack. The machine each runs as comes from its file name and header (COMPAT "Region", "TV
system").

| Title | Runs as | Plays (checkpoints and the M8 run) | Leans on | Open |
|---|---|---|---|---|
| Alex Kidd in Miracle World | SMS, export, NTSC | level 1: walking, jumping, punching (checkpoint @1300); the generic pad stalls against a wall | scrolling, sprites | none known |
| Sonic The Hedgehog (SMS) | SMS, export, NTSC | Green Hill act 1 (@1400); the M8 run loses its lives, GAME OVER, and plays again from the title | the line interrupt (the status bar), scrolling with the locks | none known |
| Phantasy Star (Rev A) | SMS, export, NTSC | the field menu's SAVE, a power cycle and CONTINUE (compat.rs, battery RAM); the M8 run walks the town, opens the menus, names a save, passes through scene fades | battery RAM, the 4 Mbit Sega mapper | the 3D dungeons are not reached by any script: hand-play |
| Phantasy Star (Japan) | SMS, **Japan** (by the name), NTSC, **FM** | Camineet with the YM2413 music (audio.rs; the listening pass, M4) | the FM unit, the region from the file name (its header says export) | none known |
| Wonder Boy III: The Dragon's Trap | SMS, export, NTSC | NEW GAME and the opening castle (@1800); the M8 run enters the password screen through CONTINUE | scrolling, sprites; passwords (no battery on the US version) | entering a real password: hand-play (optional) |
| Micro Machines | SMS, export, **PAL** (by the name) | the Powerboats qualifying race (@3000, PAL); the generic pad stops at the character select | the Codemasters mapper, the 224-line mode | speed and music tempo at 50 Hz: hand-play |
| Sonic The Hedgehog (GG) | Game Gear | Green Hill act 1 (@2100); the M8 run plays on through the act, losing lives | the GG window, the GG's own VDP timing | none known |
| Columns | Game Gear | a game under way (@1800); the M8 run starts a game, which the generic pad's START then pauses | the GG's 12-bit colour | none known |
| Shining Force: The Sword of Hajya | Game Gear | not an exit checkpoint (the Game Gear exit pick is Columns); the M8 run plays the intro and walks the first town | the GG window, larger ROM | none known |

## Speed (M8)

`scripts/bench-m8.sh ROMS` builds `--profile dist` and runs `cherry --bench` on each exit title,
best of two runs, from power-on to its compat checkpoint frame with its compat input script,
checking the frame hash (the reviewed checkpoint's) on every run. Gate: p99 <= 16.7 ms and fps >=
the machine's own rate (59.92, or 49.70 for Micro Machines in PAL). On the Windows workstation
(2026-10-12, 916559e) all eight pass. **The M8 gate passed on Apple Silicon (A18 Pro, 2026-10-12,
370c640):** 8 of 8, best of two under dist, every hash matching; p99 0.62-0.77 ms (Micro Machines
in PAL 0.77 ms), 1580-2038 fps, the worst frame of any run 1.21 ms (on the
Mac). The development PC's numbers:

| Title | Frame | Hash | fps (best) | p99 |
|---|---|---|---|---|
| Alex Kidd in Miracle World | 1300 | a79343c3682dc719 | 2145 | 0.58 ms |
| Sonic The Hedgehog (SMS) | 1400 | 0bf7a7ae38b23297 | 2054 | 0.61 ms |
| Phantasy Star | 4200 | 354661437ce405e9 | 2146 | 0.58 ms |
| Phantasy Star (Japan), FM | 3000 | a394995a4cfc8312 | 1770 | 0.68 ms |
| Wonder Boy III | 1800 | 9056c03820b868a5 | 2155 | 0.56 ms |
| Micro Machines (PAL) | 3000 | a7b3fa538bbdc7f4 | 1763 | 0.84 ms |
| Sonic The Hedgehog (GG) | 2100 | 3e7e0a597cf7b7ab | 2031 | 0.61 ms |
| Columns | 1800 | 735759c9cfba5d01 | 2158 | 0.52 ms |

Phantasy Star (Japan)'s run ends on the same picture as Phantasy Star's CONTINUE shot (Alis in
Camineet, no text on screen): the same hash.

## Known differences

What Cherry does not do, with the cause. None of these shows in the exit titles.

| Area | Cherry | Cause |
|---|---|---|
| SG-1000, TMS9918 legacy modes (Graphics I / II, Text, Multicolor, TMS sprites) | not emulated: `.sg` / `.sc` carts load and run as a Master System cart, with a blank picture in a legacy mode | after v1.0 (2026-10-12): no SG-1000 carts in the test library, and the modes are new renderer work. A Master System game that switches to a legacy mode shows nothing in it |
| Korean (MSX-style) and other mappers | the Sega and Codemasters mappers only | no exit title needs one ("Titles") |
| The 1-ASIC Game Gear | Cherry's Game Gear is the 2-ASIC model | "Game Gear VDP Test": its own timing differs a dot or so |
| The HALT wake-up | 2 T between the VDP's IRQ and the Z80 beyond the documented sampling edge | fitted ("VDP timing"); a later source may move it into the IRQ's position instead |
| The apps (cherry-ffi) run every cart NTSC | Micro Machines plays at 60 Hz in the apps, 50 Hz on the desktop | v1.0's choice (docs/ffi-v1.3.md "PAL") |

