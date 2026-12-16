# Sources

Cherry is written from documentation, datasheets and test-ROM sources only. It never copies
emulator source, and it never uses a Sega BIOS: carts boot straight in with the documented
post-BIOS state, and no frontend or test ever asks the player for a BIOS file.

Most of the code is written by an AI coding agent. The lists below are the rules it worked
under: what it could open and what it could not. They cover what was read while the code was
written. What a model saw in training can't be checked the same way.

This file records every source Cherry uses, every third-party crate and its licence, and every
known exposure to emulator source.

## Off-limits

No source, no commit diffs, no issue threads that quote code, for:
- Emulicious, MEKA, Gearsystem, Genesis Plus GX, SMS Plus, Kega Fusion;
- ares, Mednafen, MAME's sms/sg1000 drivers, BizHawk's cores;
- any other SMS/GG emulator;
- any YM2413 emulator source (emu2413, Nuked-OPLL, ymfm).

When a search result lands inside one of those repositories (a test ROM vendored there, say), the
file is not opened; the test ROM is fetched from its own source instead.

## Allowed sources

| Source | Used for |
|---|---|
| Zilog, *Z80 CPU User Manual* (UM0080) | the instruction set, T-states per M-cycle, interrupt modes, NMI, HALT |
| Sean Young, *The Undocumented Z80 Documented* v0.91 | undocumented opcodes and flags (bits 5/3, DAA, block instructions' flags), IM 0/1/2 timing, the LD A,I/R parity bug, DDCB register copies, R |
| SingleStepTests/z80 (MIT) @ ebe1875 (`scripts/sst-pin.txt`) | expected per-instruction results: registers, WZ (MEMPTR), Q, P, T-state counts. Generated data (from a translation of ares' Z80 core, per its README); Cherry reads the JSON test files and README only, never that emulator's code. Where the data shows a behaviour the manuals do not describe (WZ in every instruction, Q and SCF/CCF, the repeat block instructions' PC-derived bits 5/3 and I/O P/H quirks, a DD/FD prefix zeroing Q), the data is the source |
| zexdoc / zexall (Frank D. Cringle, GPL-2.0), from agn453/ZEXALL @ 8f71d41 (a repository holding only the exercisers and their sources) | the CPU exerciser binaries, run through Cherry's own CP/M shim (`cherry-test/src/cpm.rs`). Not linked into Cherry, not redistributed |
| WLA-DX v10.7 (GPL-2.0-or-later) @ 91c52b1 (`scripts/wla-dx-pin.txt`) | the assembler for Cherry's own test ROMs (a build tool only; its output is not covered by its licence) |
| Charles MacDonald, *Sega Master System VDP documentation* (msvdp-20021112.txt) | the VDP (`vdp.rs`): ports, command word, read buffer, status flags, CRAM and the GG latch, modes and extended heights, registers, scrolling and locks, sprites (parsing, overflow, collision, zoom), V counter tables, H counter, both interrupts. Credited in README as the document asks |
| Charles MacDonald, *SMS/GG hardware notes* (smstech-20021112.txt) | the memory map, the SMS 2 / GG port maps, ports 3E/3F/DC/DD and the GG's 00-06, region detection through TH, IM 0/2 bus values, port 3E values the BIOS leaves, the C000h copy, the GG stereo port |
| FluBBa's *SMS VDP Test* v1.31 (smspower.org/Homebrew/SMSVDPTest-SMS, 2009-11-04; **no licence stated; fetched from its author's host, never redistributed**; SHA-256 pinned in scripts/fetch-tests) | a test ROM run by cherry-test/tests/vdp_test.rs; its readme's measured timing points (V counter step at H count F4h, IRQs at F3h, INT and OVR flags at F5h, the H counter's sequence) and its asm source (read to learn what each check measures and where results are stored) |
| enik2's Game Gear build of FluBBa's SMS VDP Test (SMS Power! forums, posts 107037 and 107039, 2019-07-20: `VDPTEST_GG.zip`, the compiled ROM, and `SMSVDPTest-SMS-1.31-GG_Tests.diff`, the patch to FluBBa's source; **no licence stated; fetched from its author's post, never redistributed**; SHA-256 pinned in scripts/fetch-tests) | a test ROM run by cherry-test/tests/gg_vdp_test.rs; the diff's readme part (his measurements on a 2-ASIC and a 1-ASIC Game Gear: the V counter's change and the flags at H count F6h, the collision two counts later than on an SMS, the X scroll latched between F4h and F5h) and its asm (read to learn what each GG check measures). The patch is test source, not an emulator |
| SMS Power! development pages: "ROM Header", "Mappers", "Codemasters header", "BIOSes" (page text only; the BIOS disassemblies it links are not opened) | the header (`cart.rs`), the Sega mapper and cart RAM, the Codemasters mapper (banks 0 1 0, a register over each slot, 4000h bit 7's cart RAM) and its detection by the 7FE0h header (`bus.rs`, `cart.rs`), what the export BIOS checks and leaves |
| SMS Power! "Clock Rate" (page text) | the Z80's clock, NTSC and PAL (`CPU_HZ`, the frontend's frame rate); with MacDonald's 342 dots a line, the dot clock and the 8:7 pixel aspect of the game window |
| SMS Power! "SN76489" (development page text; no emulator code) | the PSG (`psg.rs`): the latch / data byte protocol, the clock divider of 16, tone counters (values 0 and 1 held high), the noise register and its three rates or tone 2, the 16-bit LFSR with white-noise taps 0 and 3 and its reset on a noise write, the 2 dB volume steps, the GG stereo register (port 06h) |
| Yamaha, *YM2413 (OPLL)* datasheet (No. 86-04) and *YM2413 Application Manual* (SMS Power!'s HTML transcription of the scans, Maxim 2003; its shaded corrections read as such) | the YM2413 (`opll/`): the register map and contents, the bus protocol, MUL (Table III-1), KSR / Rks (III-2), TL steps, KSL rates and the 3 dB/oct table (III-4, III-5), FB's modulation index (III-6), attack / decay times per rate (III-7), F-numbers (III-8), SUS = RR 5, the rhythm slots and F-numbers (III-9), the envelope diagrams (DP 10 ms, RR' 310 ms, RS 1.2 s), vibrato 6.4 Hz, AM 3.7 Hz, fsam = fM / 72, 9-bit DAC, rhythm outputs doubled |
| andete's *YM2413 Reverse Engineering Notes* (hardware measurements on a real chip, hosted on SMS Power!), **measurement prose, plots and tables only** (the rule since 2026-10-12); see "YM2413 reading log" below | the phase counter (10.9, the step formula), 1024-step sine, the log-sine / exponent path and its +-255 output, 128 envelope levels of 0.375 dB and their amplitudes, rate timing and the 4..7-of-8 step patterns, the attack's 12 levels, the damp phase, AM (14-level triangle, 210 x 64 samples), vibrato (rows from the F-number's top 3 bits, 1024 samples a step), modulator-to-carrier scaling and the one-sample offset, feedback from the last two outputs, KSL / SL / KSR checks, the SL equality compare, the modulator's missing release, the register aliases |
| The YM2413 instrument ROM: nukeykt's dump through the chip's debug output (SiliconPr0n, vendor:yamaha:opl2), read from the NESdev wiki's data table "User:Ben Boldt/YM2413 Patches", section "Yamaha YM2413" (retrieved 2026-10-12); Nuked-OPLL never opened | the 15 melody and 3 rhythm patches, transcribed with this citation into scripts/make-opll-tables.py |
| SMS Power! "YM2413" and "Audio Control Port" (development page text) | the FM unit's ports: F0h / F1h, F2h's FM / PSG mute bits and read-back, its C-Sync counter bits; the rhythm F-numbers |
| Fig's frontend (Fruit Basket No. 4, our own, MIT) | cherry-frontend was ported from it (library, game window, save states, settings), with the PlayStation parts replaced |

To come, as each is used: the TMS9918A datasheet. Other public test ROMs looked at (M7, 2026-10-12)
and not used: sverx's *SMS Test Suite* (its GitHub README: no licence file; screens and sounds for
a person to judge, no self-checking results). SMS Power!'s homebrew list also has a port test, a
sprite demo, a palette test, a 48 KB ROM test, an Everdrive test and JoppyFurr's YM2413 test ROM;
their list entries name nothing in the areas still open at M7 (VDP timing, line interrupts, collisions, the
H counter) beyond what FluBBa's and enik2's tests cover, and they were not fetched.

## Tools

| Tool | Licence | Use |
|---|---|---|
| WLA-DX v10.7 | GPL-2.0-or-later | assembles tests/roms (built from source by scripts/build-test-roms) |
| Pillow | MIT-CMU | scripts/make-hello-assets.py reads the branding sprite |

## Third-party crates

`cherry-core` has no dependencies by default; its `savestate` feature adds serde and bincode.
Direct dependencies:

| Crate | Licence | Where |
|---|---|---|
| serde 1 | MIT OR Apache-2.0 | cherry-core (savestate), cherry-test |
| bincode 1.3 | MIT | cherry-core (savestate) |
| anyhow 1, clap 4, toml 1, png 0.18 | MIT OR Apache-2.0 | cherry-test |
| xxhash-rust 0.8 (xxh3) | BSL-1.0 | cherry-test (frame hashes) |
| zip 2 (deflate only) | MIT | cherry-test (carts inside .zip) |
| serde_json 1 | MIT OR Apache-2.0 | cherry-test (dev: the SingleStepTests) |
| sha1_smol 1 | BSD-3-Clause | cherry-test (dev: cart sha1 checks) |
| basket-build (fruit-basket v0.6.0) | MIT (our own) | cherry-frontend (build: the Windows icon) |
| basket-app, basket-ui (fruit-basket v0.6.0) | MIT (our own) | cherry-frontend (library, slots, saves, audio and pacing over cpal, gamepads over gilrs; the GUI) |
| minifb 0.29, gilrs 0.11, chrono 0.4, dirs 7, windows-sys 0.61 | MIT OR Apache-2.0 | cherry-frontend (window, gamepads, dates, user folders, Windows) |
| tiny-skia 0.12 | BSD-3-Clause | cherry-frontend (drawing) |

The transitive set is all permissive (MIT / Apache-2.0 / Zlib / BSD / BSL / ISC / Unicode-3.0),
plus zip's deflate backends (MIT / Zlib); cpal (through basket-app) is Apache-2.0.

## YM2413 reading log (2026-10-12)

andete's notes were saved locally and read through a filter that replaced every `<pre>` block,
every `<code>` span and every paragraph with code-like lines by a "skipped" marker.
- **Read** (prose, tables, plots): 2015-02-09, 2015-03-05, 2015-03-11, 2015-03-16, 2015-03-20,
  2015-03-27, 2015-04-09, 2015-11-28, 2015-12-01, 2015-12-03, 2015-12-12, 2015-12-16,
  2015-12-24, 2015-12-31, 2016-02-10.
- **Skipped entirely, never opened** (models / code): 2016-07-16 (small signals / initial
  model), 2017-01-26 (attack rate / improved model), 2018-05-13 (rhythm, noise, LFSR). Their
  local copies were deleted unread. So the rhythm voices' phases and noise are Cherry's own design
  (COMPAT "YM2413").
- The notes say andete compared some measurements with openMSX's YM2413 cores; Cherry takes only
  the measured results, never those cores.
- Not used: emu2413's wiki ("estimated" instruments), Furnace's OPLL docs (Furnace ships OPLL
  emulator cores), MAME's FM unit driver (a search result; not opened).

## Exposures

- 2026-10-12, M4, andete's YM2413 notes: code-like lines the filter let through, seen while
  reading. None was copied; each value Cherry uses comes from the measurement described around it
  (COMPAT "YM2413" says which).
  - 2015-03-20 and 2015-03-27: two lines of andete's own program regenerating Yamaha's rate tables
    (a sample-duration constant 72 / 3579545 and a `(1 << (14 - i/4)) * s[i & 3]`-style term).
  - 2015-11-28: a 210-entry AM triangle listed from "emulation cores" (0 x7, 1-25 x4, 26 x3, back
    down), shown as unindented rows. Cherry's AM follows the measured result in the same note
    (14 levels: 0 held 15 steps, 1-12 8 each, 13 for 3, 64 samples a step).
  - 2015-12-01: one comment line naming a vibrato table "copied from Burczynski core" (no values).
  - 2015-12-03: one function signature line of andete's model.
  - 2015-12-16: two rows of a KSL helper table (0, 48, 64, 74 ... 112) and a `kslTab` line from
    "the emulators". Not used: Cherry's KSL is Yamaha's Table III-5 (make-opll-tables.py).
  - 2015-12-31 / 2016-02-10: an enum of envelope states, `case` labels, a list of candidate 8-step
    patterns in comments (marked "matches the measurements" for 0,1,0,1,0,1,0,1), a helper's
    signature. Cherry's 5/6/7-of-8 patterns are derived from the measured segment lengths and the
    stated OR relations (COMPAT).
