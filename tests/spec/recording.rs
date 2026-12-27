//! Recording a combination (R12, R13, R17 to R19, examples 6 and 8 to 11).

use std::time::Instant;

use keycutter::{
    controller::KeyScan,
    messages::Message,
    model::{KeyCombo, MainKey},
};

use crate::support::{App, combo, id, name, three, win_combo};

fn recording(editing: Option<u32>) -> App {
    let mut app = App::with(three());
    app.controller.start_recording(editing.map(id));
    app
}

fn scan(app: &mut App, keys: &str) {
    app.controller.key_scanned(KeyScan::One(combo(keys)));
}

/// Checks that recording ended with this combination, message and block on Save.
fn assert_ended(app: &App, held: KeyCombo, message: Option<Message>, blocks: bool) {
    let recording = app.controller.recording().expect("a result");
    assert!(!recording.is_active());
    assert_eq!(recording.captured(), Some(held));
    assert_eq!(recording.message(), message.as_ref());
    assert_eq!(recording.blocks_save(), blocks);
}

fn assert_continues(app: &App, message: Option<Message>) {
    let recording = app.controller.recording().expect("a recording");
    assert!(recording.is_active());
    assert_eq!(recording.captured(), None);
    assert_eq!(recording.message(), message.as_ref());
}

#[test]
fn rule_18_the_first_valid_combination_ends_recording() {
    let mut app = recording(None);
    assert_continues(&app, None);
    scan(&mut app, "Ctrl+Alt+K");
    assert_ended(&app, combo("Ctrl+Alt+K"), None, false);
    // Repeats and later keys change nothing.
    scan(&mut app, "Ctrl+Alt+K");
    scan(&mut app, "Ctrl+Alt+J");
    app.controller.modifiers_released();
    assert_ended(&app, combo("Ctrl+Alt+K"), None, false);
}

#[test]
fn rule_18_a_wrong_key_shows_its_message_and_recording_continues() {
    let mut app = recording(None);
    app.controller.key_scanned(KeyScan::NoAllowedKey);
    assert_continues(&app, Some(Message::KeyNotAllowed));
    for keys in ["N", "Shift+N", "F5"] {
        scan(&mut app, keys);
        assert_continues(&app, Some(Message::NeedsCtrlOrAlt));
    }
    // A later valid combination clears the message.
    scan(&mut app, "Ctrl+Alt+K");
    assert_ended(&app, combo("Ctrl+Alt+K"), None, false);
}

#[test]
fn rule_18_two_keys_at_once_are_ignored() {
    let mut app = recording(None);
    app.controller.key_scanned(KeyScan::Several);
    assert_continues(&app, None);
    scan(&mut app, "N");
    app.controller.key_scanned(KeyScan::Several);
    assert_continues(&app, Some(Message::NeedsCtrlOrAlt));
}

#[test]
fn rule_18_example_10_a_reserved_combination_ends_recording() {
    let held = combo("Alt+F4");
    for held in [held, win_combo(false, false, false, MainKey::E)] {
        let mut app = recording(None);
        app.controller.key_scanned(KeyScan::One(held));
        assert_ended(&app, held, Some(Message::Reserved(held)), true);
    }
    assert_eq!(
        Message::Reserved(held).to_string(),
        "Alt+F4 is reserved by Windows. Choose another combination."
    );
}

#[test]
fn rule_18_stopping_forgets_the_recording() {
    let mut app = recording(None);
    scan(&mut app, "Shift+N");
    app.controller.stop_recording();
    assert_eq!(app.controller.recording(), None);
    scan(&mut app, "Ctrl+Alt+K");
    app.controller.modifiers_released();
    assert_eq!(app.controller.recording(), None);
}

#[test]
fn rule_13_a_duplicate_ends_recording_unless_it_is_the_edited_one() {
    let held = combo("Ctrl+Alt+N");
    let used = Message::UsedBy {
        combo: held,
        name: name("Notes"),
    };
    for editing in [None, Some(2)] {
        let mut app = recording(editing);
        scan(&mut app, "Ctrl+Alt+N");
        assert_ended(&app, held, Some(used.clone()), true);
    }
    let mut app = recording(Some(1));
    scan(&mut app, "Ctrl+Alt+N");
    assert_ended(&app, held, None, false);
}

#[test]
fn rule_19_example_6_a_registered_combination_opens_nothing_while_recording() {
    let mut app = recording(None);
    app.press("Ctrl+Alt+N", Instant::now());
    let held = combo("Ctrl+Alt+N");
    let used = Message::UsedBy {
        combo: held,
        name: name("Notes"),
    };
    let text = "Ctrl+Alt+N is already used by your shortcut \"Notes\".";
    assert_eq!(used.to_string(), text);
    assert_ended(&app, held, Some(used), true);
    // Nothing was switched off and nothing was opened.
    assert_eq!(app.calls(), []);
    // After the recording it opens its program again.
    app.press("Ctrl+Alt+N", Instant::now());
    assert_eq!(app.world().launches.len(), 1);
}

#[test]
fn rule_12_example_9_a_common_combination_warns_and_can_be_saved() {
    let mut app = recording(None);
    scan(&mut app, "Ctrl+S");
    let warning = Message::CommonInPrograms(combo("Ctrl+S"));
    assert_ended(&app, combo("Ctrl+S"), Some(warning), false);
    assert_eq!(app.world().layout_reads, 0);
}

#[test]
fn rule_12_example_11_a_character_key_warns_and_reads_the_layout_once() {
    let mut app = recording(None);
    app.world_mut()
        .typed
        .insert((MainKey::Digit4, false), '\u{20ac}');
    scan(&mut app, "Ctrl+Alt+4");
    let warning = Message::TypesCharacter {
        combo: combo("Ctrl+Alt+4"),
        character: '\u{20ac}',
    };
    assert_ended(&app, combo("Ctrl+Alt+4"), Some(warning), false);
    assert_eq!(app.world().layout_reads, 1);

    // Shift is passed on: this layout types nothing with it.
    app.controller.start_recording(None);
    scan(&mut app, "Ctrl+Alt+Shift+4");
    assert_ended(&app, combo("Ctrl+Alt+Shift+4"), None, false);
}

#[test]
fn rule_14_the_layout_is_not_read_when_there_is_a_problem() {
    let mut app = recording(None);
    app.world_mut().typed.insert((MainKey::N, false), 'n');
    scan(&mut app, "Ctrl+Alt+N");
    assert_eq!(app.world().layout_reads, 0);
}

#[test]
fn rule_17_example_8_no_key_arrived() {
    let mut app = recording(None);
    app.controller.modifiers_released();
    assert_continues(&app, Some(Message::NoKeyArrived));
    scan(&mut app, "Ctrl+Alt+K");
    assert_ended(&app, combo("Ctrl+Alt+K"), None, false);
}

#[test]
fn rule_17_a_key_that_arrived_keeps_its_own_message() {
    let mut app = recording(None);
    app.controller.key_scanned(KeyScan::NoAllowedKey);
    app.controller.modifiers_released();
    assert_continues(&app, Some(Message::KeyNotAllowed));
    // It counted for that press of the modifiers only.
    app.controller.modifiers_released();
    assert_continues(&app, Some(Message::NoKeyArrived));
}

#[test]
fn rule_17_a_key_pressed_before_the_modifiers_does_not_hide_m12() {
    let mut app = recording(None);
    // N alone: M5, and no modifier is held or released.
    scan(&mut app, "N");
    assert_continues(&app, Some(Message::NeedsCtrlOrAlt));
    // Then Ctrl+Alt with a key that another program takes: nothing arrives.
    app.controller.modifiers_released();
    assert_continues(&app, Some(Message::NoKeyArrived));
}

#[test]
fn rule_17_nothing_is_said_when_not_recording() {
    let mut app = App::with(three());
    assert_eq!(app.controller.modifiers_released(), []);
    assert_eq!(app.controller.key_scanned(KeyScan::NoAllowedKey), []);
    assert_eq!(app.controller.recording(), None);
}

#[test]
fn rule_17_a_refused_key_or_two_keys_do_not_hide_a_later_m12() {
    for (first, message) in [
        (KeyScan::NoAllowedKey, Some(Message::KeyNotAllowed)),
        (KeyScan::Several, None),
    ] {
        let mut app = recording(None);
        // The screen reports the release at once when Ctrl and Alt were not held.
        app.controller.key_scanned(first);
        app.controller.modifiers_released();
        assert_continues(&app, message);
        // Then a combination that another program takes: only the release arrives.
        app.controller.modifiers_released();
        assert_continues(&app, Some(Message::NoKeyArrived));
    }
}

#[test]
fn rule_17_several_wrong_keys_in_one_press_count_once() {
    let mut app = recording(None);
    app.controller.key_scanned(KeyScan::NoAllowedKey);
    app.controller.key_scanned(KeyScan::NoAllowedKey);
    app.controller.key_scanned(KeyScan::Several);
    app.controller.modifiers_released();
    assert_continues(&app, Some(Message::KeyNotAllowed));
    app.controller.modifiers_released();
    assert_continues(&app, Some(Message::NoKeyArrived));
}

#[test]
fn rule_17_a_new_recording_does_not_remember_an_earlier_key() {
    let mut app = recording(None);
    app.controller.key_scanned(KeyScan::NoAllowedKey);
    app.controller.stop_recording();
    app.controller.start_recording(None);
    assert_continues(&app, None);
    app.controller.modifiers_released();
    assert_continues(&app, Some(Message::NoKeyArrived));
}
