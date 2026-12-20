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

## GUI: don't copy these SN12CL bugs

SN12CL's `ui/mod.rs` and `main.rs` differ from `CalculatorModel.swift` /
`CalculatorView.swift` (identical in SN12C and SN15C) in seven ways, all verified
against the Swift. Port these parts from the Swift, not from SN12CL:

1. **PSE deadline** — don't `take()` `pause_until` every frame (the pause never
   ends). Read it; clear it only when the pause is over.
2. **PSE in the run loop** — don't call `calc.run(batch)`: it and `step()` clear
   `pausing`, so a pause mid-batch is lost. As Swift does, call `step()` up to 25
   times while `running && !pausing`. On a pause, set `running = false` for about 1 s so
   X shows, not "running". Then set `pausing = false, running = true`.
3. **`press` must release** — if `transient` is `None` after `key_down`, call
   `key_up` at once (else `waking_with_on`/`held_action` linger).
4. **No key repeat** — skip `egui::Event::Key { repeat: true, .. }` (Swift:
   "key repeat is left out"). Prefer real down/up `Key` events over `Text` events
   so typed keys get held displays like Swift's `onKeyPress(phases: [.down, .up])`.
5. **Clicks within one frame** — drive keys and the back-flip from
   `egui::Event::PointerButton` press/release events, not `button_down` polled per
   frame, or quick clicks and touchpad taps are lost.
6. **SST/BST hold-repeat in Program mode** — after 0.6 s, step every 0.15 s while
   held (re-pressing g first for BST); stop on key up.
7. **Save when a run ends** — save after the run loop stops, not only on keys.

## GitHub

`GigaRip/SN15CL` doesn't exist yet. When it does, follow the SN12CL flow:
fork, merge its license commit with `--allow-unrelated-histories`, PR. Commit
locally until then.

## Status tracker

| Component | Status |
| --- | --- |
| Scaffold + proven engine copies | ⬜ |
| Fixtures + replay harness | ⬜ |
| Calculator state | ⬜ |
| Ops/keycodes + programs (solve/integrate) | ⬜ |
| Math functions (trig, stats, complex) | ⬜ |
| Matrices | ⬜ |
| GUI (face, LCD, back label, keyboard) | ⬜ |
| Packaging (com.gigarip.sn15c) + README | ⬜ |