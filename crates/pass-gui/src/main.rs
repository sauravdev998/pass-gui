//! Starting the app: harden the process, start the core, open the window, and
//! stop everything in order when the window closes.

// The window is the product; a console behind it on Windows is not.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use anyhow::Context as _;
use pass_core::{Core, ShutdownOutcome, strings};
use pass_gui::{build_window, install_logging, share};
use slint::ComponentHandle as _;

fn main() -> anyhow::Result<()> {
    // Before anything else: a crash must not be allowed to write this process's
    // memory to disk, because every decrypted secret will live in it.
    let hardened = pass_core::hardening::refuse_crash_dumps();
    install_logging();

    let core = share(Core::start().context("starting the pass-gui core")?);
    let ui = build_window(&core)?;
    if !hardened {
        ui.set_status_text(strings::HARDENING_UNAVAILABLE.into());
    }

    ui.run().context("running the main window")?;

    // The window is gone. Give whatever is still running a chance to reach a
    // safe point before the process ends, so no bundled tool is orphaned and no
    // write is abandoned midway.
    if let Some(core) = core.borrow_mut().take() {
        match core.shutdown() {
            ShutdownOutcome::Clean => tracing::debug!("core stopped cleanly"),
            ShutdownOutcome::TimedOut => {
                tracing::warn!("core did not stop within its grace period; work was cancelled");
            }
        }
    }

    Ok(())
}
