# Scope: pass GUI

A native desktop client for `pass`, the standard Unix password manager, on Windows, macOS, and Linux. It is a self contained app: it carries `pass` itself and everything that script needs, so a person who does not use a terminal installs one thing and it works. It is a careful window onto a directory of GPG encrypted files, and it aims to leave the store exactly as interoperable as it found it.

**Build approach:** Tracer Bullet (prove the whole pipe works end to end before building any part of it fully).
**Workflow:** Beta (after `/develop`, run `/check verify` then `/test`). The project default level of rigor. `/architect` is the recommended first stop for a feature with a real decision, but skippable when you already know the build. Any feature can carry its own tag (e.g. `· GA`) to do more or less.

**Standing promises.** These constrain every feature below, so they are stated once here rather than repeated in each section:

- **Nothing to install.** The app ships the real `pass` script and the world it needs to run: a shell, the core tools, `getopt`, `tree`, git, and GPG. It drives that bundled copy, never one it found on the machine, so behavior is identical everywhere. An advanced user can point it at their own GPG instead, but that is the escape hatch, not the normal path.
- **Compatible in both directions.** A store this app writes opens in the `pass` CLI, QtPass, and the mobile clients, and a store any of those wrote opens here.
- **The app keeps its own keyring**, separate from anything else on the machine. That makes bringing a key in and getting a key out load bearing rather than optional, because it is the only thing keeping the promise above true in both directions.
- **Never touch what it does not understand.** Files, folders, and content the app does not recognize are left byte for byte alone, never tidied, reformatted, or dropped.
- **Every write is confirmed.** After the bundled script saves an entry, the app reads it back and compares it to what you meant to save before it reports success.
- **Silent on the network.** The only traffic is to your own git remote, only when you press sync. No telemetry, no analytics, no crash reports, no update checks, and the bundled tools do not reach out either (no key server lookups).
- **Usable without a mouse.** Full keyboard navigation, visible focus, and proper labels for screen readers, built in as each surface is built. English only for now, but strings stay out of the code so translation is possible later.

_These are recommendations to keep your build orderly, not requirements. Skip anything that does not fit: if you already know how to build a feature, use `/develop` and skip `/architect`. You decide when a feature is `done`._

## At a glance

| # | Feature | Phase | Status |
|---|---------|-------|--------|
| 1 | Stack & architecture | Foundation | in-progress |
| 2 | Bundled runtime | Foundation | planned |
| 3 | Coding standards & tooling | Foundation | planned |
| 4 | Command layer | Foundation | planned |
| 5 | Store model & format contract | Foundation | planned |
| 6 | Design system & UI foundation | Foundation | planned |
| 7 | Bring your key in | Slice 1 | planned |
| 8 | Open a store and browse it | Slice 1 | planned |
| 9 | View an entry and copy a field | Slice 1 | planned |
| 10 | Create and edit an entry | Slice 2 | planned |
| 11 | Password generator | Slice 2 | planned |
| 12 | Commit on write | Slice 2 | planned |
| 13 | Rename, move, and delete | Slice 3 | planned |
| 14 | Cross platform build & packaging | Slice 3 | planned |
| 15 | Search across the store | Slice 4 | planned |
| 16 | Quick access window | Slice 4 | planned |
| 17 | Sync with a remote | Slice 5 | planned |
| 18 | Key management & the locked session | Slice 6 | planned |
| 19 | Recipients & rekeying | Slice 6 | planned |
| 20 | First run setup | Slice 6 | planned |
| 21 | One time codes | Slice 7 | planned |

## Foundations

### 1. Stack & architecture
Decide what this app is built with and scaffold a runnable project. The choice is unusually constrained here: one codebase has to feel native on three desktops, and it has to launch and talk to a bundled child process environment on each of them, which rules some options out.
**Done when:** the choice is recorded in a spec, an empty window builds and runs on all three platforms from one source tree, and it can launch a bundled helper process and read its output on each.
_spec [0001](../specs/0001-stack-and-architecture/index.md) · code in `crates/`_
- [x] Decide the stack (spec): `/architect stack & architecture`
- [x] Scaffold from the decision: `/develop stack & architecture`
- [ ] Verify it: `/check verify stack & architecture`
- [x] Test it: `/test stack & architecture`

### 2. Bundled runtime · needs a decision · GA
Assemble the world the `pass` script needs into something that ships: a shell, the core tools, `getopt`, `tree`, git, and GPG, plus the script itself. This is the piece that makes the app independent, and it is the largest new cost of that choice, because Windows has none of these natively. It also carries a licensing question, since these are GPL licensed programs you are redistributing.
**Done when:** a single build produces a runtime layout that runs `pass version` successfully on Windows, macOS, and Linux without anything installed on the machine; the bundled tools find each other rather than anything on the system path; the licence of the app is compatible with what is bundled and the required notices and sources ship with it; and the whole runtime is pinned to known versions rather than whatever the build machine had.
- [ ] Design it (spec): `/architect bundled runtime`

### 3. Coding standards & tooling
Capture the conventions from the real scaffolded project, then install the checks that keep every later slice consistent.
**Done when:** root `AGENTS.md` reflects the actual stack, layout, and the bundled runtime, and lint, format, and the commit hooks run clean on all three platforms.
- [ ] Capture conventions + tooling choices: `/audit`
- [ ] Install the tooling: `/develop tooling`

### 4. Command layer · needs a decision · GA
How the app drives the bundled script: starting it, feeding it input, reading its output and exit codes, getting the passphrase prompt in front of the user, and making sure a decrypted value never reaches disk or a log. Everything else sits on top of this, and it is where the three platforms differ most.
**Done when:** every store operation goes through one layer rather than scattered calls; output and exit codes are turned into real results and real errors instead of text a screen shows raw; the passphrase prompt appears and works on all three platforms; a decrypted value is never written to disk, a temporary file, or a log; and a runtime that failed to start is explained in plain words.
- [ ] Design it (spec): `/architect command layer`

### 5. Store model & format contract · needs a decision · GA
How a directory of encrypted files becomes entries and fields in the app, and the exact rules for what it writes back. The script moves the bytes, but it treats an entry body as opaque text, so the conventions inside it (a password on the first line, key and value lines after) are entirely the app's responsibility, and so is deciding what happens to content it cannot parse.
**Done when:** the read and write rules are written down and cover unparsed content, unknown files, and stores in a location other than the default; a round trip through the app leaves an untouched entry byte for byte identical; and an entry that does not follow the conventions still opens and can be edited without being reshaped.
- [ ] Design it (spec): `/architect store model & format contract`

### 6. Design system & UI foundation · needs a decision
The visual language, layout pieces, and base components, plus the keyboard and focus model. Every screen depends on it, and a password manager is a keyboard heavy app, so the navigation model is part of the foundation rather than a polish pass.
**Done when:** `design.md` covers type, color, spacing, and components; base components handle focus and keyboard use; a screen reader reads them sensibly; and display strings live outside the code.
- [ ] Design it (spec): `/architect design system & UI foundation`

## Slice 1: See a secret

The first working thread, end to end and real: a key brought into the app's own keyring, a store on disk, through the bundled script, into a window, and a secret in your clipboard. This is the walking skeleton, so nothing here is faked.

### 7. Bring your key in · needs a decision · GA
Because the app keeps its own keyring, nothing decrypts until the user's existing secret key is in it. This is the first thing that has to work for anyone who already uses `pass`, which is why it leads the slice rather than sitting in the keys slice later.
**Done when:** an existing secret key can be brought into the app's keyring from a file or from the machine's own keyring; the app says clearly which keys it holds and which one an entry needs; an entry encrypted to an imported key decrypts; and someone with no key yet is told plainly what is missing instead of seeing a failure.
- [ ] Design it (spec): `/architect bring your key in`

### 8. Open a store and browse it
Point the app at a store, at the default location or anywhere else, and see its folders and entries as a tree you can move through.
**Done when:** the default store opens on all three platforms, another location can be chosen and is remembered, the tree matches what is on disk including nested folders, and a missing or empty store says so and tells you what to do next.
- [ ] Build it: `/develop open a store and browse it`

### 9. View an entry and copy a field · needs a decision
Select an entry, decrypt it, and read the password and the other fields, then copy one to the clipboard with the clipboard clearing itself afterwards. The decision is what clearing can honestly promise, since clipboard history features on each platform can keep a copy the app cannot reach.
**Done when:** an entry decrypts and shows its password and fields; the password stays hidden until you reveal it; copying a field works on all three platforms; the clipboard clears on a timer, does not wipe something you copied since, and the app is honest about what it cannot guarantee.
- [ ] Design it (spec): `/architect view an entry and copy a field`

## Slice 2: Change a secret

Thicken the thread so it runs in both directions. Writing is where the compatibility promise is actually kept or broken.

### 10. Create and edit an entry
Add a new entry and change an existing one, editing the password and the key and value fields as real fields rather than raw text, saved through the bundled script and read back to confirm.
**Done when:** a new entry can be created in any folder and an existing one changed; content the app could not parse survives the edit untouched; the saved file opens correctly in a separate `pass` CLI; and a failure part way through leaves the original intact.
- [ ] Build it: `/develop create and edit an entry`

### 11. Password generator
Generate a strong password when creating or rotating an entry, so people are not pasting one in from somewhere else.
**Done when:** the defaults match what `pass generate` produces, symbols can be turned off, length is adjustable, and the generated value goes straight into the entry being edited.
- [ ] Build it: `/develop password generator`

### 12. Commit on write
The bundled script already commits every change when the store is a git repository. The work here is making sure it finds the bundled git rather than nothing at all, and showing the user what it did.
**Done when:** each add, edit, rename, move, and delete produces one commit using the bundled git; a store that is not a repository still works normally; changes already sitting uncommitted before the app opened are not swallowed; and the app can show the commit it just made.
- [ ] Build it: `/develop commit on write`

## Slice 3: Organize and ship

### 13. Rename, move, and delete
Reorganize the store: rename an entry or folder, move things between folders, and delete what you no longer need, with the same read back confirmation and commits.
**Done when:** entries and folders can be renamed, moved, and deleted; a delete asks first and cannot be triggered by accident; each operation commits; and moving an entry into a folder encrypted to different keys is either handled correctly or clearly refused.
- [ ] Build it: `/develop rename, move, and delete`

### 14. Cross platform build & packaging · needs a decision
Turn the source tree plus the bundled runtime into something a person who does not use a terminal can install, on each of the three platforms, from an automated and repeatable build. This is heavier than usual packaging because the package carries a working Unix environment inside it.
**Done when:** one pipeline run produces an installable package for Windows, macOS, and Linux, each containing the pinned runtime; each installs and launches on a clean machine with nothing else on it; the required licence notices and sources are included; and the build is reproducible rather than something done by hand.
- [ ] Design it (spec): `/architect cross platform build & packaging`

## Slice 4: Find it fast

### 15. Search across the store
Find an entry by typing part of its name, instead of walking the folder tree. Names and folder paths only; the app never decrypts everything to search inside entries.
**Done when:** typing filters the tree live, matches show enough path to tell similar names apart, results are reachable by keyboard alone, and nothing is decrypted to produce them.
- [ ] Build it: `/develop search across the store`

### 16. Quick access window · needs a decision
A global hotkey opens a small search box anywhere on the desktop; you find an entry, copy a field, and it disappears. This is what turns the app from something you visit into something you use. The decision is how a global hotkey is registered on each platform, and what the window is allowed to do while the app is locked.
**Done when:** one hotkey opens it on all three platforms, it searches and copies without touching the main window, escape dismisses it cleanly, and its behavior while locked is deliberate rather than accidental.
- [ ] Design it (spec): `/architect quick access window`

## Slice 5: Sync

### 17. Sync with a remote · needs a decision
One button that brings the store up to date with your git remote and sends your own changes, using the bundled git. The decisions are how remote credentials are handled when the app carries its own git, and what it shows when it cannot merge.
**Done when:** sync pulls and pushes in one action, says plainly what it did, refuses to lose local changes, explains an authentication failure in a way a person can act on, shows a conflict clearly rather than silently picking a side, and works with common remote setups without the user configuring anything outside the app.
- [ ] Design it (spec): `/architect sync with a remote`

## Slice 6: Keys and setup

The heaviest slice. Until here the app only borrows a key you already had; from here it makes and holds its own, which is a different level of responsibility, and it is the point where getting a key back out stops being optional.

### 18. Key management & the locked session · needs a decision · GA
Generate and export keys in the app's own keyring, take the passphrase in the app's own window, and decide how long an unlocked session lasts. Export matters as much as generation here: a key the app made that nobody else has produces entries the `pass` CLI cannot read, which would quietly break the promise this product is built on. This is also where the escape hatch lives for pointing the app at a different GPG.
**Done when:** a key can be generated and exported in a form the CLI and the mobile clients accept; the passphrase is taken in the app and never written to disk; the app locks on demand and after idle time; locking actually clears decrypted material rather than hiding the window; and an advanced user can point the app at their own GPG instead of the bundled one.
- [ ] Design it (spec): `/architect key management & the locked session`

### 19. Recipients & rekeying · needs a decision · GA
Choose which keys a folder is encrypted to, written to `.gpg-id` the way the rest of the ecosystem reads it, and encrypt everything under that folder to the new set when it changes.
**Done when:** recipients can be viewed and changed per folder including nested folders; the `.gpg-id` file matches what the CLI expects; every affected entry is encrypted to the new set and confirmed by reading it back; and an interruption part way through leaves a store that still opens rather than a half converted one.
- [ ] Design it (spec): `/architect recipients & rekeying`

### 20. First run setup
The path for someone with nothing yet: no store, and maybe no key. Create a store, make or bring in a key for it, and offer to put it under version control, all without leaving the app.
**Done when:** a new store can be created on an empty machine and is immediately usable by a separate `pass` CLI; an existing store is offered instead when one is found; someone with an existing key is walked into bringing it in; and nothing in the flow asks the user to install anything.
- [ ] Build it: `/develop first run setup`

## Slice 7: One time codes

### 21. One time codes
Read an `otpauth://` line inside an entry and show the rolling code, the same convention the `pass-otp` extension and the mobile clients already use. The app reads the line and computes the code itself, since it already parses entry bodies and this avoids bundling another extension.
**Done when:** an entry holding an `otpauth://` line shows a live code with its countdown, the code can be copied, entries without one are unaffected, and the line itself is stored exactly as other clients write it.
- [ ] Build it: `/develop one time codes`

## Deferred
Out of scope for the current build pass, kept so the plan stays honest.

- **Code signing & notarization**: installers that do not warn the user, needing paid developer accounts · needs a decision
- **Auto update**: the app updating itself, including the bundled runtime, which is a supply chain surface worth its own hard look · needs a decision · GA
- **Import from other managers**: bring a store in from another password manager · needs a decision
- **Export**: get your whole store out in a portable form, which means writing plaintext secrets to disk · needs a decision · GA
- **History & restore**: browse an entry's past versions from git and put an old one back · needs a decision
- **Snapshot before bulk operations**: a recoverable copy taken before anything touching many files at once
- **Browser integration**: fill credentials into web pages · needs a decision
- **Type the password for you**: focus another window and type into it, fragile on Wayland and macOS · needs a decision
- **System tray or menu bar presence**: stay running quietly with lock and copy one click away
- **Translation**: ship more than English, using the strings already kept out of the code
- **More than one store open at once**: switch between stores without reopening
- **Bundled `pass` extensions**: support the wider extension ecosystem beyond the one time codes handled natively · needs a decision

## Legend

**The decision box.** Every feature carries exactly one, the sub-task whose label ends with `(spec)`. Its wording varies (`Design it (spec)` normally, `Decide the stack (spec)` on Stack & architecture), so skills locate it by that `(spec)` suffix, never by an exact label. Every other box is an execution box and `/architect` never ticks one.

**Feature lifecycle**: the scope updates as a feature moves; each row is what it shows and who sets it:

| State | Set by | The feature shows |
|---|---|---|
| `planned` · needs a decision | `/scope` | one box: `Design it (spec): /architect <feature>` |
| `in-progress` (designed) | **`/architect` at spec capture** | `Design it` ticked; spec linked; `Build it: /develop <feature>` + **2 to 5 milestones**; the tier's closing boxes (`Verify it` Alpha+, `Test it` Beta+, `Review it` + `Document it` GA); any surfaced follow-up enrolled |
| `in-progress` (building) | `/develop` | milestone sub-boxes tick one by one; code pointer filled |
| `in-progress` (verified) | `/check verify` | `Build it` + milestones ticked; `Verify it` ticked |
| `done` | **you, when you decide it is** (any skill sets it when you say so); `/sync` reconciles | boxes you ran ticked, skipped ones marked skipped; the tier's last stage (`Prototype` → after `/develop`; `Alpha` → after `/check verify`; `Beta`/`GA` → after `/test`) is the suggested point to call it done; `/sync` captures conventions |

- **Next step** = the first unticked box (always a command or a tracked milestone).
- **needs a decision** = run `/architect` first; otherwise straight to `/develop` (or `/audit` for standards & tooling). The tag drops once the spec is captured.
- **Atomic build tasks live in the spec's `## Build plan`, not here**: the scope carries only the milestone rollup.
- **Status** `planned` → `in-progress` → `done`, plus `existing` (pre-workflow) and `dropped` (de-scoped, kept for history).
- **Approach tag** beside a heading (e.g. `· Facade`) overrides the project default for that feature; no tag = inherits it.
- **Workflow tier tag** beside a heading (e.g. `· GA`, `· Prototype`) sets that one feature's rigor above or below the project default; no tag inherits the default. It decides the feature's check boxes and each skill's next suggestion.
- **Workflow** (header line) is the project default, what runs after `/develop`: **Prototype** = nothing (trust develop's own build time self check); **Alpha** = `/check verify`; **Beta** = `/check verify` then `/test`; **GA** = adds a fresh model `/check review` then `/document`. A feature built on an unratified decision (an `Assumed` spec) stays flagged, but that never blocks `done`.
- **Pointer line** (`spec <n> · code in <path>`): the spec link added by `/architect`, the code path by `/develop`.
