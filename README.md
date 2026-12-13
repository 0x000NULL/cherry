# Cherry

Cherry is a Master System and Game Gear emulator for Windows, macOS and Linux, part of Fruit Basket: 15 console emulators and one launcher; no BIOS file needed.

<img src="docs/media/hero.gif" alt="Cherry running Sonic the Hedgehog" width="480">

[![Download the Fruit Basket launcher](https://img.shields.io/badge/download-Fruit%20Basket%20launcher-c0392b)](https://projects.ethanaldrich.net/fruit-basket/launcher/) [![Latest release](https://img.shields.io/github/v/release/0x000NULL/cherry?label=release)](https://github.com/0x000NULL/cherry/releases/latest) [![GitHub downloads](https://img.shields.io/github/downloads/0x000NULL/cherry/total?label=GitHub%20downloads)](https://github.com/0x000NULL/cherry/releases) [![License: MIT](https://img.shields.io/github/license/0x000NULL/cherry)](LICENSE)

Or download Cherry alone: https://projects.ethanaldrich.net/fruit-basket/cherry/ · Compatibility list: https://projects.ethanaldrich.net/fruit-basket/cherry/compat.txt.html

Fruit Basket No. 17: a from-scratch, cycle-accurate Sega Master System, Mark III and Game Gear
emulator in Rust. Cartridges only, with no BIOS ever: Cherry boots straight into the cart with the
state the BIOS would leave.

**v1.0.0 (2026-10-13)**: on the Fruit Basket site (packages for Windows, Linux and macOS x64 /
arm64) and in the launcher, and in the Fruit Basket apps for Android and iOS. How to play:
`QUICKSTART.md`; what changed: `CHANGELOG.md`; building, testing and the project's rules:
`CONTRIBUTING.md`. Compatibility is in `docs/COMPAT.md`, and the sources Cherry is written from are in
`docs/CLEAN-ROOM.md`. VDP and hardware information is from Charles MacDonald's documentation
(http://cgfm2.emuviews.com/).

```
cargo run --release -p cherry-frontend -- --headless --frames 60 --dump out.png <cart.sms|cart.gg|cart.zip>
```

MIT licensed (see `LICENSE`). The Fruit Basket and Cherry names, marks and icons are not covered
by the MIT License; see `NOTICE`.
