//! The list, statuses, startup, the tray's texts and the switch (R1 to R4, R46, R50 to
//! R56, R60, R61).

use std::{path::PathBuf, time::Instant};

use keycutter::{
    controller::{Status, UiEffect},
    messages::{self, Message},
    ports::{AppEvent, HotkeyToken, LoadOutcome, RegisterError},
    sorting::SortOrder,
};

use crate::support::{
    App, Call, DRAW, FIREFOX, NOTEPAD, World, banners, binding, id, many, nth_keys, three, tooltips,
};

fn loaded(hidden: bool, world: World) -> App {
    let outcome = LoadOutcome::Loaded {
        bindings: three(),
        sort: SortOrder::OldestFirst,
    };
    App::start(outcome, hidden, world)
}

fn refusing(keys: &[&str]) -> World {
    let mut world = World::default();
    for key in keys {
        let refusal = RegisterError::AlreadyInUse;
        world.refused.insert((*key).to_owned(), refusal);
    }
    world
}

#[test]
fn rule_1_and_2_shortcuts_stay_in_the_order_of_creation() {
    let mut app = App::with(Vec::new());
    assert_eq!(app.add("Zebra", "Ctrl+Alt+Z", NOTEPAD), Ok(1));
    assert_eq!(app.add("Apple", "Ctrl+Alt+A", FIREFOX), Ok(2));
    assert_eq!(app.add("Mango", "Ctrl+Alt+M", DRAW), Ok(3));
    assert_eq!(app.shown(), ["Zebra", "Apple", "Mango"]);
    app.edit(1, "Yak", "Ctrl+Alt+Y", DRAW).unwrap();
    assert_eq!(app.shown(), ["Yak", "Apple", "Mango"]);
    let expected = [
        binding(1, "Yak", "Ctrl+Alt+Y", DRAW),
        binding(2, "Apple", "Ctrl+Alt+A", FIREFOX),
        binding(3, "Mango", "Ctrl+Alt+M", DRAW),
    ];
    assert_eq!(app.controller.bindings(), expected);
    let saved = app.world().file.clone().unwrap();
    assert_eq!(saved, (expected.to_vec(), SortOrder::OldestFirst));
}

#[test]
fn rule_3_the_101st_shortcut_is_refused() {
    let mut app = App::with(many(99));
    assert!(!app.controller.is_full());
    app.add("The last", &nth_keys(99), NOTEPAD).unwrap();
    assert!(app.controller.is_full());
    app.forget_calls();
    let refused = app.add("Too many", &nth_keys(100), NOTEPAD);
    assert_eq!(refused, Err(Message::LimitReached));
    assert_eq!(app.calls(), []);
    assert_eq!(app.controller.bindings().len(), 100);
    // A full list can still be edited.
    app.edit(100, "Renamed", &nth_keys(99), NOTEPAD).unwrap();
    app.controller.delete(id(1));
    assert!(!app.controller.is_full());
}

#[test]
fn rule_4_and_50_each_status_and_tooltip() {
    let mut app = loaded(true, refusing(&["Ctrl+Alt+B"]));
    // Until the first file check finishes, the program is assumed to exist.
    let status = |app: &App| [1, 2, 3].map(|n| app.controller.status(id(n)));
    let (active, unavailable) = (Status::Active, Status::Unavailable);
    assert_eq!(status(&app), [active, unavailable, active]);
    let one = "Key Cutter - 1 shortcut needs attention";
    assert_eq!(tooltips(&app.first_effects), [one]);

    // Browser has both problems: Unavailable is shown, and it counts once.
    let effects = app.programs_checked(&[(1, true), (2, false), (3, false)]);
    assert_eq!(status(&app), [active, unavailable, Status::ProgramMissing]);
    let two = "Key Cutter - 2 shortcuts need attention";
    assert_eq!(tooltips(&effects), [two]);
    assert_eq!(app.controller.attention_count(), 2);

    // Once registered, the missing program shows.
    app.world_mut().refused.clear();
    app.controller.window_opened();
    assert_eq!(app.controller.status(id(2)), Status::ProgramMissing);
    let effects = app.programs_checked(&[(1, true), (2, true), (3, true)]);
    assert_eq!(status(&app), [active; 3]);
    assert_eq!(tooltips(&effects), ["Key Cutter"]);
    assert_eq!(app.controller.attention_count(), 0);
}

#[test]
fn rule_4_the_status_texts() {
    assert_eq!(messages::ACTIVE, "Active");
    assert_eq!(messages::UNAVAILABLE, "Unavailable: combination in use");
    assert_eq!(messages::PROGRAM_NOT_FOUND, "Program not found");
}

#[test]
fn rule_46_every_combination_is_registered_in_stored_order_at_startup() {
    let register = |keys: &str| Call::Register(keys.to_owned());
    let expected = [
        register("Ctrl+Alt+N"),
        register("Ctrl+Alt+B"),
        register("Ctrl+Alt+D"),
        Call::CheckAll(vec![1, 2, 3]),
    ];
    for sort in SortOrder::ALL {
        let bindings = three();
        let outcome = LoadOutcome::Loaded { bindings, sort };
        let app = App::start(outcome, true, World::default());
        assert_eq!(app.calls(), expected);
        assert_eq!(app.controller.sort(), sort);
    }
}

#[test]
fn rule_46_problems_are_kept_and_tried_again_when_the_window_opens() {
    let mut app = loaded(true, refusing(&["Ctrl+Alt+B"]));
    app.programs_checked(&[(1, true), (2, true), (3, false)]);
    assert_eq!(app.stored(), ["Notes", "Browser", "Drawing"]);
    assert_eq!(app.controller.status(id(2)), Status::Unavailable);
    assert_eq!(app.controller.status(id(3)), Status::ProgramMissing);
    assert!(app.token("Ctrl+Alt+D").is_some());
    app.world_mut().refused.clear();
    app.forget_calls();
    let effects = app.controller.window_opened();
    // Only the refused one is registered again; every program is checked again.
    let again = Call::Register("Ctrl+Alt+B".to_owned());
    assert_eq!(app.calls(), [again, Call::CheckAll(vec![1, 2, 3])]);
    assert_eq!(app.controller.status(id(2)), Status::Active);
    let one = "Key Cutter - 1 shortcut needs attention";
    assert_eq!(tooltips(&effects), [one]);
}

#[test]
fn rule_50_the_tooltip_texts() {
    assert_eq!(messages::tooltip(0), "Key Cutter");
    assert_eq!(
        messages::tooltip(1),
        "Key Cutter - 1 shortcut needs attention"
    );
    assert_eq!(
        messages::tooltip(2),
        "Key Cutter - 2 shortcuts need attention"
    );
    assert_eq!(
        messages::tooltip(100),
        "Key Cutter - 100 shortcuts need attention"
    );
}

#[test]
fn rule_51_quit_releases_everything_and_writes_nothing() {
    let mut app = App::with(three());
    let effects = app.controller.handle(AppEvent::Quit, Instant::now());
    assert_eq!(effects, [UiEffect::Quit]);
    assert_eq!(app.world().registered.len(), 0);
    let calls = app.calls();
    assert_eq!(calls.len(), 3);
    assert!(calls.iter().all(|call| matches!(call, Call::Unregister(_))));
}

#[test]
fn rule_49_the_tray_and_a_second_copy_ask_for_the_window() {
    let mut app = App::with(three());
    let effects = app.controller.handle(AppEvent::ShowWindow, Instant::now());
    assert_eq!(effects, [UiEffect::ShowWindow]);
    assert_eq!(app.calls(), []);
}

#[test]
fn rule_56_hidden_and_normal_start() {
    let shows = |app: &App| app.first_effects.contains(&UiEffect::ShowWindow);
    assert!(shows(&loaded(false, World::default())));
    assert!(!shows(&loaded(true, World::default())));
    // Unavailable shortcuts do not open the window.
    let app = loaded(true, refusing(&["Ctrl+Alt+N", "Ctrl+Alt+B", "Ctrl+Alt+D"]));
    assert!(!shows(&app));
    assert_eq!(banners(&app.first_effects), []);
}

#[test]
fn rule_44_and_56_a_hidden_start_with_a_damaged_file_opens_the_window() {
    let kept_as = PathBuf::from(r"C:\Data\KeyCutter\shortcuts.corrupt-1798329600.json");
    let mut app = App::start(LoadOutcome::Corrupt { kept_as }, true, World::default());
    assert!(app.first_effects.contains(&UiEffect::ShowWindow));
    let [message] = &banners(&app.first_effects)[..] else {
        panic!("one banner was expected");
    };
    assert_eq!(
        message.to_string(),
        "Your saved shortcuts could not be understood, so the list starts empty. The old file \
         was kept as shortcuts.corrupt-1798329600.json in C:\\Data\\KeyCutter."
    );
    assert!(message.can_be_closed());
    assert_eq!(app.controller.sort(), SortOrder::OldestFirst);
    assert!(!app.controller.is_blocked());
    // The list can be used again.
    assert_eq!(app.add("Notes", "Ctrl+Alt+N", NOTEPAD), Ok(1));
}

#[test]
fn rule_45_and_56_blocked_storage_opens_the_window_and_changes_nothing() {
    let path = PathBuf::from(r"C:\Data\KeyCutter\shortcuts.json");
    let outcome = LoadOutcome::Blocked { path: path.clone() };
    let mut app = App::start(outcome, true, World::default());
    assert!(app.first_effects.contains(&UiEffect::ShowWindow));
    let blocked = Message::FileBlocked { path };
    assert_eq!(banners(&app.first_effects), [blocked]);
    assert!(app.controller.is_blocked());

    // R69: the sort choice neither changes nor is written.
    assert_eq!(app.controller.set_sort(SortOrder::NewestFirst), []);
    assert_eq!(app.controller.sort(), SortOrder::OldestFirst);
    assert!(app.add("Notes", "Ctrl+Alt+N", NOTEPAD).is_err());
    app.controller.window_opened();
    assert_eq!(app.controller.bindings(), []);
    let touched = app.calls().into_iter().any(|call| {
        matches!(
            call,
            Call::Save(..) | Call::Register(_) | Call::Unregister(_)
        )
    });
    assert!(!touched);
}

#[test]
fn rule_60_the_count_equals_the_tooltip_number() {
    let mut app = App::with(three());
    for (absent, count) in [(0, 0), (1, 1), (2, 2)] {
        let found: Vec<_> = (1..=3).map(|n| (n, n > absent)).collect();
        let effects = app.programs_checked(&found);
        assert_eq!(app.controller.attention_count(), count);
        assert_eq!(tooltips(&effects), [messages::tooltip(count)]);
    }
}

#[test]
fn rule_61_example_18_a_repaired_shortcut_leaves_the_attention_list() {
    let mut app = loaded(false, refusing(&["Ctrl+Alt+B"]));
    assert_eq!(app.controller.attention_count(), 1);
    app.edit(2, "Browser", "Ctrl+Alt+W", FIREFOX).unwrap();
    assert_eq!(app.controller.status(id(2)), Status::Active);
    assert_eq!(app.controller.attention_count(), 0);
}

#[test]
fn rule_61_a_newly_chosen_program_clears_program_missing_at_once() {
    let mut app = App::with(three());
    app.programs_checked(&[(1, true), (2, true), (3, false)]);
    // A rename alone does not: the program was not checked.
    app.edit(3, "Sketch", "Ctrl+Alt+D", DRAW).unwrap();
    assert_eq!(app.controller.status(id(3)), Status::ProgramMissing);
    app.edit(3, "Sketch", "Ctrl+Alt+D", NOTEPAD).unwrap();
    assert_eq!(app.controller.status(id(3)), Status::Active);
    assert_eq!(app.controller.attention_count(), 0);
}

#[test]
fn rule_61_and_4_a_late_check_of_the_old_program_does_not_undo_a_repair() {
    let mut app = App::with(three());
    app.programs_checked(&[(1, true), (2, true), (3, false)]);
    // The window opens and asks about the old program. Before the answer comes, the
    // user chooses another program, which exists.
    app.controller.window_opened();
    let old = app.world().check;
    app.edit(3, "Drawing", "Ctrl+Alt+D", NOTEPAD).unwrap();
    assert_eq!(app.controller.status(id(3)), Status::Active);
    app.programs_checked_as(old, &[(1, true), (2, true), (3, false)]);
    assert_eq!(app.controller.status(id(3)), Status::Active);
    assert_eq!(app.controller.attention_count(), 0);
}

#[test]
fn rule_4_a_late_check_of_a_deleted_shortcut_does_not_mark_a_new_one() {
    let mut app = App::with(three());
    app.controller.window_opened();
    let old = app.world().check;
    app.controller.delete(id(3));
    // SPEC.md 4.1 gives the new shortcut the same id: the highest plus 1.
    assert_eq!(app.add("Sums", "Ctrl+Alt+S", NOTEPAD), Ok(3));
    app.programs_checked_as(old, &[(1, true), (2, true), (3, false)]);
    assert_eq!(app.controller.status(id(3)), Status::Active);
}

#[test]
fn rule_53_and_55_the_switch_shows_the_real_state() {
    let mut app = App::with(Vec::new());
    assert!(!app.controller.autostart_on());
    let effects = app.controller.set_autostart(true);
    assert_eq!(app.calls(), [Call::SetAutostart(true)]);
    assert_eq!(banners(&effects), []);
    assert!(app.controller.autostart_on());
    // Turned off in Task Manager: seen when Settings is shown, and when the window opens.
    app.world_mut().autostart_on = false;
    assert!(app.controller.autostart_on());
    app.controller.settings_opened();
    assert!(!app.controller.autostart_on());
    app.world_mut().autostart_on = true;
    app.controller.window_opened();
    assert!(app.controller.autostart_on());
    app.controller.set_autostart(false);
    assert!(!app.controller.autostart_on());
}

#[test]
fn rule_55_a_failed_change_shows_m28_and_the_real_state() {
    for real in [false, true] {
        let mut app = App::with(Vec::new());
        app.world_mut().autostart_on = real;
        app.world_mut().autostart_refusal = Some("Access is denied.".to_owned());
        let effects = app.controller.set_autostart(!real);
        let texts: Vec<_> = banners(&effects).iter().map(Message::to_string).collect();
        let expected =
            "The \"Start with Windows\" setting could not be changed (Access is denied.).";
        assert_eq!(texts, [expected]);
        assert_eq!(app.controller.autostart_on(), real);
    }
}

#[test]
fn edge_5_2_a_keypress_that_matches_no_shortcut_is_ignored() {
    let mut app = App::with(three());
    let stray = AppEvent::HotkeyPressed(HotkeyToken(999));
    assert_eq!(app.controller.handle(stray, Instant::now()), []);
    assert_eq!(app.calls(), []);
}
