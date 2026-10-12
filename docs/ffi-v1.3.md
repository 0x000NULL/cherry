# cherry-ffi: CORE-ABI mapping (proposed 2026-10-12, M6; for review)

Cherry's C ABI for the Fruit Basket apps, prefix `fb_cherry_`, an rlib like every FFI crate
(fruit-basket-ios `docs/CORE-ABI.md`). Cherry implements all of v1.0 and v1.1, nothing of v1.2
(one screen, no touch, no lid) and none of v1.3's PlayStation calls (pads and axes, discs,
memory cards), plus one Cherry extra in the "core-specific extras" sense of v1.0
(`fb_cherry_create_named`). `fb_cherry_abi_minor()` returns 3: the revision Cherry was mapped
against, as Kiwi does. No new shared type and no change to any existing call: no CORE-ABI
revision is needed.

## What v1.0 / v1.1 mean for Cherry

| Call | Cherry |
|---|---|
| `fb_cherry_create(rom, len, bios, bios_len, out)` | A cart image in memory (`.sms` / `.gg`): a 512-byte copier header is dropped. The **header** ("TMR SEGA" at 7FF0h, 3FF0h or 1FF0h) decides the system (region codes 5-7 are a Game Gear, anything else a Master System; a cart without a header, as many Japanese ones, is a Master System) and the region (codes 3 and 5 Japan; otherwise, or with no header, export). `bios` is ignored (Cherry never uses a BIOS); pass NULL/0. Under 8 KB, over 4 MB, or not whole 8 KB banks is `FB_ERR_ROM`. Unzipping is the app's job |
| `FbInfo` | Master System: `width 256, height 192`, `ports 2`. Game Gear: `160, 144`, `ports 1`. Both `fps_num 3579545, fps_den 59736` (the CPU clock over 262 lines of 228 cycles, already in lowest terms; about 59.92 Hz), `sample_rate 48000`. NTSC timing always |
| `FbDisplay` (v1.1) | Master System: base 256 x 192, max 256 x 240, `tv_par` 8/7, flags `FB_DISPLAY_VARIABLE_SIZE`. Game Gear: base = max = 160 x 144, `tv_par` 1/1, flags 0. Constant for the core's lifetime (the system is fixed at create) |
| `fb_cherry_frame_size` (v1.1) | Master System: 256 x 192, or 224 / 240 in the extended-height modes (Micro Machines runs in 224). Game Gear: 160 x 144 (the LCD's window of the VDP's 256 x 192). Changes only on `run_frame`, `state_load` or `reset` |
| `fb_cherry_framebuffer` | `frame_width x frame_height` RGBA8888, tightly packed, A = 255, allocated once at 256 x 240 (the pointer never moves) |
| input mask | By **position**: bit 0 A = button 2 (the right-hand button), bit 1 B = button 1, bit 3 Start = **Pause** on a Master System (the console's button: an NMI on the press) or the Game Gear's **Start**, bits 4-7 the D-pad. Port 0 is pad 1, port 1 pad 2 (Master System only). Select, R, L, X, Y and other ports are ignored |
| `audio_read` | 48 kHz stereo, made by cherry-core's mixer at 48 kHz directly (box-filtered from the PSG's 223.7 kHz ticks, the YM2413's 49.7 kHz samples joining the same filter), paced by the CPU clock: 48000 frames per emulated second. The Game Gear's stereo port is honoured. Unread audio is kept up to 200 ms |
| `sram_*` | Cart RAM: `sram_size` is **32768 for every cart** (the Sega mapper's two 16K banks; most battery carts use the first 8K). A cart cannot say in advance whether it has a battery: the game decides by mapping it, so the app keeps the file only once `sram_dirty` has turned true. `sram_write` takes exactly 32768 bytes (`FB_ERR_SAVE` otherwise). `sram_dirty` turns true when the game writes cart RAM, and after a `state_load` that changed it (below) |
| `state_*` | Cherry's own versioned format: `CHRY`, version (cherry-core `STATE_VERSION`, 4 today), the cart's identity (FNV-1a 64 of the image as loaded), then the machine, cart RAM included (about 90 KB). Another cart's state, another version's or garbage is `FB_ERR_STATE` and changes nothing |

**The YM2413.** A Japanese Master System has the FM unit (COMPAT "YM2413"), so a cart created as
Japan (by its header, or by `create_named`'s file name) plays FM where the game asks for it
(Phantasy Star (Japan)). The app needs nothing for it.

## States and cart RAM (read this before building the save / state UI)

**Cherry's states include cart RAM, and loading a state rolls cart RAM back to what it was when
the state was made.** This is deliberate (accepted at M3): on a Master System
or Game Gear the battery RAM is inside the cartridge, as on Pear (v1.2 rule (c)), not a removable
card as on Fig (v1.3 §6). A state is the whole cartridge-and-console at one instant; restoring it
restores the save the game saw then.

What that means for the apps:
- Loading a slot (or resuming, or rewinding past a save) **undoes any battery save made after that
  state was taken.** A player who saves in-game, then loads an older slot, loses the in-game save
  unless the app keeps a copy.
- After such a load `sram_dirty` turns true (when cart RAM actually changed), so an app that writes
  the battery file on `sram_dirty` writes the rolled-back contents. That keeps the file consistent
  with the running game.
- **Recommended:** keep one backup of the battery file before the first battery write after any
  state load, as Cherry's desktop frontend does (`<stem>.sav.bak`, one generation, armed by every
  slot load, resume and rewind). Say in the state UI that loading a
  state also restores the game's save from that moment.
- A rewind ring of states every few frames rolls cart RAM back and forth with the picture. That is
  what the player expects while rewinding; the backup above covers an accidental rewind past a
  save.
- `reset` keeps cart RAM (a power cycle with the same cartridge).

## Cherry extra

```c
// Cherry. fb_cherry_create with the image's file name (UTF-8; directories are ignored): its
// extension picks the system (".gg" a Game Gear, ".sms" a Master System, any case; otherwise the
// header), its tags the region (a name tagged Japan only, "(Japan)", "(JP)" or "(J)", is Japan;
// any other name, "(Japan, USA)" included, leaves the header's region), exactly as the desktop
// frontend does. A NULL name is fb_cherry_create.
FbCore* fb_cherry_create_named(const uint8_t* rom, size_t rom_len, const char* file_name,
                               FbStatus* out);
```

Why: a cart's bytes do not reliably say what it is. Many Japanese Master System carts have no
header or an export one (Phantasy Star (Japan)'s says export, and only its name says Japan, which
is what turns the FM unit on), and a few Game Gear carts carry a Master System header. The apps
already have the file name. Without the call, the header rules above apply; an app that never
calls it plays every exit title except Phantasy Star (Japan)'s FM music, which falls back to the
PSG version the game also carries.

## One display question

The brief's "SMS is 256x192, with 224/240-line modes" through v1.1's rule means the app draws
every frame into the base 256 x 192 rectangle. A 224-line frame (Micro Machines, a few Codemasters
games) is then squeezed to 192/224 vertically: whole, but 14% flat. The other way round (base 224)
would stretch the 99% of games that use 192 lines. Two options:
1. **As proposed:** base 256 x 192; the 224-line games look slightly flat. No ABI change.
2. A v1.4 flag (`FB_DISPLAY_LINE_EXACT`: scale each frame's lines by the base's factor, centred,
   so a taller frame is taller) through `docs/ffi-v1.4-draft.md`. A new revision for the apps.

Cherry recommends option 1 for v1.0 (one known title affected, and it stays playable), with
option 2 left for a later revision if hand-play finds it wrong.

## Tests (cherry-ffi/tests/abi.rs)

`abi_version() == 1`, `abi_minor() == 3`; `info` and `display` for both systems as in the table;
refused images (NULL, 4 KB, not whole banks, over 4 MB; a NULL status pointer is fine); the
golden (below); `create_named`: the name's region (a Japanese Master System has the FM unit),
system (`.GG`), directories ignored, NULL name; audio paced by the CPU clock (48000 a second within
2%, within one frame of the clock), psgtest's tone heard, the 200 ms ring; `frame_size` follows the
VDP's 224-line mode only on `run_frame`, with the pointer fixed; buttons by position on both ports,
port 2 ignored, the Game Gear's Start on port 0 and no pad 2; host inputs kept by reset and state
load; reset boots the same picture again; state round trip (save at 60, run 60, load, run 60, same
picture); another cart's, another version's, garbage and truncated states change nothing; cart
RAM: size, 32768-only writes, read, dirty on a game write, **a state load rolls cart RAM back and
marks it dirty** (and not when nothing changed), reset keeps it; NULL safety on every call. The
crate also checks the struct layouts, the fps fraction, the mask mapping and the state header.
CI builds `aarch64-apple-ios(-sim)` and checks `aarch64-linux-android`.

**The golden** (for review): Cherry's own `tests/roms/bin/hello.sms` (MIT,
committed; shipped as the release asset `hello.sms`) through `fb_cherry_create`, then 60
`fb_cherry_run_frame` calls with no input. The frame is 256 x 192, and the FNV-1a 64 (offset basis
cbf29ce484222325, prime 100000001b3) of its 256 x 192 x 4 framebuffer bytes is
**`52645fb709e0409d`**: the same picture as the reviewed screen golden hello @60 in
`tests/golden.toml` (xxh3 `ffe83157e1b67e01`), which the test also checks.

## History

- 2026-10-12: proposed (M6).
