# Cherry

Fruit Basket No. 17: a from-scratch, cycle-accurate Sega Master System, Mark III and Game Gear
emulator in Rust. Cartridges only, with no BIOS ever: Cherry boots straight into the cart with the
state the BIOS would leave.

Work in progress; see `PROGRESS.md`. Compatibility is in `docs/COMPAT.md`, and the sources Cherry
is written from are in `docs/CLEAN-ROOM.md`. VDP and hardware information is from Charles
MacDonald's documentation (http://cgfm2.emuviews.com/).

```
cargo run --release -p cherry-frontend -- --headless --frames 60 --dump out.png <cart.sms|cart.gg|cart.zip>
```

MIT licensed.
