# Changelog

## Unreleased

Cherry's first release will be v1.0.0 (no public release before it).

- Master System, Mark III and Game Gear cartridges (`.sms`, `.gg`, a `.zip` holding one; copier
  headers dropped), with the Sega and Codemasters mappers and battery RAM. No BIOS, ever.
- The Z80 (SingleStepTests at 100%, zexdoc and zexall), the VDP (Mode 4: scrolling and its locks,
  sprites with the 8-a-line limit, zoom, collisions, line interrupts; the 224- and 240-line modes;
  the Game Gear's 12-bit colour and window), the SN76489 PSG (stereo on the Game Gear) and the
  YM2413 FM chip of the Japanese Master System.
- The picture as a TV shows it (192 lines inside the border, 224-line games filling it), the
  Game Gear's screen with an optional dot grid. The region follows the file name, then the
  header, or Settings.
- Battery saves, one per game, with a backup kept before the first write after a state load;
  save states with pictures, slot 9 the resume point; rewind and fast-forward.
- cherry-ffi for the Fruit Basket iOS and Android apps (docs/ffi-v1.3.md).
- PAL (50 Hz) for European Master System games, by the file name or Settings › TV system.
- The VDP timed to the CPU cycle (FluBBa's SMS VDP Test passes 55 of 55). Save states made
  before this change (state version 4 and older) no longer load.
