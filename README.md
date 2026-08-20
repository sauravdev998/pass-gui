# pass GUI

A native desktop client for [`pass`](https://www.passwordstore.org/), the standard Unix
password manager, for Windows, macOS, and Linux.

The app carries `pass` and everything that script needs, so there is nothing to install
alongside it, and it leaves a store exactly as interoperable as it found it: what this
app writes opens in the `pass` CLI, QtPass, and the mobile clients.

## Where things are

```
crates/
  pass-core/   Everything with no screen attached: the command layer that starts the
               bundled tools, the type decrypted material lives in, the words the app
               shows, and the thread the work runs on. No Slint dependency, and it
               compiles and tests with no display.
  pass-gui/    The window. Slint markup in ui/, drawing and event wiring only.
docs/
  scope/       What is being built, and what is next.
  specs/       Why it is built this way. Spec 0001 is the stack and architecture.
```

## Running it

You need the pinned Rust toolchain, which `rustup` installs by itself from
`rust-toolchain.toml` the first time you build.

```sh
cargo run -p pass-gui        # open the window
cargo test --workspace       # everything, including the tests that need no display
cargo clippy --workspace --all-targets -- -D warnings
```

Two environment variables are worth knowing:

- `PASS_GUI_RUNTIME` points the app at a bundled runtime somewhere other than the
  directory holding the executable.
- `PASS_GUI_LOG` sets logging (`debug`, `info`, and so on). Logs go to standard error
  and never to a file, on purpose.
- `SLINT_BACKEND=winit-software` draws without a GPU, for a virtual machine or a
  remote session.

## What works today

The scaffold: a window that opens, and a button that asks the core to start a bundled
helper, feed it bytes, and read back its output and exit code on the platform you are
running. That is the whole pipe every later feature sits on. The real bundled runtime
(a shell, the core tools, git, GPG, and the `pass` script) arrives with feature 2, and
replaces the helper.

## Licence

GPLv3. See [LICENSE](LICENSE). The app is licensed this way because it carries GPL
licensed programs, and because Slint is free to use under those terms.
