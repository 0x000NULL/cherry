# Cherry: quick start

Cherry is a Sega Master System, Mark III and Game Gear emulator. It's Fruit Basket No. 17. It has
its own library, a pause panel, save-state slots, rewind and fast-forward. It also resumes where
you left off. It plays cartridges: a `.sms` or `.gg` image, or a `.zip` holding one. The image can
have a 512-byte copier header or not. You don't need a BIOS file. Cherry starts the cart the way
the BIOS would leave it.

## Run it

- Windows: unzip, then double-click `cherry.exe` or run it from a terminal.
- macOS (x64 and arm64): run `tar xzf cherry-*.tar.gz`, then `./cherry`.
  - The binary isn't notarised. The first launch may need *System Settings › Privacy &
    Security › Open Anyway*.
- Linux: run `tar xzf cherry-*.tar.gz`, then `./cherry`. It needs ALSA (`libasound2`) and an X11
  or XWayland display.

Run it with no arguments and the library opens. It has tabs for All, Master System and Game Gear.
Add your game folder in *Settings › System*, or give it on the command line:

```
cherry --library "D:\Games\Master System"
cherry "D:\Games\Master System\Alex Kidd in Miracle World (USA, Europe).sms"   # play straight away
cherry --slot 2 "Alex Kidd in Miracle World (USA, Europe).sms"                 # start from save-state slot 2 (1-8)
cherry --no-resume "Alex Kidd in Miracle World (USA, Europe).sms"              # start fresh, without the resume point
cherry --fullscreen --exit-on-quit "Some Game.gg"                              # for launchers and the couch
```

`--fullscreen` is for that run only (nothing is saved). With `--exit-on-quit`, Quit in the pause
panel closes the program. It doesn't open the library.

## Master System or Game Gear, Japan or export

The file's extension decides the machine. `.gg` plays on a Game Gear, `.sms` on a Master System.
The region comes from the file name first, then from the cart's header. "(Japan)" plays on a
Japanese console. *Settings › System › Region* can force Japan or Export. A Japanese Master System
has the FM sound unit. So games that support it play their FM music, Phantasy Star (Japan) for
one.

Some file names name only European regions, like "(Europe)". Those games play at the 50 Hz of a
European TV (PAL). The rest play at 60 Hz (NTSC). *Settings › System › TV system* can force
either. The Game Gear is always 60 Hz.

## The picture

A Master System game is shown as on a TV: 256 x 224 at the console's 8:7 pixel shape. The usual
192-line picture is centred between bands of the border colour. The few 224-line games, like Micro
Machines, fill it. A Game Gear game is its 160 x 144 screen with square pixels. It has an optional
dot grid (*Settings › System › Game Gear dot grid*). Integer scaling scales the lines by whole
steps.

## Keys (defaults, rebindable in Settings)

| Console | Keyboard | Gamepad |
|---|---|---|
| D-pad | arrows | D-pad |
| Button 1 / Button 2 | Z / X | South / East |
| Pause (Master System) / Start (Game Gear) | Enter | Start |

Other keys:

- Esc: pause panel
- Tab: fast-forward
- Backspace (held): rewind
- N: frame step (paused)
- F5: save state
- F7: load state
- F2: the states screen
- F6: write the battery save now
- F4: reset
- F11: full screen
- F12: screenshot

On a gamepad, Guide or Select opens the pause panel. The Master System pad has no Select. In
menus, Q / W (or the triggers) turn pages.

## Files

Battery saves are one raw 32 KB file per game, at `<data dir>/cherry/saves/<game>.sav`. On Windows
that's `%APPDATA%\cherry\saves`. Save states go next to the cart as `<game>.s<N>.state`, each with
a picture. Slot 9 is the resume point.

A save state holds the whole cartridge, its battery RAM included. So **loading a state also puts
the game's own save back to what it was then.** Cherry keeps the previous file as `<game>.sav.bak`
before the first battery write after any state load. So an accidental load or rewind never loses
an in-game save.

## What runs

`docs/COMPAT.md` lists every game and test checked. Sound is the console's own. That's the SN76489
PSG, in stereo on the Game Gear. A Japanese Master System adds the YM2413 FM chip. The volume is
in *Settings › Controls · Screen & sound*. The output device is in *Settings › System › Sound &
timing*.
