# AGENTS.md — SN15C Linux (Rust port of the HP-15C emulator)

## What this project is

A Linux rewrite of [SN15C](https://github.com/GigaRip/SN15C) (macOS SwiftUI
recreation of the HP-15C scientific calculator, by GigaRip LLC, MIT OR
Apache-2.0) in Rust with an egui GUI. Faithful port, not a redesign: same
behavior, same displays, firmware quirks included.

## The reuse rule — read first

SN12C was ported first and is **proven**: `~/Documents/Code/SN12CL` (83 tests green,
engine verified against 12 recordings of HP's microcode). The two Swift apps
share most of their core. **Copy proven code; don't rewrite it.**

- **Copy verbatim from SN12CL:** `dd.rs`, `firmware.rs`, `ui/lcd.rs`,
  `ui/mod.rs` (model/timing), test-harness pattern, packaging skeleton.
- **Copy with one change:** `decimal.rs` — the 15C shows no decimal point until
  the `.` key is pressed (SN15C/DecimalFloat.swift ~lines 420–431).
- **Re-derive from SN15C's Swift:** `calculator.rs`, `functions.rs`,
  `program.rs` (15C's is 5× larger: solve/integrate), `op.rs`, `matrix.rs`
  (new), `ui/layout.rs`, `ui/front.rs`, `ui/back.rs`, keyboard mapping.
- **No `finance.rs`** — the 15C has no financial functions.

## Layout

`src/` engine + `src/main.rs` egui binary + `src/ui/`; `tests/fixtures/` is the
oracle, copied from `SN15C/SN15CTests/Fixtures/` (do not edit); `SN15C/` is the
gitignored reference clone (re-clone if missing:
`git clone https://github.com/GigaRip/SN15C SN15C`). Packaging reuses SN12CL's
structure with app ID **`com.gigarip.sn15c`** everywhere.

## Fidelity rules

1. The Swift code defines behavior — when in doubt, read the SN15C file; never
   "improve" arithmetic.
2. Fixtures are the oracle: replay them position-for-position after every key
   (`cargo test` is the gate). 15C annunciators differ from the 12C's — read
   the fixture headers.
3. Keep license headers (`MIT OR Apache-2.0`, © GigaRip LLC) on ported files.

## Work order

Scaffold + proven copies → core state (`number-entry-and-display`,
`registers-flags-and-stack` fixtures) → ops/programs → math/trig/stats/complex
→ matrices → known differences → GUI → packaging. Each step: build, run its
fixture subset, then the full suite.

## Family sharing

SN12C/SN15C/SN16C share the model-agnostic core (decimal, dd, firmware, LCD,
model timing, harness, packaging). A fix to a shared file must be mirrored to
the siblings. Keep siblings self-contained for now (SN12CL's PR is still open);
extracting a shared crate comes later.

## GUI: copy SN12CL at 82bd7de or later

SN12CL's `ui/mod.rs` and `main.rs` once differed from `CalculatorModel.swift` /
`CalculatorView.swift` (identical in SN12C and SN15C) in seven ways. SN12CL commit
`82bd7de` fixed all seven, and the fix was reviewed against the Swift. Copy from
that commit or later, never from an older one. When checking the port, make sure
it keeps:

1. **PSE** — the deadline is read, not `take()`n every frame, and cleared only when
   the pause ends. The run loop calls `step()` while `running && !pausing` (not
   `calc.run(batch)`, which clears `pausing`), and on a pause sets `running = false`
   so X shows. This relies on `Calculator::key_down` clearing `pausing`, as ours does.
2. **`press` releases** — with no `transient` after `key_down`, `key_up` runs at once.
3. **No key repeat** — repeated `Key` events, and the `Text` that follows them, are
   skipped.
4. **Pointer events** — presses and releases come from `egui::Event::PointerButton`,
   so a tap whose press and release land in one frame still works, for the back face too.
5. **SST/BST hold-repeat** in Program mode — 0.6 s delay, then every 0.15 s.
6. **Save when a run ends**, not only on keys.

## GitHub

The official home is `GigaRip/SN15CL`. Work reaches it as in SN12CL: from the
`guirossibrum/SN15CL` fork, by pull request into `main`. The port's history was
joined to upstream's first commit (the license files) with
`--allow-unrelated-histories`.

## Status tracker

| Component | Status |
| --- | --- |
| Scaffold + proven engine copies | ✅ |
| Fixtures + replay harness | ✅ (4870 sequences) |
| Calculator state | ✅ |
| Ops/keycodes + programs (solve/integrate) | ✅ |
| Math functions (trig, stats, complex) | ✅ |
| Matrices | ✅ |
| GUI (face, LCD, back label, keyboard) | ✅ (checked against SN15C's screenshots) |
| Packaging (com.gigarip.sn15c) + README | ✅ (tarball, .deb, .rpm, AppImage built in Ubuntu 22.04; Flatpak by CI) |