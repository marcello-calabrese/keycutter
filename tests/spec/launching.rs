//! Opening programs outside a test (R22, R24, examples 13 and 23).

use std::{path::PathBuf, time::Instant};

use keycutter::{
    controller::UiEffect,
    messages::Message,
    model::Binding,
    platform::hotkeys::RefusingHotkeys,
    ports::{AppEvent, HotkeyRegistrar as _, LaunchError, LaunchPurpose, RegisterError},
};

use crate::support::{App, Call, binding, combo, id, name, program, three};

fn drawing() -> Vec<Binding> {
    vec![binding(1, "Drawing", "Ctrl+Alt+D", r"C:\Links\Draw.lnk")]
}

/// Presses the shortcut and reports how opening went.
fn open(app: &mut App, keys: &str, result: Result<(), LaunchError>) -> Vec<UiEffect> {
    app.press(keys, Instant::now());
    let request = app.world().launches.last().cloned().expect("a launch");
    let finished = AppEvent::LaunchFinished { request, result };
    app.controller.handle(finished, Instant::now())
}

#[test]
fn rule_22_one_keypress_asks_for_one_launch() {
    let mut app = App::with(three());
    app.press("Ctrl+Alt+B", Instant::now());
    assert_eq!(app.calls(), [Call::Launch("Browser".to_owned())]);
    let request = app.world().launches[0].clone();
    assert_eq!(request.name, name("Browser"));
    assert_eq!(request.program, program(crate::support::FIREFOX));
    assert_eq!(request.purpose, LaunchPurpose::Normal);
    // Pressed twice quickly: asked twice (SPEC.md 5.2).
    app.press("Ctrl+Alt+B", Instant::now());
    assert_eq!(app.world().launches.len(), 2);
}

#[test]
fn rule_24_success_and_declined_show_nothing() {
    for result in [Ok(()), Err(LaunchError::Declined)] {
        let mut app = App::with(three());
        assert_eq!(open(&mut app, "Ctrl+Alt+N", result), []);
    }
}

#[test]
fn rule_24_each_failure_opens_the_window_with_its_message() {
    let path = r"C:\Links\Draw.lnk";
    for (error, text) in [
        (
            LaunchError::NotFound,
            format!("\"Drawing\" could not open because its program was not found: {path}"),
        ),
        (
            LaunchError::AccessDenied,
            format!("\"Drawing\" could not open because Windows denied access to: {path}"),
        ),
        (
            LaunchError::Other(193),
            format!("\"Drawing\" could not open its program (Windows error 193): {path}"),
        ),
        (
            // Example 23.
            LaunchError::LinkTargetMissing(PathBuf::from(r"C:\Apps\draw.exe")),
            "\"Drawing\" could not open. The Windows shortcut file Draw.lnk points to \
             something that was not found: C:\\Apps\\draw.exe"
                .to_owned(),
        ),
    ] {
        let mut app = App::with(drawing());
        let effects = open(&mut app, "Ctrl+Alt+D", Err(error));
        let [UiEffect::ShowWindow, UiEffect::ShowBanner(message)] = &effects[..] else {
            panic!("unexpected effects: {effects:?}");
        };
        assert_eq!(message.to_string(), text);
    }
}

#[test]
fn edge_5_2_a_failure_after_the_shortcut_was_deleted_still_shows() {
    let mut app = App::with(drawing());
    app.press("Ctrl+Alt+D", Instant::now());
    let request = app.world().launches[0].clone();
    app.controller.delete(id(1));
    let result = Err(LaunchError::NotFound);
    let finished = AppEvent::LaunchFinished { request, result };
    let effects = app.controller.handle(finished, Instant::now());
    let message = Message::ProgramNotFound {
        name: name("Drawing"),
        path: PathBuf::from(r"C:\Links\Draw.lnk"),
    };
    assert!(effects.contains(&UiEffect::ShowBanner(message)));
}

#[test]
fn startup_6_7_the_stand_in_registrar_refuses_with_its_code() {
    let mut registrar = RefusingHotkeys(1400);
    let result = registrar.register(combo("Ctrl+Alt+N"));
    assert_eq!(result, Err(RegisterError::Other(1400)));
}
