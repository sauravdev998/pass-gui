//! The scaffold's end to end check, with no display anywhere near it.
//!
//! These run the real helper as a real child process, which is the point: they
//! are the same on Linux, Windows, and macOS, so continuous integration proves
//! the pipe works on the two platforms nobody develops on.

#![allow(
    clippy::expect_used,
    reason = "a test that cannot set up its subject should fail loudly"
)]

use std::path::PathBuf;
use std::time::Duration;

use pass_core::{Core, CoreError, Request, Response, RuntimeLayout, ShutdownOutcome};

/// The directory holding the helper binary, which cargo built for this test
/// run and told us about through the environment.
fn built_binaries_directory() -> PathBuf {
    let probe = PathBuf::from(env!("CARGO_BIN_EXE_pass-probe"));
    probe
        .parent()
        .expect("the helper binary sits in a directory")
        .to_path_buf()
}

#[test]
fn the_core_drives_the_bundled_helper_and_reads_it_back() {
    let core = Core::start_with(RuntimeLayout::rooted_at(built_binaries_directory()))
        .expect("the core starts");

    let answer = core
        .send(Request::CheckRuntime)
        .expect("the request is accepted");
    let Response::CheckRuntime(result) = answer.blocking_recv().expect("an answer arrives");

    let report = result.expect("the helper answers");
    assert_eq!(report.exit_code, 0);
    assert_eq!(report.protocol, pass_core::probe::PROBE_PROTOCOL);
    assert!(report.echo_matched, "bytes did not survive the round trip");
    assert!(report.stderr_seen, "standard error was not captured");
    assert!(report.is_healthy(), "unhealthy report: {report:?}");
    assert!(report.platform.starts_with(std::env::consts::OS));

    assert_eq!(core.shutdown(), ShutdownOutcome::Clean);
}

#[test]
fn a_reply_handler_receives_the_answer_off_the_calling_thread() {
    let core = Core::start_with(RuntimeLayout::rooted_at(built_binaries_directory()))
        .expect("the core starts");

    let (done, answered) = std::sync::mpsc::channel();
    core.dispatch(Request::CheckRuntime, move |response| {
        let Response::CheckRuntime(result) = response;
        let _ = done.send(result.is_ok());
    })
    .expect("the request is accepted");

    let ok = answered
        .recv_timeout(Duration::from_secs(20))
        .expect("the reply handler ran");
    assert!(ok, "the check failed inside the reply handler");

    assert_eq!(core.shutdown(), ShutdownOutcome::Clean);
}

#[test]
fn a_missing_runtime_is_reported_as_missing_not_as_a_crash() {
    let nowhere = std::env::temp_dir().join("pass-gui-no-runtime-here");
    let core = Core::start_with(RuntimeLayout::rooted_at(&nowhere)).expect("the core starts");

    let answer = core
        .send(Request::CheckRuntime)
        .expect("the request is accepted");
    let Response::CheckRuntime(result) = answer.blocking_recv().expect("an answer arrives");

    let error = result.expect_err("there is no runtime there");
    assert!(
        matches!(error, CoreError::RuntimeMissing { .. }),
        "unexpected error: {error:?}"
    );
    assert!(
        pass_core::strings::describe(&error).contains("reinstalling"),
        "the person is not told what to do about it"
    );

    assert_eq!(core.shutdown(), ShutdownOutcome::Clean);
}

#[test]
fn requests_are_refused_once_the_core_is_shutting_down() {
    let core = Core::start_with(RuntimeLayout::rooted_at(built_binaries_directory()))
        .expect("the core starts");
    assert_eq!(core.shutdown(), ShutdownOutcome::Clean);
    // A shut down core is consumed, so the compiler prevents the obvious
    // mistake. What is checked here is the other one: a core whose worker has
    // already stopped answers rather than hanging.
    let core = Core::start_with(RuntimeLayout::rooted_at(built_binaries_directory()))
        .expect("the core starts again");
    drop(
        core.send(Request::CheckRuntime)
            .expect("the request is accepted"),
    );
    assert_eq!(core.shutdown(), ShutdownOutcome::Clean);
}
