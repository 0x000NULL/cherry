# Cherry: quick start

Cherry is a Sega Master System, Mark III and Game Gear emulator, Fruit Basket No. 17. It has its
own library, a pause panel, save-state slots, rewind, fast-forward and resume where you left off.
It plays cartridges: a `.sms` or `.gg` image (with or without a 512-byte copier header), or a
`.zip` holding one. You don't need a BIOS file, because Cherry starts the cart the way the BIOS
would leave it.

## Run it

- Windows: unzip, then double-click `cherry.exe` or run it from a terminal.
- macOS (x64 and arm64): run `tar xzf cherry-*.tar.gz`, then `./cherry`.
  - The binary isn't notarised, so the first launch may need *System Settings › Privacy &
    Security › Open Anyway*.
- Linux: run `tar xzf cherry-*.tar.gz`, then `./cherry`. It needs ALSA (`libasound2`) and an X11
  or XWayland display.

If you run it with no arguments, the library opens, with tabs for All, Master System and Game
Gear. Add your game folder in *Settings › System*, or give it on the command line:

```
cherry --library "D:\Games\Master System"
cherry "D:\Games\Master System\Alex Kidd in Miracle World (USA, Europe).sms"   # play straight away
cherry --slot 2 "Alex Kidd in Miracle World (USA, Europe).sms"                 # start from save-state slot 2 (1-8)
cherry --no-resume "Alex Kidd in Miracle World (USA, Europe).sms"              # start fresh, without the resume point
cherry --fullscreen --exit-on-quit "Some Game.gg"                              # for launchers and the couch
```

`--fullscreen` is for that run only (nothing is saved). `--exit-on-quit` makes Quit in the pause
panel close the program instead of opening the library.

## Master System or Game Gear, Japan or export

The file's extension decides the machine: `.gg` plays on a Game Gear, `.sms` on a Master System.
The region comes from the file name ("(Japan)" plays on a Japanese console), then from the cart's
header; *Settings › System › Region* can force Japan or Export. A Japanese Master System has the
FM sound unit, so games that support it (Phantasy Star (Japan), say) play their FM music.

A game whose file name names only European regions ("(Europe)") plays at the 50 Hz of a European
TV (PAL), the rest at 60 Hz (NTSC); *Settings › System › TV system* can force either. The Game
Gear is always 60 Hz.

## The picture

A Master System game is shown as on a TV: 256 x 224 at the console's 8:7 pixel shape, the usual
192-line picture centred between bands of the border colour, and the few 224-line games (Micro
Machines) filling it. A Game Gear game is its 160 x 144 screen, square pixels, with an optional
dot grid (*Settings › System › Game Gear dot grid*). Integer scaling scales the lines by whole
steps.

## Keys (defaults, rebindable in Settings)

| Console | Keyboard | Gamepad |
|---|---|---|
| D-pad | arrows | D-pad |
| Button 1 / Button 2 | Z / X | South / East |
| Pause (Master System) / Start (Game Gear) | Enter | Start |

Esc pause panel, Tab fast-forward, Backspace (held) rewind, N frame step (paused), F5 save state,
F7 load state, F2 the states screen, F6 write the battery save now, F4 reset, F11 full screen,
F12 screenshot. On a gamepad, Guide or Select opens the pause panel (the Master System pad has no
Select). In menus, Q / W (or the triggers) turn pages.

## Files

Battery saves are one raw 32 KB file per game: `<data dir>/cherry/saves/<game>.sav`
(`%APPDATA%\cherry\saves` on Windows). Save states go next to the cart as `<game>.s<N>.state`,
each with a picture. Slot 9 is the resume point.

A save state holds the whole cartridge, its battery RAM included, so **loading a state also puts
the game's own save back to what it was then.** Before the first battery write after any state
load, Cherry keeps the previous file as `<game>.sav.bak`, so an in-game save is never lost to an
accidental load or rewind.

## What runs

`docs/COMPAT.md` lists every game and test checked. Sound is the console's own: the SN76489 PSG
(in stereo on the Game Gear) and, on a Japanese Master System, the YM2413 FM chip. The volume is
in *Settings › Controls · Screen & sound*, the output device in *Settings › System › Sound &
timing*.
