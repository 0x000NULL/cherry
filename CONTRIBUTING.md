# Contributing to Cherry

Cherry is a from-scratch, cycle-accurate Sega Master System, Mark III and Game Gear emulator in
Rust. It's Fruit Basket No. 17. The other fruits share its layout. Fig and Pear were the templates
for the workspace, the test harness, CI, the docs, releases and the FFI. Plum and Durian copy
Cherry's Z80. `docs/COMPAT.md` lists every test and title with its result. `docs/SOURCES.md` records
the sources, crates, tools and exposures.

## Ground rules

- Cherry is written from these sources only:
  - Zilog's Z80 manual
  - Young's *Undocumented Z80 Documented*
  - Charles MacDonald's VDP document
  - SMS Power! hardware notes (not emulator code)
  - the TMS9918A / SN76489 / YM2413 datasheets
  - test-ROM sources and the SingleStepTests data

  The source of Emulicious, MEKA, Gearsystem, Genesis Plus GX, SMS Plus, Kega Fusion, ares,
  Mednafen, MAME's sms/sg1000, BizHawk or any other SMS/GG emulator is off-limits. So is the source
  of any YM2413 emulator (emu2413, Nuked-OPLL, ymfm). That means no source and no diffs. I can't
  accept a contribution that's derived from one of them.
- There's no BIOS and there won't be one. Carts boot with the documented post-BIOS state. A
  cart that relies on BIOS leftovers gets a COMPAT note.
- Cartridge images only: `.sms` / `.gg` (`.sg` if SG-1000 lands). The frontend also reads them
  inside a `.zip`. The system and region come from the extension, the file name and the header. A
  setting can override them.
- The Z80 is shared by copy. Plum (Genesis) and Durian (Neo Geo) copy `cherry-core/src/cpu/z80/`
  as is. Keep it self-contained: `core` only (serde under `savestate`), no `crate::` imports, no
  SMS types, everything behind the `Z80Bus` trait. A fix there is copied into those repositories
  too.
- No per-game hacks without a documented justification in `docs/COMPAT.md`.
- A milestone is done only when its gate passes headless through `cargo test`. Don't weaken, skip
  or special-case a test.
- Goldens are pinned only after a contact sheet of the PNGs has been reviewed.
- Carts are never committed. `CHERRY_TESTS_DIR` holds the downloaded test data
  (`scripts/fetch-tests.*`). `CHERRY_ROMS` points at your own copies of the titles in
  `docs/COMPAT.md`. They go in `sms/` and `gg/`, with sha1s in each `MANIFEST`. Cherry only reads
  them and never writes next to them. Tests that need them are skipped when the variable isn't set.
- Read `docs/branding/README.txt` before touching any UI, README, icon, window title or about
  screen. Cherry is a 16 x 16 sprite, shown at whole-number scales only and never smoothed. Over a
  game, use Silkscreen at multiples of 8 px. Show the mark only where no game is. The names and
  marks are not MIT-licensed (see `NOTICE`).
- Mobile is the long-term target. iOS doesn't allow a JIT, so the interpreter is the engine
  there. Keep the Z80, the VDP and the bus allocation-free and table-driven.
- Commits are signed. A change that causes a regression doesn't go in.

## Layout

```
cherry-core/   no deps by default (feature `savestate`)
  cpu/z80/     mod.rs (Z80Bus trait, Z80 state, step, interrupts, the unprefixed and DD/FD
               pages), ops.rs (ALU, CB, DDCB/FDCB, ED, block instructions), tests.rs.
               Each bus access is preceded by a tick of the T-states leading up to it.
  cart.rs      Cart::load (copier header dropped, padded to 16K banks), Header (TMR SEGA at
               7FF0/3FF0/1FF0h), Mapper (Codemasters when its 7FE0h header checks out), System
               from the extension then the header; Region: settings override, then the file
               name's tags (region_from_name, apply_name_region), then the header (COMPAT
               "Region"); pal_from_name (TV system Auto: PAL only for all-PAL-region names,
               a GG never; COMPAT "TV system")
  bus.rs       Bus: the Z80Bus impl. Sega mapper (FFFC-FFFF, fixed first 1K, cart RAM + battery
               flag), Codemasters mapper (write_codemasters), 8K work RAM, port map (SMS 2 / GG
               decoding on A7/A6/A0, GG ports 00-06), pads (button bits), TH region read-back;
               run_vdp: the VDP behind the CPU at half a master clock, caught up to each I/O
               access's sampling point (COMPAT "VDP timing")
  vdp.rs       Vdp: ports, command word, CRAM (GG 12-bit latch), V/H counters (h_count,
               v_counter_at; the line starts at the V counter's step), Timing per chip (SMS:
               the step on F4h, GG 2-ASIC: on F6h; the IRQ, flag, collision and X-scroll latch
               positions; COMPAT "VDP timing"), frame_irq_point / line_irq_point, end_line (the
               step, draw the new line), flag_point (INT, OVR), collision_point (COL at the
               pixel); Mode 4 per-scanline renderer (BG scroll + locks, sprites with 8-limit,
               overflow, collision, zoom, the 315-5124's quirks), GG window
  psg.rs       SN76489 (CPU/16, LFSR taps 0 and 3) + GG stereo (06h), resampled to the host's rate,
               DC-blocked; Sms::drain_audio hands out [i16; 2] frames (tests/audio.rs: psgtest).
               Psg::ext carries the FM level into the same resampler, Psg::mute is F2h's PSG bit
  opll/        the YM2413: mod.rs (registers, 18 operators, envelope, phase, rhythm), tables.rs
               (generated by scripts/make-opll-tables.py: log-sine, exp, instrument ROM, KSL,
               attack); on Japan-region SMS carts only (Bus::fm), ports F0h F1h F2h. Every value's
               source: COMPAT "YM2413"; what was read and skipped: SOURCES "YM2413 reading log"
  lib.rs       Sms { cpu, bus }: new(cart, pal) (the post-BIOS state, COMPAT "Boot state"),
               run_frame, set_pad, set_pause (NMI / GG Start), frame_size / frame_row (the VDP's
               lines: goldens, thumbnails), screen_size / screen_row / border (the TV picture,
               256 x 224 with border bands: the window and the apps), save_ram, save_state /
               load_state (STATE_VERSION 6)
cherry-test/   lib: tests_dir, roms_dir, own_rom, read_image (.sms .gg .sg, .zip), load_cart,
               open, run, picture, frame_hash (xxh3 of w, h u32 LE + RGBA), write_png, boot_line,
               InputScript (UP DOWN LEFT RIGHT B1 B2, PAUSE/START, P2_ prefix), run_with_input,
               is_pal (the file-name rule), write_wav, write_screen_png; cpm.rs (the CP/M shim).
               bin cherry-test (--boot --cpm --frames --png --input --shots --expect --wav
               --screen --tv ntsc|pal; exit 0 pass / 1 check failed / 2 error). tests:
               singlestep.rs (SST z80, all 1604 files; CHERRY_SST_ONLY=<file prefix>), zex.rs,
               vdp_test.rs (FluBBa's SMS VDP Test, NTSC and PAL: result bytes at C900h preset to
               EEh, KNOWN_FAILING only shrinks), gg_vdp_test.rs (enik2's GG build, its 2-ASIC
               entry on Cherry's GG, + the X-scroll column), own_roms.rs (hello reaches MainLoop,
               vdptest passes), golden.rs (tests/golden.toml; CHERRY_GOLDEN_DUMP=<dir> writes the
               shots, CHERRY_GOLDEN_ONLY=name), compat.rs (tests/compat.toml from CHERRY_ROMS,
               sha1 + header + system; CHERRY_COMPAT_ONLY=name, CHERRY_COMPAT_DUMP=<dir>),
               audio.rs (psgtest's 440 Hz, Phantasy Star (Japan) playing FM)
cherry-frontend/ bin `cherry`, ported from Fig's frontend on basket v0.6.0: app (session, screens),
               glue (cherry-core behind the traits: Console, Boot (region and TV system
               overrides), the 256x224 TV picture, battery .sav in <data>/cherry/saves, CHRY
               slots, slot 9 = resume, SmsPlatform: sms/gg tags), input (UP DOWN LEFT RIGHT B1 B2
               PAUSE + the menus' PAGE_PREV/NEXT), settings (Region Auto/Japan/Export, TV system
               Auto/NTSC/PAL, Game Gear dot grid), screens/game (SMS at 8:7, GG square, LCD grid).
               --headless --frames --dump --input, --bench; launcher flags --slot --no-resume
               --fullscreen --exit-on-quit. build.rs embeds the icon (basket-build).
               `cargo test -p cherry-frontend -- render` writes review PNGs to target/ui-renders
cherry-ffi/    rlib for the iOS and Android apps (fb_cherry_*): v1.0 + v1.1, abi_minor 3, the extra
               fb_cherry_create_named; the mapping and the cart-RAM rule for states are
               docs/ffi-v1.3.md. tests/abi.rs (the hello.sms FNV-1a golden after 60 frames)
tests/roms/    Cherry's own test ROMs (MIT, WLA-DX): hello/ (hello.asm, assets.inc generated by
               scripts/make-hello-assets.py from the branding sprite), vdptest/ (self-checking VDP
               tests, results at C100h; assets.inc from scripts/make-vdptest-assets.py). Built by
               scripts/build-test-roms.ps1 / .sh into tests/roms/bin/<name>.sms, committed with
               tests/roms/bin/MANIFEST (sha1s; the apps' golden ROM must be a stable artifact).
               Rebuild and commit bin/ with any .asm change: CI rebuilds and fails on a diff
tests/compat.toml  commercial checkpoints (PNGs never committed); `pending = "Mn: ..."`
tests/golden.toml  test-ROM screen goldens (reviewed)
tests/inputs/  input scripts: the compat checkpoints', FluBBa's / enik2's menus, m8-play(-gg)
scripts/       fetch-tests.ps1 / .sh (SST z80 at sst-pin.txt; zexdoc/zexall, FluBBa's VDP Test and
               enik2's GG build SHA-256 pinned), build-test-roms.ps1 / .sh (WLA-DX at
               wla-dx-pin.txt, built from source and cached), make-hello-assets.py (needs
               Pillow), make-opll-tables.py (opll/tables.rs), bench-m8.sh (the M8 speed gate over
               the exit titles, --profile dist), site-data.py (the site's compat.txt and Windows
               nightly; --self-test)
.github/       ci.yml (tests on every push and pull request); release.yml (tests, then four
               player packages; a tag publishes, a manual run uploads artifacts only)
```

## Commands

```powershell
pwsh -File scripts/fetch-tests.ps1                   # SST z80, zex, the VDP tests into tools/tests
pwsh -File scripts/build-test-roms.ps1               # after a tests/roms change: rebuild bin/ (MinGW gcc, cmake)
$env:CHERRY_TESTS_DIR = "$PWD\tools\tests"
cargo test --workspace
$env:CHERRY_ROMS = "C:\path\to\your\carts"; cargo test -p cherry-test --test compat -- --nocapture
$env:CHERRY_SST_ONLY = "ed b"; cargo test -p cherry-test --test singlestep -- --nocapture
cargo run -p cherry-test -- <cart> --frames 600 --png out.png   # exit 0/1/2
cargo run --release -p cherry-frontend -- --headless --frames 60 --dump out.png <cart>
```

On Linux and macOS, `sh scripts/fetch-tests.sh tools/tests` and `sh scripts/build-test-roms.sh`
do what the `.ps1` scripts do. `CHERRY_TESTS_REQUIRED=1` turns the "CHERRY_TESTS_DIR unset"
skips into failures (CI sets it). Run `.ps1` scripts with `pwsh -File`. Paths with an apostrophe
(Wonder Boy III) do not survive Git Bash's path conversion. Run those through PowerShell. Linux
builds need the ALSA and udev headers (`libasound2-dev libudev-dev`).

## Shared docs

The fruit-basket repository's `docs/` (ECOSYSTEM, LAUNCHER-CONTRACT, RELEASING, DEPS) cover
re-pins, releases and launcher flags. The frontend uses basket-ui/basket-app/basket-build at tag
v0.6.0 (never edited from here). CORE-ABI is defined in the fruit-basket-ios repository's
`docs/CORE-ABI.md`. Fig's v1.3 mapping is in the fig repository's `docs/ffi-v1.3.md`. Any change
to the ABI is a new CORE-ABI revision.

## CI

`.github/workflows/ci.yml` runs on GitHub-hosted runners on every push and pull request. It:

- fetches the test data and builds WLA-DX, both cached between runs
- rebuilds Cherry's own test ROMs and fails if they differ from the committed `tests/roms/bin`
- runs `cargo test --workspace` with `CHERRY_TESTS_REQUIRED=1`
- builds cherry-ffi for aarch64-apple-ios(-sim) and checks it for aarch64-linux-android

`release.yml` runs the tests, then builds the four player packages. Only a `v*` tag publishes a
release. It puts `hello.sms`, its NOTICE and LICENSE beside the packages.
