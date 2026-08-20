# 0001. Stack and architecture: Slint on a headless Rust core

**Date**: 2026-08-20
**Status**: In Progress

## Summary

The app is written entirely in Rust. The window is drawn by Slint, a toolkit that paints its own widgets rather than running a web browser inside the app, so there is no JavaScript engine anywhere near a decrypted password and nothing extra for a user to install. The code splits in two: a `pass-core` crate that holds every store operation and every call out to the bundled tools with no screen attached, and a thin `pass-gui` crate that only draws. That split is the important one, because you develop on Linux only and continuous integration is the sole proof that Windows and macOS work, and a core with no screen can be tested properly on a machine nobody is looking at. The app is licensed GPLv3, which matches the GPL programs it carries and makes Slint free to use.

## Decision

**Chosen option**: Option 1: Slint on a headless Rust core.

Build a single process Rust application with a Cargo workspace of two crates, a headless `pass-core` that owns all logic and subprocess work and a `pass-gui` that renders with Slint, driven by a tokio runtime on its own thread, packaged with `cargo-packager` and verified by a three platform GitHub Actions matrix.

**Implementation skills**: `rust-best-practices` (`apollographql/skills`, `.claude/skills/rust-best-practices/`) · `rust-async-patterns` (`wshobson/agents`, `.claude/skills/rust-async-patterns/`) · `rust-testing` (`affaan-m/ecc`, `.claude/skills/rust-testing/`) · `github-actions-templates` (`wshobson/agents`, `.claude/skills/github-actions-templates/`)

## Proposed stack

| Layer | Choice | Reason |
|---|---|---|
| Language | Rust, stable channel, pinned in `rust-toolchain.toml` at the version current when the scaffold runs, which becomes the stated minimum | The only language you chose to own, and the right one for a process driving app that must not leak secret material through a forgotten buffer. |
| UI toolkit | Slint, under its GPLv3 licence option, version pinned | Draws its own widgets, so no webview and no JavaScript engine sits inside a password manager's trust boundary, and the UI is identical on all three platforms. Free under GPLv3 given the app's own licence. |
| Backend and renderer | winit backend with the FemtoVG renderer, software renderer compiled in as fallback, selectable at runtime through `SLINT_BACKEND` | FemtoVG is Slint's default and uses the GPU when there is one; the software fallback means the window still paints inside a virtual machine, over a remote session, or on a runner with no GPU. |
| Application shape | Single process, Cargo workspace: `pass-core` (headless, no Slint dependency) and `pass-gui` (Slint UI only) | Secrets stay in one address space where they can actually be cleared, and the core is testable on Windows and macOS with no display, which is your only real check on those platforms. |
| Concurrency | tokio runtime on a dedicated thread; results returned to the UI through `slint::invoke_from_event_loop` | Every store operation is a child process, and sync and rekeying run long. Timeouts, cancellation, and reading two output streams at once come free instead of being hand written three times. |
| Subprocess layer | `tokio::process::Command`, wrapped in one command layer inside `pass-core` | One place where the bundled tools are started, fed, and read, so the promise about output and exit codes has a single owner. Detail belongs to feature 4. |
| Cryptography and identity | The bundled GPG binary, driven as a child process. No OpenPGP implementation inside the app | The compatibility promise runs in both directions, and GPG's own implementation is the only one guaranteed to agree with the CLI and the mobile clients. A Rust OpenPGP crate would add a cryptography implementation to audit and a new way to disagree. |
| Secret handling | `secrecy` and `zeroize`, with every decrypted value carried in a secret newtype whose `Debug` and `Display` are redacted and whose `Drop` wipes memory | Makes the standing promise a property of the type system rather than a rule people remember. |
| Primary data store | The GPG encrypted store directory itself. No database | The store is the product's data format and it belongs to the wider ecosystem. Any database the app added would be a second source of truth that other clients cannot see. |
| App settings | `directories` for the per platform config location, `serde` with TOML for the file | Readable and editable when a user reports a problem, and kept well away from the store, which must never gain files the app invented. |
| Error handling | `thiserror` in `pass-core`, `anyhow` at the UI boundary | The UI must tell a missing key apart from a wrong passphrase apart from a runtime that failed to start, which needs typed errors underneath. |
| Logging | `tracing` with `tracing-subscriber`, stderr only, no log file unless the user turns one on | The easiest way to keep a decrypted value out of a log is to have no log on disk. Paired with the redacted secret type above. |
| Display strings | One strings module in `pass-core`, values reaching Slint as properties; no literal user facing text in `.slint` files | Satisfies the promise today with no dependency, and moving to Fluent or gettext later touches one module instead of every screen. |
| Testing | Integration tests in `pass-core` driving the real bundled tools against throwaway stores, run on all three platforms; Slint's headless testing backend for the UI | The only honest answer to developing on one platform and shipping three. |
| Packaging | `cargo-packager` | Descends from the most proven bundler in the Rust desktop world, works for a plain Rust binary, and supports the extra resource payload the bundled runtime needs. Detail belongs to feature 14. |
| Target architectures | Windows x86_64, macOS universal (Apple Silicon and Intel in one binary), Linux x86_64 | The runner matrix, the packaging matrix, and the number of bundled runtime variants all follow from this number. Adding arm64 Windows or Linux later is additive; guessing now multiplies feature 2's hardest work. |
| Subprocess text contract | All child process input and output is handled as raw bytes, never `String`. A UTF-8 locale is forced into the bundled environment | Windows console code pages disagree with UTF-8, and entries hold non ASCII content. Bytes in and bytes out is the only contract that can keep feature 5's byte for byte promise; decoding for display is decided there, not here. |
| Core to UI bridge | One typed command enum over a tokio `mpsc` channel, replies on a `oneshot`, and only the reply handler calls `slint::invoke_from_event_loop` | Named once here so twenty features do not each invent their own glue. |
| Source host and CI | GitHub, with a GitHub Actions matrix across Windows, macOS, and Linux | Runner availability is the deciding factor, not preference: without hosted Windows and macOS runners you cannot demonstrate two of your three platforms at all. |
| Telemetry | None, ever | A standing promise of the product, recorded here so no later dependency quietly adds one. |

Layers a normal application would list are absent on purpose: there is no server, no database, no hosting, no authentication service, and no background job system. This is a local application whose only network traffic is a git remote the user asked it to contact.

## Repository and process architecture

```
pass-gui/                 workspace root, GPLv3
  crates/
    pass-core/            headless. No Slint dependency, no UI types.
                          Owns: the command layer, the store model,
                          secret types, settings, the strings module.
    pass-gui/             Slint UI only. Depends on pass-core.
                          Owns: .slint files, the window, event wiring.
  .github/workflows/      three platform matrix
```

Rules the build must hold to:

- `pass-core` never depends on `pass-gui` or on Slint, and compiles and tests with no display present. This is what makes Windows and macOS verifiable.
- Every call to a bundled tool goes through the command layer in `pass-core`. No `Command` is constructed anywhere else, including in `pass-gui`.
- Decrypted material is only ever held in the secret newtype. It is never formatted into a string for display without an explicit reveal, never written to a temporary file, and never passed to `tracing`.
- The tokio runtime owns one thread and is never awaited from the Slint event loop. Results cross back through `slint::invoke_from_event_loop`. Nothing blocking runs on the UI thread.
- Every user facing string comes from the strings module in `pass-core`.
- The process refuses to produce a crash dump. On startup `RLIMIT_CORE` is set to zero on Unix and Windows Error Reporting is suppressed for the process. Every decrypted secret lives in one address space by design, so a dump is a plaintext write to disk that the secret type cannot prevent.
- Closing the window signals cancellation to the runtime and waits for in flight store operations to reach a safe point, with a hard timeout, before the process exits. No GPG child is orphaned and no write is abandoned midway. Per operation atomicity is owned by features 10 and 19; not stranding them is owned here.

## Consequences

**Positive**:

- A decrypted secret crosses exactly one boundary, the pipe from the bundled GPG process into `pass-core`, and then stays in a single Rust address space where it can be wiped. It never enters a browser engine or a JavaScript runtime and is never serialised for a renderer. That narrowing is the main reason Slint beat the more mature Tauri.
- Nothing to install stays true on Linux. Tauri would have needed system webkit2gtk present, which pushes directly against the promise the product is built on.
- The UI renders identically everywhere, so a screen that is right on your Arch machine is right on Windows, which matters enormously when a runner is your only Windows check.
- The headless core makes correctness on two untouchable platforms genuinely testable rather than nominally tested.
- GPLv3 turns the licensing of a bundled GPL toolchain from an argument into a sentence, and makes Slint free at the same time.

**Negative / tradeoffs**:

- Slint has the smallest community of the four options considered. No Agent Skill for it exists, answers to unusual questions are thin, and you will read its source and its docs more than you would with a web based toolkit.
- The `.slint` markup language is a new language to learn, and none of that knowledge transfers anywhere else.
- Accessibility is a real commitment rather than a free one. Windows Narrator support is confirmed, but AccessKit's VoiceOver and Orca backends are less proven than plain HTML, and HTML would have been the safer choice for the screen reader promise.
- No bundler arrives free. Choosing Tauri would have handed you packaging; here `cargo-packager` is separate work that has to be made to carry a large runtime payload.
- GPLv3 forecloses distribution through the Apple App Store, whose terms conflict with it. macOS delivery has to be a signed disk image outside the store.
- tokio brings an async runtime and a thread boundary. One accidental blocking call in the wrong place freezes the window, and that class of bug is easy to write and unpleasant to find.
- Continuous integration cannot click. A visual or interaction regression that only shows up under a human's hands on Windows will reach a user before it reaches you.

**Neutral**:

- Slint sits on winit, so `arboard` for the clipboard in feature 9 and `global-hotkey` for the quick access window in feature 16 are the natural candidates. Neither is verified against this stack yet: `arboard` on Wayland has historically been partial, and `global-hotkey` must deliver events without owning the event loop, which Slint owns. Both are flagged in Follow-up rather than assumed.
- `.slint` files compile through a build script, so the build has a code generation step from the start.
- The workspace split means a small amount of plumbing to move data between the core and the UI that a single crate would not need.

## Follow-up

- [ ] No Agent Skill exists for Slint. The registry was searched on 2026-08-20 across Slint, Rust, tokio, `cargo-packager`, and GitHub Actions, and Slint returned nothing relevant, only ESLint and web accessibility matches. Consider writing a project local skill capturing Slint conventions once the first screens exist, so later features build idiomatically rather than by imitation.
- [ ] The four installed skills (`rust-best-practices`, `rust-async-patterns`, `rust-testing`, `github-actions-templates`) are not yet recorded in root `AGENTS.md`; these apply to every file in the project and belong at root level.
- [ ] `trailofbits/skills@cargo-fuzz` was offered and not installed. Record it on root `AGENTS.md`'s `Declined:` line so it is not offered again, and reconsider at feature 5, where the entry body parser is exactly the kind of code fuzzing is for.
- [ ] Verify screen reader behaviour on all three platforms during the scaffold, not at the end. Narrator is confirmed by the landscape check; VoiceOver and Orca are the unproven half of the accessibility promise and finding a gap late would be expensive.
- [ ] Confirm `cargo-packager` handles a large resource payload before feature 14 commits to it. The bundled runtime is heavier than anything a normal Rust app ships.
- [ ] GPLv3 conflicts with Apple App Store terms. Plan macOS delivery as a signed and notarized disk image outside the store, which feeds the deferred code signing item.
- [ ] Decide whether the command layer needs a pseudo terminal (`portable-pty`) for the GPG passphrase prompt, or whether loopback pinentry with a passphrase file descriptor is enough. Owned by feature 4, flagged here because it is the one subprocess question this stack decision deliberately did not settle.
- [ ] Verify `arboard` for the clipboard under Wayland, and verify `global-hotkey` alongside Slint's owned event loop, before features 9 and 16 depend on them. Both were assumed available; neither was checked.
- [ ] Decide how the app finds a user supplied GPG for the escape hatch in feature 18. Looking on the path is the Unix answer and does not work on Windows, where Gpg4win records its location in the registry. Owned by feature 18, flagged here because this spec asserted the escape hatch exists without naming a discovery mechanism.
- [ ] Version pinning policy, to apply at scaffold time rather than guess now: the scaffold pins whatever Rust stable and Slint release are current on the day it runs, that Rust version becomes the stated minimum supported version, and every later bump is its own deliberate commit rather than a surprise on a runner you cannot debug.

## Rationale

Reasoning, the options weighed, and the landscape evidence: see [rationale.md](rationale.md).
