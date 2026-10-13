# Changelog

## v1.0.0 — 2026-10-13

Cherry's first public release: the desktop player on the Fruit Basket site and in launcher
v1.4.0, and Cherry in the Fruit Basket apps (Android v0.6.0, iOS TestFlight 0.8.0; the apps run
every cart at 60 Hz).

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
  by earlier builds (state version 5 and older) no longer load.
