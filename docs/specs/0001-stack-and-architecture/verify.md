# Verify: Stack & architecture · spec 0001 · updated 2026-08-21
_Steps derived from the feature's `Done when` in the scope, since a stack decision has no numbered acceptance criteria. `/check verify` runs these; `/test` locks the durable ones._

The three claims being checked (called AC-1 to AC-3 below so each step can point at one):

- **AC-1**: the choice is recorded in a spec.
- **AC-2**: an empty window builds and runs on all three platforms from one source tree.
- **AC-3**: it can launch a bundled helper process and read its output on each.

## UI / manual

- [x] `cargo run -p pass-gui` on Linux → a window titled `pass` opens and paints → AC-2
- [x] Press Tab and Enter without touching the mouse → the check runs, so the window is usable from the keyboard alone → AC-2
- [x] After the check → status reads `The bundled runtime answered.` and the report shows exit code 0, `Bytes came back unchanged: yes`, `Diagnostics captured: yes` → AC-3
- [x] `SLINT_BACKEND=winit-software cargo run -p pass-gui` → the window still paints, so a machine with no GPU is covered → AC-2
- [ ] Run the packaged or built binary on Windows, and press the button → the window opens and the report says `linux` is replaced by `windows-x86_64` → AC-2, AC-3
- [ ] Run it on macOS and press the button → the window opens and reports `macos` → AC-2, AC-3
- [ ] Turn on the platform's screen reader (Narrator, VoiceOver, Orca) and move through the window → the heading, the button, and the report are announced. Flagged in spec 0001 as the unproven half of the accessibility promise, and worth doing now rather than late → AC-2
- [x] Close the window while a check is running → the process exits promptly and no `pass-probe` is left running (`ps` / Task Manager) → AC-3

## Commands

- [ ] `cargo test --workspace --locked` → all tests pass, on each of the three platforms → AC-2, AC-3
- [x] `cargo test -p pass-core --locked` on a machine with no display at all → passes, which is what makes Windows and macOS checkable → AC-3
- [x] `cargo clippy --workspace --all-targets --locked -- -D warnings` → clean → AC-2
- [x] `cargo fmt --all --check` → clean → AC-2
- [x] `cargo tree -p pass-core | grep -i slint` → no output, so the headless core has not quietly gained a UI dependency → AC-2
- [x] `grep -rn "Command::new" crates/ --include=*.rs` → only `crates/pass-core/src/command.rs`, so every child process still goes through one layer → AC-3
- [x] `PASS_GUI_RUNTIME=/tmp/definitely-empty cargo run -p pass-gui`, then press the button → a plain explanation naming the missing runtime, not a crash → AC-3
- [x] `cargo check -p pass-core --target x86_64-pc-windows-msvc` and `--target aarch64-apple-darwin` from Linux → both compile, which catches platform specific code before a runner does → AC-2
- [ ] The GitHub Actions run for the branch → both jobs green on Linux, Windows, and macOS → AC-2, AC-3

## Acceptance-criteria coverage

- AC-1 · recorded in `docs/specs/0001-stack-and-architecture/index.md`, no step needed beyond the spec existing and being linked from the scope.
- AC-2 · covered by the window steps, the software renderer step, the per platform runs, the screen reader step, and the whole command list.
- AC-3 · covered by the check button steps, the headless core tests, the single command layer check, the missing runtime step, and the orphaned process check.
