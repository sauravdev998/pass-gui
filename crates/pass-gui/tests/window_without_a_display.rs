//! Driving the real window with no display attached.
//!
//! This is the only check that covers the whole path in one go: a button
//! pressed, a request crossing to the core's thread, an answer crossing back
//! through `invoke_from_event_loop`, and the window's properties changing. It
//! runs on Linux, Windows, and macOS the same way, which is the point, because
//! two of those are platforms nobody here develops on.
//!
//! It finds the button by its screen reader label rather than by position,
//! so the accessibility wiring is part of what is checked rather than a
//! separate promise made later.
//!
//! Slint's testing backend can only be set up once per process, so this file
//! holds exactly one test.

#![allow(
    clippy::expect_used,
    reason = "a test that cannot set up its subject should fail loudly"
)]

use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use pass_core::{Core, RuntimeLayout, ShutdownOutcome, strings};
use slint::ComponentHandle as _;

#[test]
fn pressing_the_button_reaches_the_core_and_the_answer_reaches_the_window() {
    i_slint_backend_testing::init_integration_test_with_system_time();

    // A directory with no runtime in it: the answer comes back as a plain
    // explanation instead of a crash, which is the behaviour that matters when
    // an install is incomplete.
    let empty = std::env::temp_dir().join("pass-gui-window-test-no-runtime");
    let core = Core::start_with(RuntimeLayout::rooted_at(&empty)).expect("the core starts");
    let core = pass_gui::share(core);
    let ui = pass_gui::build_window(&core).expect("the window is built");

    assert_eq!(ui.get_heading(), strings::SCAFFOLD_HEADING);
    assert_eq!(ui.get_status_text(), strings::RUNTIME_CHECK_IDLE);

    let button = ElementHandle::find_by_accessible_label(&ui, strings::RUNTIME_CHECK_BUTTON)
        .next()
        .expect("the check button is reachable by its screen reader label");
    button.invoke_accessible_default_action();

    // Give the answer somewhere to arrive: the event loop has to be running for
    // `invoke_from_event_loop` to deliver anything.
    let watch = ui.as_weak();
    let poll = slint::Timer::default();
    poll.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(20),
        move || {
            if let Some(ui) = watch.upgrade()
                && !ui.get_checking()
                && ui.get_status_text() != strings::RUNTIME_CHECK_IDLE
            {
                let _ = slint::quit_event_loop();
            }
        },
    );
    let deadline = slint::Timer::default();
    deadline.start(
        slint::TimerMode::SingleShot,
        Duration::from_secs(20),
        || {
            let _ = slint::quit_event_loop();
        },
    );

    slint::run_event_loop_until_quit().expect("the event loop runs");

    assert_eq!(
        ui.get_status_text(),
        strings::RUNTIME_CHECK_FAILED,
        "the window never heard back from the core"
    );
    assert!(
        ui.get_report_text().contains("reinstalling"),
        "the person is not told what to do: {}",
        ui.get_report_text()
    );
    assert!(!ui.get_checking(), "the button was left disabled");

    // The report has to be readable by a screen reader, not just visible. It is
    // reachable here only because it is a text element, whose words become its
    // accessible label. Held as a TextEdit the same words are its accessible
    // *value*, which AT-SPI has nowhere to put, so a screen reader on Linux
    // announced an empty read-only box. This assertion is what stops that
    // coming back.
    assert!(
        ElementHandle::find_by_accessible_label(&ui, &ui.get_report_text())
            .next()
            .is_some(),
        "the report is not reachable by its screen reader label: {}",
        ui.get_report_text()
    );

    let core = core.borrow_mut().take().expect("the core is still here");
    assert_eq!(core.shutdown(), ShutdownOutcome::Clean);
}
