# Cherry

Cherry is a Master System and Game Gear emulator for Windows, macOS and Linux. It's part of Fruit Basket: 15 console emulators and one launcher. You don't need a BIOS file.

<img src="docs/media/hero.gif" alt="Cherry running Sonic the Hedgehog" width="480">

[![Download the Fruit Basket launcher](https://img.shields.io/badge/download-Fruit%20Basket%20launcher-c0392b)](https://projects.ethanaldrich.net/fruit-basket/launcher/) [![Latest release](https://img.shields.io/github/v/release/0x000NULL/cherry?label=release)](https://github.com/0x000NULL/cherry/releases/latest) [![GitHub downloads](https://img.shields.io/github/downloads/0x000NULL/cherry/total?label=GitHub%20downloads)](https://github.com/0x000NULL/cherry/releases) [![License: MIT](https://img.shields.io/github/license/0x000NULL/cherry)](LICENSE)

Or download Cherry alone: https://projects.ethanaldrich.net/fruit-basket/cherry/ · Compatibility list: https://projects.ethanaldrich.net/fruit-basket/cherry/compat.txt.html

Cherry is Fruit Basket No. 17. It's a from-scratch, cycle-accurate emulator written in Rust. It covers the Sega
Master System, Mark III and Game Gear. It only plays cartridges and it never uses a BIOS. It boots straight into
the cart with the state the BIOS would have left.

v1.0.0 came out on 2026-10-13. It's on the Fruit Basket site, with packages for Windows, Linux and macOS x64 /
arm64. It's also in the launcher and in the Fruit Basket apps for Android and iOS.

- `QUICKSTART.md` is how to play.
- `CHANGELOG.md` is what changed.
- `CONTRIBUTING.md` has building, testing and the project's rules.
- `docs/COMPAT.md` is the compatibility list.
- `docs/SOURCES.md` lists the sources Cherry is written from.

The VDP and hardware information is from Charles MacDonald's documentation (http://cgfm2.emuviews.com/).

```
cargo run --release -p cherry-frontend -- --headless --frames 60 --dump out.png <cart.sms|cart.gg|cart.zip>
```

## How it's built

Most of this code is written by an AI coding agent. I set the rules it works under and the
documents it can use. I write some of the code myself and review the rest. I test the builds by
hand and decide what ships. `docs/SOURCES.md` lists what it's written from, and
`docs/COMPAT.md` lists what was tested.

## Licence

MIT licensed (see `LICENSE`). The Fruit Basket and Cherry names, marks and icons are not covered
by the MIT License. See `NOTICE`.
