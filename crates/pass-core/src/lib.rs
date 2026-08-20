//! The headless half of pass GUI.
//!
//! Everything the app does to a password store lives here: the command layer
//! that starts the bundled tools, the type decrypted material is carried in,
//! the words shown to a person, and the thread the work runs on. Nothing in
//! this crate depends on Slint or needs a display, which is what makes the app
//! testable on Windows and macOS, the two platforms nobody develops on.
//!
//! Spec 0001 in `docs/specs/0001-stack-and-architecture/` is the decision this
//! layout comes from, and the rules it fixes are:
//!
//! - `pass-core` never depends on `pass-gui` or on Slint.
//! - Every call to a bundled tool goes through [`command::CommandLayer`].
//! - Decrypted material is only ever held in [`secret::SecretBytes`].
//! - Every user facing string comes from [`strings`].

// Tests say what they mean with expect(); the ban on it is about production
// paths, where a panic takes the window down with a secret in memory.
#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

pub mod command;
pub mod error;
pub mod hardening;
pub mod probe;
pub mod runtime;
pub mod secret;
pub mod strings;

pub use command::{CommandLayer, RuntimeLayout, ToolOutput, ToolRun};
pub use error::CoreError;
pub use probe::ProbeReport;
pub use runtime::{Core, Request, Response, ShutdownOutcome};
pub use secret::SecretBytes;
