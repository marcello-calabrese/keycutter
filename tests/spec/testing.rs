//! Testing a shortcut (R32 to R39, examples 2 and 15). Time is made up, never waited for.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use keycutter::{
    controller::{Status, UiEffect},
    messages::{self, Message},
    ports::{AppEvent, LaunchError, LaunchPurpose, LoadOutcome, RegisterError, TestNumber},
    sorting::SortOrder,
    test_session::{TestSession, TestState, Verdict},
};

use crate::support::{App, Call, NOTEPAD, World, banners, combo, id, name, three};

fn millis(count: u64) -> Duration {
    Duration::from_millis(count)
}

/// A test of Notes that has just started.
fn waiting() -> (App, Instant) {
    let mut app = App::with(three());
    let start = Instant::now();
    app.controller.start_test(id(1), start);
    (app, start)
}

/// Windows answers the latest launch.
fn finish(app: &mut App, result: Result<(), LaunchError>) -> Vec<UiEffect> {
    let latest = app.world().launches.len() - 1;
    finish_launch(app, latest, result)
}

/// Windows answers one launch, counted from 0 in the order they were asked for.
fn finish_launch(app: &mut App, index: usize, result: Result<(), LaunchError>) -> Vec<UiEffect> {
    let request = app.world().launches[index].clone();
    let finished = AppEvent::LaunchFinished { request, result };
    app.controller.handle(finished, Instant::now())
}

fn outcome(app: &App) -> (Verdict, String) {
    match app.controller.test().expect("a test").state() {
        TestState::Finished { verdict, message } => (*verdict, message.to_string()),
        other @ (TestState::Waiting { .. } | TestState::Opening { .. }) => {
            panic!("not finished: {other:?}")
        }
    }
}

fn is_waiting(app: &App) -> bool {
    let test = app.controller.test().expect("a test");
    matches!(test.state(), TestState::Waiting { .. })
}

#[test]
fn rule_35_and_36_example_2_works() {
    let (mut app, start) = waiting();
    app.press("Ctrl+Alt+N", start + millis(4_000));
    assert_eq!(app.calls(), [Call::Launch("Notes".to_owned())]);
    assert_eq!(
        app.world().launches[0].purpose,
        LaunchPurpose::Test(TestNumber(1))
    );
    let state = app.controller.test().unwrap().state().clone();
    assert!(matches!(state, TestState::Opening { .. }));
    let effects = finish(&mut app, Ok(()));
    assert_eq!(banners(&effects), []);
    let text = "The keypress arrived and Windows opened notepad.exe. Key Cutter cannot check \
                that the program's window appeared, so please confirm that you can see it.";
    assert_eq!(outcome(&app), (Verdict::Works, text.to_owned()));
}

#[test]
fn rule_35_the_limit_is_exactly_15_seconds() {
    let (mut app, start) = waiting();
    app.press("Ctrl+Alt+N", start + millis(14_999));
    assert_eq!(app.world().launches.len(), 1);

    let (mut app, start) = waiting();
    app.press("Ctrl+Alt+N", start + millis(15_000));
    assert_eq!(app.world().launches, []);
    let text = Message::NoKeypress.to_string();
    assert_eq!(outcome(&app), (Verdict::DoesNotWork, text));
}

#[test]
fn rule_36_example_15_no_keypress() {
    let (mut app, start) = waiting();
    app.controller.tick(start + millis(14_999));
    assert!(is_waiting(&app));
    app.controller.tick(start + millis(15_000));
    let text = "No keypress arrived in 15 seconds. Try again. If it keeps failing, choose \
                another combination.";
    assert_eq!(outcome(&app), (Verdict::DoesNotWork, text.to_owned()));
    assert_eq!(app.world().launches, []);
    // A tick after the end changes nothing.
    assert_eq!(app.controller.tick(start + millis(16_000)), []);
}

#[test]
fn rule_36_the_program_could_not_be_opened() {
    let start = "The keypress arrived, but the program did not open. \"Notes\" could not open";
    let target = PathBuf::from(r"C:\Apps\draw.exe");
    for (error, cause) in [
        (
            LaunchError::NotFound,
            format!(" because its program was not found: {NOTEPAD}"),
        ),
        (
            LaunchError::AccessDenied,
            format!(" because Windows denied access to: {NOTEPAD}"),
        ),
        (
            LaunchError::Other(193),
            format!(" its program (Windows error 193): {NOTEPAD}"),
        ),
        (
            LaunchError::LinkTargetMissing(target),
            ". The Windows shortcut file notepad.exe points to something that was not found: \
             C:\\Apps\\draw.exe"
                .to_owned(),
        ),
    ] {
        let (mut app, now) = waiting();
        app.press("Ctrl+Alt+N", now);
        let effects = finish(&mut app, Err(error));
        // The result is on the test page, so there is no banner and no new window.
        assert_eq!(banners(&effects), []);
        assert!(!effects.contains(&UiEffect::ShowWindow));
        let text = format!("{start}{cause}");
        assert_eq!(outcome(&app), (Verdict::DoesNotWork, text));
    }
}

#[test]
fn rule_36_a_declined_prompt_is_not_finished() {
    let (mut app, now) = waiting();
    app.press("Ctrl+Alt+N", now);
    finish(&mut app, Err(LaunchError::Declined));
    let text = "The keypress arrived, but the Windows permission prompt was declined, so the \
                program did not open.";
    assert_eq!(outcome(&app), (Verdict::NotFinished, text.to_owned()));
}

fn notes_refused(error: RegisterError) -> App {
    let mut world = World::default();
    world.refused.insert("Ctrl+Alt+N".to_owned(), error);
    let outcome = LoadOutcome::Loaded {
        bindings: three(),
        sort: SortOrder::OldestFirst,
    };
    let app = App::start(outcome, true, world);
    app.forget_calls();
    app
}

#[test]
fn rule_33_and_36_a_combination_that_cannot_be_registered() {
    let keys = combo("Ctrl+Alt+N");
    let other = Message::RegisterFailed {
        combo: keys,
        code: 87,
    };
    for (error, message) in [
        (
            RegisterError::AlreadyInUse,
            Message::TestCombinationInUse(keys),
        ),
        (RegisterError::Other(87), other),
    ] {
        let mut app = notes_refused(error);
        app.controller.start_test(id(1), Instant::now());
        assert_eq!(app.calls(), [Call::Register("Ctrl+Alt+N".to_owned())]);
        let expected = (Verdict::DoesNotWork, message.to_string());
        assert_eq!(outcome(&app), expected);
    }
}

#[test]
fn rule_33_an_unavailable_shortcut_is_registered_again_first() {
    let mut app = notes_refused(RegisterError::AlreadyInUse);
    assert_eq!(app.controller.status(id(1)), Status::Unavailable);
    app.world_mut().refused.clear();
    app.controller.start_test(id(1), Instant::now());
    assert!(is_waiting(&app));
    assert_eq!(app.controller.status(id(1)), Status::Active);
}

#[test]
fn rule_33_an_active_shortcut_is_not_registered_again() {
    let (app, _) = waiting();
    assert_eq!(app.calls(), []);
    assert!(is_waiting(&app));
}

#[test]
fn rule_34_the_countdown_runs_from_15_to_1() {
    let start = Instant::now();
    let test = TestSession::waiting(id(1), TestNumber(1), start);
    for (after, shown) in [
        (0, 15),
        (1, 15),
        (1_000, 14),
        (5_500, 10),
        (13_999, 2),
        (14_000, 1),
        (14_999, 1),
    ] {
        assert_eq!(test.seconds_left(start + millis(after)), Some(shown));
    }
}

#[test]
fn rule_38_other_shortcuts_do_nothing_during_a_test() {
    let (mut app, start) = waiting();
    app.press("Ctrl+Alt+B", start + millis(3_000));
    assert_eq!(app.calls(), []);
    let test = app.controller.test().unwrap();
    assert_eq!(test.seconds_left(start + millis(3_000)), Some(12));
    // The tested one still counts afterwards.
    app.press("Ctrl+Alt+N", start + millis(4_000));
    app.press("Ctrl+Alt+B", start + millis(5_000));
    // A second press while opening does not open it twice.
    app.press("Ctrl+Alt+N", start + millis(5_000));
    assert_eq!(app.calls(), [Call::Launch("Notes".to_owned())]);
}

#[test]
fn rule_39_a_cancelled_test_has_no_result() {
    let (mut app, start) = waiting();
    app.controller.cancel_test();
    assert_eq!(app.controller.test(), None);
    app.controller.tick(start + millis(15_000));
    assert_eq!(app.controller.test(), None);
    // The combination works as usual again.
    app.press("Ctrl+Alt+N", start + millis(16_000));
    let purpose = app.world().launches[0].purpose;
    assert_eq!(purpose, LaunchPurpose::Normal);
}

#[test]
fn rule_39_a_failure_after_cancelling_is_reported_as_outside_a_test() {
    let (mut app, now) = waiting();
    app.press("Ctrl+Alt+N", now);
    app.controller.cancel_test();
    let effects = finish(&mut app, Err(LaunchError::NotFound));
    let message = Message::ProgramNotFound {
        name: name("Notes"),
        path: PathBuf::from(NOTEPAD),
    };
    assert_eq!(
        effects,
        [UiEffect::ShowWindow, UiEffect::ShowBanner(message)]
    );
    assert_eq!(app.controller.test(), None);

    let (mut app, now) = waiting();
    app.press("Ctrl+Alt+N", now);
    app.controller.cancel_test();
    assert_eq!(finish(&mut app, Ok(())), []);
}

#[test]
fn rule_39_an_earlier_launch_does_not_finish_a_test() {
    let mut app = App::with(three());
    let now = Instant::now();
    app.press("Ctrl+Alt+N", now);
    app.controller.start_test(id(1), now);
    finish(&mut app, Ok(()));
    assert!(is_waiting(&app));
}

#[test]
fn rule_39_test_again_starts_a_full_countdown() {
    let (mut app, start) = waiting();
    app.controller.tick(start + millis(15_000));
    let again = start + millis(20_000);
    app.controller.start_test(id(1), again);
    assert!(is_waiting(&app));
    assert_eq!(app.controller.test().unwrap().seconds_left(again), Some(15));
}

#[test]
fn rule_32_a_failed_save_starts_no_test() {
    let mut app = App::with(three());
    app.world_mut().save_fails = true;
    let saved = app.edit(1, "Jotter", "Ctrl+Alt+N", NOTEPAD);
    assert_eq!(saved, Err(Message::SaveFailed));
    assert_eq!(app.controller.test(), None);
}

#[test]
fn rule_36_the_verdict_labels() {
    assert_eq!(messages::WORKS, "Works");
    assert_eq!(messages::DOES_NOT_WORK, "Does not work");
    assert_eq!(messages::NOT_FINISHED, "Not finished");
    assert_eq!(messages::OPENING, "Opening");
    let opening = messages::keypress_received("notepad.exe");
    assert_eq!(opening, "Keypress received. Opening notepad.exe...");
    assert_eq!(messages::test_heading(&name("Notes")), "Test: Notes");
}

fn is_opening(app: &App) -> bool {
    let test = app.controller.test().expect("a test");
    matches!(test.state(), TestState::Opening { .. })
}

/// A test of Notes that was cancelled while opening, and a second one now opening.
fn tested_again() -> App {
    let (mut app, now) = waiting();
    app.press("Ctrl+Alt+N", now);
    app.controller.cancel_test();
    app.controller.start_test(id(1), now);
    app.press("Ctrl+Alt+N", now);
    assert_eq!(app.world().launches.len(), 2);
    app
}

fn not_found() -> Message {
    Message::ProgramNotFound {
        name: name("Notes"),
        path: PathBuf::from(NOTEPAD),
    }
}

#[test]
fn rule_39_the_result_of_a_cancelled_test_does_not_finish_the_next_one() {
    // The first failed: R39 reports it as a banner. The second worked.
    let mut app = tested_again();
    let effects = finish_launch(&mut app, 0, Err(LaunchError::NotFound));
    let expected = [UiEffect::ShowWindow, UiEffect::ShowBanner(not_found())];
    assert_eq!(effects, expected);
    assert!(is_opening(&app));
    assert_eq!(banners(&finish_launch(&mut app, 1, Ok(()))), []);
    assert_eq!(outcome(&app).0, Verdict::Works);

    // The first worked, which says nothing. The second failed, on the test page only.
    let mut app = tested_again();
    assert_eq!(finish_launch(&mut app, 0, Ok(())), []);
    assert!(is_opening(&app));
    let effects = finish_launch(&mut app, 1, Err(LaunchError::NotFound));
    assert_eq!(banners(&effects), []);
    assert!(!effects.contains(&UiEffect::ShowWindow));
    assert_eq!(outcome(&app).0, Verdict::DoesNotWork);
}

#[test]
fn rule_39_the_next_test_may_get_its_result_before_the_cancelled_one() {
    // The second test worked, then the first launch fails: a banner, and the result stays.
    let mut app = tested_again();
    let effects = finish_launch(&mut app, 1, Ok(()));
    assert_eq!(banners(&effects), []);
    let ended = outcome(&app);
    assert_eq!(ended.0, Verdict::Works);
    let effects = finish_launch(&mut app, 0, Err(LaunchError::NotFound));
    let expected = [UiEffect::ShowWindow, UiEffect::ShowBanner(not_found())];
    assert_eq!(effects, expected);
    assert_eq!(outcome(&app), ended);

    // The second test failed, then the first launch works or is declined: nothing.
    for late in [Ok(()), Err(LaunchError::Declined)] {
        let mut app = tested_again();
        let effects = finish_launch(&mut app, 1, Err(LaunchError::AccessDenied));
        assert_eq!(banners(&effects), []);
        let ended = outcome(&app);
        assert_eq!(ended.0, Verdict::DoesNotWork);
        assert_eq!(finish_launch(&mut app, 0, late), []);
        assert_eq!(outcome(&app), ended);
    }
}

#[test]
fn rule_39_a_test_replaced_while_opening_does_not_finish_the_new_one() {
    // Like `tested_again`, without a cancel in between.
    let (mut app, now) = waiting();
    app.press("Ctrl+Alt+N", now);
    app.controller.start_test(id(1), now);
    assert_eq!(finish_launch(&mut app, 0, Ok(())), []);
    assert!(is_waiting(&app));
    app.press("Ctrl+Alt+N", now);
    finish_launch(&mut app, 1, Ok(()));
    assert_eq!(outcome(&app).0, Verdict::Works);
}

#[test]
fn rule_39_a_normal_launch_of_the_same_shortcut_does_not_finish_a_test() {
    for (result, shown) in [
        (Ok(()), vec![]),
        (Err(LaunchError::Declined), vec![]),
        (Err(LaunchError::NotFound), vec![not_found()]),
    ] {
        let mut app = App::with(three());
        let now = Instant::now();
        app.press("Ctrl+Alt+N", now);
        app.controller.start_test(id(1), now);
        app.press("Ctrl+Alt+N", now);
        let effects = finish_launch(&mut app, 0, result);
        assert_eq!(banners(&effects), shown);
        assert!(is_opening(&app));
        finish_launch(&mut app, 1, Ok(()));
        assert_eq!(outcome(&app).0, Verdict::Works);
    }
}

#[test]
fn rule_39_every_test_has_a_new_number() {
    let mut app = notes_refused(RegisterError::AlreadyInUse);
    let now = Instant::now();
    let mut numbers = Vec::new();
    // The first one fails at once, the third is another shortcut's.
    for (shortcut, clear) in [(1, false), (1, true), (2, true), (1, true)] {
        if clear {
            app.world_mut().refused.clear();
        }
        app.controller.start_test(id(shortcut), now);
        numbers.push(app.controller.test().expect("a test").number());
    }
    assert_eq!(numbers, [1, 2, 3, 4].map(TestNumber));
}

#[test]
fn rule_39_a_result_that_came_after_cancelling_is_not_waited_for_again() {
    let (mut app, now) = waiting();
    app.press("Ctrl+Alt+N", now);
    app.controller.cancel_test();
    finish(&mut app, Ok(()));
    app.controller.start_test(id(1), now);
    app.press("Ctrl+Alt+N", now);
    finish(&mut app, Ok(()));
    assert_eq!(outcome(&app).0, Verdict::Works);
}

#[test]
fn rule_39_two_cancelled_tests_are_both_waited_for() {
    let mut app = tested_again();
    app.controller.cancel_test();
    let now = Instant::now();
    app.controller.start_test(id(1), now);
    app.press("Ctrl+Alt+N", now);
    // The two old ones, the later first.
    for index in [1, 0] {
        assert_eq!(
            finish_launch(&mut app, index, Err(LaunchError::Declined)),
            []
        );
        assert!(is_opening(&app));
    }
    finish(&mut app, Ok(()));
    assert_eq!(outcome(&app).0, Verdict::Works);
}

#[test]
fn rule_24_a_cancelled_test_does_not_hide_a_later_normal_failure() {
    let (mut app, now) = waiting();
    app.press("Ctrl+Alt+N", now);
    app.controller.cancel_test();
    // Pressed outside a test, while the first launch is still pending.
    app.press("Ctrl+Alt+N", now);
    let requests = app.world().launches.clone();
    assert_eq!(requests[1].purpose, LaunchPurpose::Normal);
    // Both failures are shown, whichever arrives first.
    for request in [requests[1].clone(), requests[0].clone()] {
        let result = Err(LaunchError::NotFound);
        let finished = AppEvent::LaunchFinished { request, result };
        let effects = app.controller.handle(finished, now);
        assert_eq!(banners(&effects), [not_found()]);
    }
    // Nothing is left over for the next test.
    app.controller.start_test(id(1), now);
    app.press("Ctrl+Alt+N", now);
    finish(&mut app, Ok(()));
    assert_eq!(outcome(&app).0, Verdict::Works);
}

#[test]
fn rule_39_cancelling_while_waiting_leaves_nothing_to_wait_for() {
    let (mut app, now) = waiting();
    app.controller.cancel_test();
    app.controller.start_test(id(1), now);
    app.press("Ctrl+Alt+N", now);
    finish(&mut app, Ok(()));
    assert_eq!(outcome(&app).0, Verdict::Works);
}

#[test]
fn rule_22_a_press_after_a_test_has_ended_opens_the_program_normally() {
    let (mut app, start) = waiting();
    app.controller.tick(start + millis(15_000));
    let ended = outcome(&app);
    app.press("Ctrl+Alt+N", start + millis(15_100));
    assert_eq!(app.world().launches.len(), 1);
    assert_eq!(app.world().launches[0].purpose, LaunchPurpose::Normal);
    // The result on the page stays, also when the program has opened.
    finish(&mut app, Ok(()));
    assert_eq!(outcome(&app), ended);
}
