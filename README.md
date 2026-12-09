# Cherry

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
