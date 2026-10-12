# Compatibility

Every test and title checked, with its result. Each failure states its cause. Goldens live in
`tests/golden.toml` (test ROMs) and `tests/compat.toml` (titles, with xxh3 frame checkpoints); a
golden is pinned only after its PNG has been reviewed.

**Summary (2026-10-12, M0):** the Z80 passes every SingleStepTests case and both exercisers.
All eight exit titles load (sha1, header, system) and run; Mode 4 already draws most of them
(not yet checked against anything: the VDP is M2). Micro Machines needs the Codemasters mapper
(M5) and shows a blank screen.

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

## Own test ROMs

| ROM | Result | Notes |
|---|---|---|
| `hello.sms` (app golden) | PASS | reaches MainLoop (0070h) on HALT with one frame interrupt a frame (`own_roms.rs`); Init's byte-at-a-time VRAM clear takes about 11 frames. Golden review at M2 |

## Titles

sha1-checked against `CHERRY_ROMS/<system>/MANIFEST`; product and region codes pinned in
`tests/compat.toml`. Shots are pinned from M2.

| Title | System | Header | M0 (600 frames, no input) |
|---|---|---|---|
| Alex Kidd in Miracle World (Rev 1) | SMS | 5067 v1, region 4 | attract demo running |
| Sonic The Hedgehog | SMS | 7076, region 4 | runs |
| Phantasy Star (Rev A) | SMS | 9500 v3, region 4 | title screen (START / CONTINUE) |
| Wonder Boy III: The Dragon's Trap | SMS | 7026, region 4 | runs |
| Micro Machines (Europe) | SMS | product 0, region 4 | blank: Codemasters mapper (M5) |
| Sonic The Hedgehog (Japan, USA) | GG | 2408, region 6 | title screen |
| Columns (Rev 2) | GG | 2201, region 6 | title screen |
| Shining Force: The Sword of Hajya | GG | 2524, region 7 | intro text |
