# 0001. Stack and architecture: rationale

Decision and stack: see [index.md](index.md).

## Context

> ⚠️ Premise note: the stack is not the riskiest thing about this project, and treating feature 1 as the hard part would misplace your attention. The hard part is feature 2, assembling a working POSIX shell, coreutils, `getopt`, `tree`, git, and GPG that runs on Windows, where none of it exists natively. No choice made in this spec makes that easier or harder. What this spec can do is make sure feature 1's tracer bullet actually proves the risky path early: the scaffold should launch a trivial bundled stand in binary and read its output on Windows through continuous integration, rather than waiting for the real runtime to exist before anyone learns whether child process handling works there. Prove the pipe with a toy, then feed the real thing through it.

This is a greenfield repository. There is no code, no git history, no `AGENTS.md`, and no prior spec. Everything downstream of this decision, twenty features across seven slices, inherits whatever is chosen here, so the cost of getting it wrong is a rewrite rather than a refactor.

The product constrains the choice unusually tightly. It is a password manager, so a decrypted secret must never reach disk, a log, or any component that is not strictly needed to display it. It carries its own Unix environment, so the application must launch and drive child processes and ship a large binary payload inside its installer on all three desktop platforms. It promises that a user installs one thing and it works, which rules out any framework that expects a runtime component to already be present on the machine. It promises full keyboard use and working screen readers, which is a genuine filter on desktop toolkits rather than a formality. And it promises silence on the network, which means no telemetry, no update check, and no dependency that phones home.

Two facts about the engineer shape the answer as much as the product does. They are willing to own Rust and nothing else, which removes the entire family of stacks whose UI layer is written in TypeScript. And they develop on Linux with no access to Windows or macOS hardware, so continuous integration is not a convenience here, it is the only mechanism by which two thirds of the supported platforms are ever observed. Any architecture that concentrates correctness in code only reachable through a running window is, for this engineer, an architecture that cannot be verified.

The Rust desktop landscape is also genuinely immature in ways that matter. A 2026 survey of Rust GUI libraries found the large majority not production ready, and specifically found that Windows support varies wildly, with several toolkits that work on Linux and macOS simply not working there (basis: the 2026 Rust GUI landscape survey). That is precisely the failure mode this engineer is least equipped to detect, which raises the weight of maturity and platform consistency above the weight of developer comfort.

## Options considered

### Option 1: Slint on a headless Rust core

Slint draws its own widgets and does not embed a browser. The application is a single Rust process split into a headless core crate and a thin UI crate, with tokio driving child processes on its own thread. Packaging is assembled with `cargo-packager`.

**Pros**:
- No webview and no JavaScript engine in the trust boundary; a decrypted secret never crosses an IPC boundary or gets serialised for a renderer.
- No runtime dependency on anything present on the user's machine, so the nothing to install promise holds on all three platforms without qualification.
- Identical rendering everywhere, the most valuable property available when a runner is the only Windows and macOS check.
- Windows Narrator support is confirmed, and accessibility runs through AccessKit rather than being absent (basis: the 2026 Rust GUI landscape survey).
- Three licences including GPLv3, which the app is taking anyway, so it costs nothing (basis: Slint's licensing, royalty free plus GPLv3 plus commercial).

**Cons**:
- The smallest ecosystem of the four, with a bespoke markup language and thin community answers.
- Accessibility on macOS and Linux rests on AccessKit backends that are less proven than HTML.
- Packaging is separate work rather than something the framework hands you.

### Option 2: Tauri v2 with a Rust WASM frontend

The most mature Rust desktop framework, at 2.10.1 as of March 2026, using each platform's system webview for the UI with a Rust backend. The frontend would be written in Rust through Leptos or Dioxus and compiled to WebAssembly, keeping the engineer in one language. Its `externalBin` sidecar mechanism exists precisely to ship extra binaries inside the package (basis: Tauri v2 sidecar and external binary documentation).

**Pros**:
- Clearly the most mature and best documented option, with the largest community.
- `externalBin` plus bundled resources is the most proven answer in the Rust world to exactly this project's bundling problem.
- Real HTML gives the strongest screen reader support of anything considered, by a wide margin.
- Packaging, installers, and updater infrastructure come with the framework.

**Cons**:
- Puts a full browser engine and a JavaScript runtime inside the trust boundary of a password manager, and every decrypted value crosses an IPC boundary as a string to be displayed.
- On Linux it depends on system webkit2gtk being present, which contradicts the product's central promise; bundling it into an AppImage is possible but fragile.
- The UI is still HTML and CSS even when authored in Rust, which is the work the engineer declined.
- A known sharp edge where sidecar stdin does not close automatically, in a project where piping into child processes is the core operation (basis: Tauri sidecar stdin behaviour).

### Option 3: Dioxus desktop

One Rust framework with React style components, rendering through a system webview. Narrator and input method editing are confirmed working, and the project has real momentum and company backing (basis: the 2026 Rust GUI landscape survey).

**Pros**:
- Single framework and single language, with the most comfortable authoring experience of the Rust options.
- Confirmed accessibility and text input handling, which several competitors lack.
- Active development and commercial backing behind it.

**Cons**:
- Carries the same webview trust boundary as Tauri without Tauri's proven external binary bundling, which is the part this project most needs to be dull and reliable.
- Inherits the Linux webview dependency problem in full.
- One published field report describes abandoning it after finding substantial external components impractical to integrate into its view layer. That is a single account and weak evidence on its own, so it did not decide the comparison (basis: a 2025 Rust desktop framework field report).

### Option 4: GTK4 with Relm4

Native GTK widgets driven from Rust, genuinely native on Linux and carrying the best screen reader story on that platform through the mature AT-SPI stack.

**Pros**:
- The strongest Linux accessibility and the most native Linux behaviour of any option.
- A very mature widget toolkit with decades of production use behind it.
- Matches the free software character of a GPLv3 password tool.

**Cons**:
- Shipping GTK inside a Windows or macOS package is the hardest packaging path on this list, and would be attempted by an engineer who can test neither.
- Looks and behaves foreign on both non Linux platforms, which undercuts the goal of feeling native on three desktops.
- Compounds rather than reduces the project's existing hardest problem, which is already about making Unix machinery work on Windows.

### Excluded before comparison

Iced was excluded because it lacks Windows Narrator support and has incomplete accessibility, which directly breaks a standing promise (basis: the 2026 Rust GUI landscape survey). egui was excluded because its text input handling is weak, which is disqualifying for an app that is almost entirely fields and labels, despite its Narrator support. Xilem was excluded because its own team states it is not production ready.

## Rationale

Tauri is the better engineered and better supported framework, and on a normal project it would win comfortably. It loses here on two specific forces from Context. The first is the product's central promise: on Linux a webview means depending on system webkit2gtk, and an application whose entire reason to exist is that a person installs one thing and it works cannot rest on a library that may or may not be on the machine. The second is what the product is. Putting a browser engine and a JavaScript runtime between a decrypted password and the screen means the secret is serialised across an IPC boundary into a component with an enormous attack surface, for a product whose users chose `pass` specifically to avoid that class of thing. Slint's smaller ecosystem is a real cost paid every week; the webview is a structural property paid forever.

The engineer's answer that they will own Rust and nothing else also carries more weight than it might appear to. Recommending Tauri would have meant recommending HTML and CSS authoring in all but name, and a stack an engineer maintains reluctantly is a stack that decays.

The headless core crate is the part of this decision that does the most work, and it is a direct answer to developing on Linux with runners as the only other window. If store logic, subprocess handling, and the format contract live in a crate with no display dependency, then continuous integration can exercise all of it on Windows and macOS with real bundled binaries and real temporary stores. Concentrate that logic behind the UI instead and the only way to test it is to drive a window, which on those two platforms nobody can do. This also happens to be the right structure regardless, but the verification argument is what makes it non negotiable.

tokio over plain threads was chosen because of what the later features actually do rather than what the first one needs. Sync with a remote and rekeying a folder are long operations that must be cancellable and must report progress, and timeouts on child processes are a hard requirement of the command layer. Hand writing cancellation and dual stream reading over threads is a well known way to produce subtle bugs, and it would be written three times. The cost, an async runtime and a thread boundary where a stray blocking call freezes the window, is real and is recorded in Consequences.

Two choices were inferred from the product's standing promises rather than asked. Driving the bundled GPG binary rather than using a Rust OpenPGP crate follows directly from the promise of compatibility in both directions: GPG's own implementation is the only one certain to agree with the CLI and the mobile clients, and a second implementation would add both an interoperability risk and a cryptography implementation to audit. Having no database follows from the store being the data format, owned by an ecosystem rather than by this app.

The remaining picks were made rather than asked, being implementation calls better settled with the full design in view. `secrecy` with `zeroize` over a hand written wrapper, because a secret type whose `Debug` and `Display` are already redacted and whose `Drop` already wipes makes the promise structural instead of remembered, and hand rolling invites one forgotten trait implementation. `thiserror` in the core with `anyhow` at the edge over `anyhow` throughout, because the UI has to distinguish a missing key from a wrong passphrase from a runtime that did not start, and a single opaque error type collapses exactly the distinction the user needs. A pinned toolchain over floating stable, because a compiler bump landing unannounced on a runner you cannot debug is a bad afternoon.

## References

**Project sources**:
- `docs/scope/scope.md`, the standing promises: nothing to install, compatible in both directions, never touch what it does not understand, silent on the network, usable without a mouse. These are the constraints that eliminated Tauri.
- `docs/scope/scope.md`, feature 1's done criteria and the Tracer Bullet build approach.
- Installed community skills: `rust-best-practices`, `rust-async-patterns`, `rust-testing`, `github-actions-templates`.

**Practices & standards**:
- Boring and proven over new and exciting, except where a stated constraint the boring choice cannot meet forces otherwise. This is what the webview dependency did to Tauri.
- Keep secret material in one address space with a type that redacts and zeroizes, rather than relying on discipline.
- Design so the untestable surface is as thin as possible; here, a headless core is what makes two of three platforms verifiable at all.
- Prove the risky path early with a stand in, rather than waiting for the real component to exist.

**Links** (returned and confirmed by the landscape check run on 2026-08-20):
- The Rust GUI Landscape in 2026: https://wrenlearnsrust.com/posts/2026-03-11-rust-gui-landscape-2026.html
- A Field Report for Rust Desktop App Frameworks: https://www.alihilal.com/blog/rust-desktop-ui-frameworks-report.mdx/
- Tauri, Embedding External Binaries: https://v2.tauri.app/develop/sidecar/
- Slint, Backends and Renderers: https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backends_and_renderers/
- Slint, cargo features: https://docs.slint.dev/latest/docs/rust/slint/docs/cargo_features/
- Slint licensing, royalty free licence announcement: https://slint.dev/blog/slint-1.1-released
- Slint licence overview: https://github.com/slint-ui/slint/blob/master/LICENSE.md

## Evidence: the 2026 Rust desktop landscape check

Run on 2026-08-20, before the stack options were presented. Findings that changed the decision:

- Tauri is the most mature option, at v2.10.1 as of March 2026, and its `externalBin` mechanism is purpose built for shipping extra binaries inside an application package. A documented sharp edge is that sidecar stdin does not close automatically, which prevents stdout output when a process waits for more input.
- A 2026 survey of Rust GUI libraries found the large majority not production ready, citing build and setup failures, missing tested features, usability problems, and unmaintained projects. It specifically found Windows support varying wildly, with several toolkits that work on Linux and macOS not working there.
- Accessibility divides the field: Dioxus, Slint, and egui support Windows Narrator; Iced and Floem do not and have incomplete accessibility. Dioxus additionally has confirmed working input method editing.
- Slint offers three licences: a royalty free licence permitting proprietary desktop use but excluding embedded, GPLv3, and a commercial licence.
- Slint defaults to the winit backend with the FemtoVG renderer, with a software renderer also available and backend selection possible at runtime through the `SLINT_BACKEND` environment variable.
- Xilem, from the Druid team, is stated by its own authors to be not production ready.

## Evidence: Agent Skill and MCP registry search

Run on 2026-08-20 across Slint, Rust, tokio, `cargo-packager`, and GitHub Actions.

- **Slint: nothing.** The registry returned only ESLint skills, a fuzzy match on the substring, and web accessibility skills targeting axe and the DOM, which do not apply to a toolkit that draws its own widgets. This is a genuine gap on the least familiar part of the stack.
- **`cargo-packager`: nothing specific.** The nearest results were Tauri dependency tooling and general cargo workflow skills.
- **Installed**: `apollographql/skills@rust-best-practices`, `wshobson/agents@rust-async-patterns`, `affaan-m/ecc@rust-testing`, `wshobson/agents@github-actions-templates`.
- **Offered and not taken**: `trailofbits/skills@cargo-fuzz`, relevant later to feature 5's entry body parser.
- **MCP servers: none relevant.** The application has no database, no external service, and no dashboard, so there is nothing for a server to give live access to. No candidate was invented to fill the panel.
