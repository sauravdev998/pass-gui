//! Every word the app shows a person.
//!
//! Spec 0001: no literal user facing text in `.slint` files. Strings reach the
//! UI as properties set from here, so translating this app later means
//! rewriting one module rather than every screen. English only for now, which
//! is why these are plain constants and not a lookup with a dependency behind
//! it.

use crate::error::CoreError;
use crate::probe::ProbeReport;

/// The window title.
pub const WINDOW_TITLE: &str = "pass";

/// Heading on the scaffold's only screen.
pub const SCAFFOLD_HEADING: &str = "pass GUI";

/// What the scaffold screen is for, in one line.
pub const SCAFFOLD_SUBHEADING: &str =
    "The window runs. Check that it can reach the bundled runtime too.";

/// Label on the button that runs the runtime check.
pub const RUNTIME_CHECK_BUTTON: &str = "Check the bundled runtime";

/// Shown while the check is running.
pub const RUNTIME_CHECK_RUNNING: &str = "Checking…";

/// Shown before anything has been checked.
pub const RUNTIME_CHECK_IDLE: &str = "Not checked yet.";

/// Shown when the check passed.
pub const RUNTIME_CHECK_PASSED: &str = "The bundled runtime answered.";

/// Shown when the check failed.
pub const RUNTIME_CHECK_FAILED: &str = "The bundled runtime did not answer.";

/// Heading over the area holding the check's result. Shown on screen and used
/// as that area's screen reader label.
pub const RUNTIME_REPORT_LABEL: &str = "Runtime check result";

/// Told to the user when crash dumps could not be turned off.
pub const HARDENING_UNAVAILABLE: &str = "This system would not let the app turn off crash dumps. If it crashes, some of its memory could be written to disk.";

/// The runtime check's findings, as lines a person can read.
///
/// Built here rather than in the UI crate because it is display text, and spec
/// 0001 keeps every word the app shows in this module.
#[must_use]
pub fn describe_probe(report: &ProbeReport) -> String {
    let yes_no = |held: bool| if held { "yes" } else { "no" };
    let or_missing = |value: &str| {
        if value.is_empty() {
            "not reported".to_owned()
        } else {
            value.to_owned()
        }
    };
    let lines = [
        format!("Runtime: {}", report.executable.display()),
        format!("Reported platform: {}", or_missing(&report.platform)),
        format!("Reported protocol: {}", or_missing(&report.protocol)),
        format!("Exit code: {}", report.exit_code),
        format!("Bytes came back unchanged: {}", yes_no(report.echo_matched)),
        format!("Diagnostics captured: {}", yes_no(report.stderr_seen)),
        format!(
            "Round trip: {:.1} ms",
            report.elapsed.as_secs_f64() * 1000.0
        ),
    ];
    lines.join("\n")
}

/// Plain words for a core error, with what the person can do about it.
///
/// The error's own `Display` is for logs and developers. This is the sentence a
/// person reads, and it never repeats a path or a tool name without saying what
/// that means.
#[must_use]
pub fn describe(error: &CoreError) -> String {
    match error {
        CoreError::RuntimeMissing { path } => format!(
            "The tools this app carries are not where it expected them ({}). The install looks incomplete; reinstalling should fix it.",
            path.display()
        ),
        CoreError::RuntimeUnlocatable(_) => {
            "This app could not work out where it is installed, so it cannot find the tools it carries.".to_owned()
        }
        CoreError::ToolStartFailed { tool, .. } => format!(
            "The app could not start {tool}, one of the tools it carries. It may have been blocked by security software or removed from the install."
        ),
        CoreError::ToolIoFailed { tool, .. } => {
            format!("The app lost contact with {tool} while it was working. Nothing was changed. Try again.")
        }
        CoreError::ToolTimedOut { tool, timeout } => format!(
            "{tool} took longer than {} seconds and was stopped. Nothing was changed.",
            timeout.as_secs()
        ),
        CoreError::ToolFailed { tool, code } => {
            format!("{tool} stopped with an error (code {code}).")
        }
        CoreError::WorkerStartFailed(_) => {
            "This app could not start its own background worker, so it cannot do anything with a store. Restarting it is the first thing to try.".to_owned()
        }
        CoreError::CoreStopped => "The app is closing, so that was not finished.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn every_error_has_plain_words() {
        let errors = [
            CoreError::RuntimeMissing {
                path: PathBuf::from("/nowhere/gpg"),
            },
            CoreError::ToolFailed {
                tool: "gpg".to_owned(),
                code: 2,
            },
            CoreError::CoreStopped,
        ];
        for error in &errors {
            let described = describe(error);
            assert!(!described.is_empty(), "no plain words for {error:?}");
            assert!(
                described.ends_with('.'),
                "message should read as a sentence: {described}"
            );
        }
    }
}
