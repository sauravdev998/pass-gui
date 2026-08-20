//! Typed errors for everything the core does.
//!
//! Spec 0001: `thiserror` here, `anyhow` at the UI boundary. The UI has to tell
//! a missing key apart from a wrong passphrase apart from a runtime that never
//! started, and it cannot do that against a string.

use std::path::PathBuf;
use std::time::Duration;

/// Anything the headless core can fail at.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CoreError {
    /// The bundled runtime is not where it should be. Feature 2 ships it;
    /// until then this is also what you get from a source tree that was never
    /// built.
    #[error("the bundled runtime is missing: no executable at {path}")]
    RuntimeMissing {
        /// Where the core looked.
        path: PathBuf,
    },

    /// The core could not work out where its own executable lives, so it has no
    /// anchor to resolve the runtime against.
    #[error("could not locate this application's own executable")]
    RuntimeUnlocatable(#[source] std::io::Error),

    /// A bundled tool would not start at all.
    #[error("could not start {tool}")]
    ToolStartFailed {
        /// The tool that would not start.
        tool: String,
        /// Why the operating system refused.
        #[source]
        source: std::io::Error,
    },

    /// A bundled tool started but the pipe to or from it broke.
    #[error("lost contact with {tool} while it was running")]
    ToolIoFailed {
        /// The tool being talked to.
        tool: String,
        /// What went wrong on the pipe.
        #[source]
        source: std::io::Error,
    },

    /// A bundled tool ran past its deadline and was killed.
    #[error("{tool} did not finish within {}s and was stopped", timeout.as_secs_f32())]
    ToolTimedOut {
        /// The tool that overran.
        tool: String,
        /// The deadline it missed.
        timeout: Duration,
    },

    /// A bundled tool finished, unhappily.
    #[error("{tool} failed with exit code {code}")]
    ToolFailed {
        /// The tool that failed.
        tool: String,
        /// Its exit code, or -1 when a signal killed it.
        code: i32,
    },

    /// The core's own worker thread or its runtime would not start. Nothing
    /// works after this, so the UI should say so and stop.
    #[error("the core's worker thread could not be started")]
    WorkerStartFailed(#[source] std::io::Error),

    /// The core's worker thread is gone, so nothing can be dispatched to it.
    /// Expected during shutdown, a bug at any other time.
    #[error("the core is shutting down and cannot take more work")]
    CoreStopped,
}

impl CoreError {
    /// Whether retrying the same operation could plausibly work. The UI uses
    /// this to decide between offering a retry and explaining a dead end.
    #[must_use]
    pub fn is_transient(&self) -> bool {
        matches!(self, Self::ToolTimedOut { .. } | Self::ToolIoFailed { .. })
    }
}
