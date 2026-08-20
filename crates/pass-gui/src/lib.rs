//! The window.
//!
//! This crate draws and nothing else (spec 0001). It holds no store logic, it
//! constructs no child process, and it never blocks: work goes to `pass-core`
//! over a channel, and the answer comes back through the one reply handler
//! below, which is the only place in the app that touches the Slint event loop
//! from another thread.
//!
//! The wiring lives in a library rather than in `main.rs` so the window can be
//! built and driven by tests with no display attached, which is the only way
//! Windows and macOS get checked at all.

use std::cell::RefCell;
use std::rc::Rc;

use anyhow::Context as _;
use pass_core::{Core, CoreError, Request, Response, strings};
use slint::{ComponentHandle as _, SharedString};

/// The window types generated from `ui/main.slint` by the build script.
mod generated {
    // Generated code is not written to this project's standards and cannot be
    // edited; the lints that matter apply to the code around it.
    #![allow(
        clippy::all,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::todo,
        clippy::redundant_clone,
        clippy::needless_collect,
        missing_docs
    )]

    slint::include_modules!();
}

pub use generated::MainWindow;

/// A running core, shared with the window's callbacks and handed back at the
/// end so it can be shut down properly.
///
/// The UI thread is the only thread that ever touches this cell: the core's own
/// thread gets its work through a channel, never through this.
pub type SharedCore = Rc<RefCell<Option<Core>>>;

/// Wrap a core for the window to use.
#[must_use]
pub fn share(core: Core) -> SharedCore {
    Rc::new(RefCell::new(Some(core)))
}

/// Build the window, fill in its words, and wire its one button to the core.
///
/// # Errors
///
/// Fails when the window cannot be created, which on a desktop means the
/// graphics backend would not start.
pub fn build_window(core: &SharedCore) -> anyhow::Result<MainWindow> {
    let ui = MainWindow::new().context("creating the main window")?;

    ui.set_window_title(strings::WINDOW_TITLE.into());
    ui.set_heading(strings::SCAFFOLD_HEADING.into());
    ui.set_subheading(strings::SCAFFOLD_SUBHEADING.into());
    ui.set_check_label(strings::RUNTIME_CHECK_BUTTON.into());
    ui.set_report_label(strings::RUNTIME_REPORT_LABEL.into());
    ui.set_status_text(strings::RUNTIME_CHECK_IDLE.into());
    ui.set_report_text(SharedString::new());

    let held = Rc::clone(core);
    let weak = ui.as_weak();
    ui.on_check_requested(move || {
        let Some(ui) = weak.upgrade() else { return };
        ui.set_checking(true);
        ui.set_status_text(strings::RUNTIME_CHECK_RUNNING.into());

        let reply_to = ui.as_weak();
        let dispatched = held
            .borrow()
            .as_ref()
            .map_or(Err(CoreError::CoreStopped), |core| {
                core.dispatch(Request::CheckRuntime, move |response| {
                    let Response::CheckRuntime(result) = response;
                    // Still on the core's thread. The words are chosen here, and
                    // the only thing that crosses back to the UI thread is text:
                    // no store type, and nothing secret.
                    let (status, report) = match result {
                        Ok(report) => {
                            let status = if report.is_healthy() {
                                strings::RUNTIME_CHECK_PASSED
                            } else {
                                strings::RUNTIME_CHECK_FAILED
                            };
                            (status.to_owned(), strings::describe_probe(&report))
                        }
                        Err(error) => {
                            tracing::warn!(%error, "the runtime check failed");
                            (
                                strings::RUNTIME_CHECK_FAILED.to_owned(),
                                strings::describe(&error),
                            )
                        }
                    };
                    show(reply_to, status, report);
                })
            });

        if let Err(error) = dispatched {
            ui.set_checking(false);
            ui.set_status_text(strings::RUNTIME_CHECK_FAILED.into());
            ui.set_report_text(strings::describe(&error).into());
        }
    });

    Ok(ui)
}

/// Hand a finished result back to the window.
///
/// The one reply handler spec 0001 describes: it runs on the core's thread, and
/// `invoke_from_event_loop` is what moves the work onto the UI thread. Nothing
/// else in this app calls it.
fn show(window: slint::Weak<MainWindow>, status: String, report: String) {
    let posted = slint::invoke_from_event_loop(move || {
        if let Some(ui) = window.upgrade() {
            ui.set_checking(false);
            ui.set_status_text(status.into());
            ui.set_report_text(report.into());
        }
    });
    if posted.is_err() {
        // The event loop has already stopped, which is what happens when the
        // window is closed while a check is running. Nothing to show.
        tracing::debug!("a result arrived after the window closed");
    }
}

/// Logging to standard error only.
///
/// Spec 0001: no log file unless the user asks for one, because the easiest way
/// to keep a decrypted value out of a log is to have no log on disk. Paired
/// with the redacted secret type, which keeps plaintext out of the lines
/// themselves.
pub fn install_logging() {
    use tracing_subscriber::EnvFilter;

    let filter = EnvFilter::try_from_env("PASS_GUI_LOG").unwrap_or_else(|_| EnvFilter::new("warn"));
    let installed = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_target(false)
        .try_init();
    if installed.is_err() {
        tracing::debug!("logging was already set up");
    }
}
