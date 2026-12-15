# Cherry

Cherry is a Master System and Game Gear emulator for Windows, macOS and Linux, part of Fruit Basket: 15 console emulators and one launcher; no BIOS file needed.

<img src="docs/media/hero.gif" alt="Cherry running Sonic the Hedgehog" width="480">

[![Download the Fruit Basket launcher](https://img.shields.io/badge/download-Fruit%20Basket%20launcher-c0392b)](https://projects.ethanaldrich.net/fruit-basket/launcher/) [![Latest release](https://img.shields.io/github/v/release/0x000NULL/cherry?label=release)](https://github.com/0x000NULL/cherry/releases/latest) [![GitHub downloads](https://img.shields.io/github/downloads/0x000NULL/cherry/total?label=GitHub%20downloads)](https://github.com/0x000NULL/cherry/releases) [![License: MIT](https://img.shields.io/github/license/0x000NULL/cherry)](LICENSE)

Or download Cherry alone: https://projects.ethanaldrich.net/fruit-basket/cherry/ · Compatibility list: https://projects.ethanaldrich.net/fruit-basket/cherry/compat.txt.html

Cherry is Fruit Basket No. 17. It's a from-scratch, cycle-accurate emulator for the Sega Master System, Mark III
and Game Gear, written in Rust. It only plays cartridges and it never uses a BIOS. It boots straight into the cart
with the state the BIOS would have left.

v1.0.0 came out on 2026-10-13. It's on the Fruit Basket site (packages for Windows, Linux and macOS x64 / arm64), in
the launcher, and in the Fruit Basket apps for Android and iOS.

- `QUICKSTART.md` is how to play.
- `CHANGELOG.md` is what changed.
- `CONTRIBUTING.md` has building, testing and the project's rules.
- `docs/COMPAT.md` is the compatibility list.
- `docs/CLEAN-ROOM.md` lists the sources Cherry is written from.

The VDP and hardware information is from Charles MacDonald's documentation (http://cgfm2.emuviews.com/).

```
cargo run --release -p cherry-frontend -- --headless --frames 60 --dump out.png <cart.sms|cart.gg|cart.zip>
```

MIT licensed (see `LICENSE`). The Fruit Basket and Cherry names, marks and icons are not covered
by the MIT License; see `NOTICE`.
