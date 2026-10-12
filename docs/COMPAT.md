# Compatibility

Every test and title checked, with its result. Each failure states its cause. Goldens live in
`tests/golden.toml` (test ROMs) and `tests/compat.toml` (titles, with xxh3 frame checkpoints); a
golden is pinned only after its PNG has been reviewed.

**Summary (2026-10-12, M1):** the Z80 passes every SingleStepTests case and both exercisers.

## Z80

| Suite | Result | Notes |
|---|---|---|
| SingleStepTests/z80 v1 @ ebe1875 | 1,604,000 / 1,604,000 | all 1604 files, all 1000 cases each: every register, WZ, Q, P, EI, IFFs, IM, RAM, I/O writes and the T-state count |
| zexdoc | 67 / 67 OK | 5,764,169,746 instructions, CP/M shim |
| zexall | 67 / 67 OK | undocumented flags included |

**Documented exclusions:** the SST cases' per-T-state bus pins (`cycles`: address, data, and the
r/w/m/i strobes) are not compared; only their count is. Cherry ticks the bus once per bus cycle,
with the access at a fixed T-state in it (`cpu/z80/mod.rs`): an opcode fetch at T3 of 4, memory
reads and writes at T3 of 3, I/O at T4 of 4. SST does not cover interrupt acceptance; the unit
tests in `cpu/z80/tests.rs` do (IM 1 after the EI delay and HALT: 13 T; NMI: 11 T, IFF2 kept).

IM 0 executes only RST opcodes from the bus (all the SMS and GG drive, FFh = RST 38h).
