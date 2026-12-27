//! Add, edit and delete: checks, the order of calls, and failures (R6, R13, R15, R21,
//! R27 to R31).

use std::{path::PathBuf, time::Instant};

use keycutter::{
    controller::Status,
    messages::Message,
    model::BindingId,
    ports::{LoadOutcome, RegisterError},
    sorting::SortOrder,
};

use crate::support::{
    App, Call, DRAW, FIREFOX, NOTEPAD, World, banners, binding, combo, draft, id, name, program,
    three,
};

fn register(keys: &str) -> Call {
    Call::Register(keys.to_owned())
}

fn unregister(keys: &str) -> Call {
    Call::Unregister(keys.to_owned())
}

fn write(names: &[&str]) -> Call {
    let names = names.iter().map(|n| (*n).to_owned()).collect();
    Call::Save(names, SortOrder::OldestFirst)
}

/// R46: every successful save asks about the whole list again.
fn check(ids: &[u32]) -> Call {
    Call::CheckAll(ids.to_vec())
}

fn look(path: &str) -> Call {
    Call::IsFile(PathBuf::from(path))
}

#[test]
fn rule_28_example_1_a_new_shortcut_is_checked_registered_then_written() {
    let mut app = App::with(Vec::new());
    assert_eq!(app.add("  Notes ", "Ctrl+Alt+N", NOTEPAD), Ok(1));
    let expected = [
        look(NOTEPAD),
        register("Ctrl+Alt+N"),
        write(&["Notes"]),
        check(&[1]),
    ];
    assert_eq!(app.calls(), expected);
    let saved = [binding(1, "Notes", "Ctrl+Alt+N", NOTEPAD)];
    assert_eq!(app.controller.bindings(), saved);
    assert_eq!(app.controller.status(id(1)), Status::Active);
}

#[test]
fn rule_15_and_28_a_refused_registration_writes_nothing() {
    let keys = "Ctrl+Alt+K";
    for (error, message) in [
        (
            RegisterError::AlreadyInUse,
            Message::InUseElsewhere(combo(keys)),
        ),
        (
            RegisterError::Other(5),
            Message::RegisterFailed {
                combo: combo(keys),
                code: 5,
            },
        ),
    ] {
        let mut app = App::with(three());
        app.refuse(keys, error);
        assert_eq!(app.add("Extra", keys, NOTEPAD), Err(message));
        assert_eq!(app.calls(), [look(NOTEPAD), register(keys)]);
        assert_eq!(app.controller.bindings(), three());
    }
}

#[test]
fn rule_28_a_failed_write_releases_the_new_combination() {
    let mut app = App::with(three());
    app.world_mut().save_fails = true;
    let result = app.add("Extra", "Ctrl+Alt+K", NOTEPAD);
    assert_eq!(result, Err(Message::SaveFailed));
    let expected = [
        look(NOTEPAD),
        register("Ctrl+Alt+K"),
        write(&["Notes", "Browser", "Drawing", "Extra"]),
        unregister("Ctrl+Alt+K"),
    ];
    assert_eq!(app.calls(), expected);
    assert_eq!(app.controller.bindings(), three());
    assert_eq!(app.shown(), ["Notes", "Browser", "Drawing"]);
}

#[test]
fn rule_29_example_4_the_old_combination_is_released_last() {
    let mut app = App::with(three());
    app.edit(1, "Notes", "Ctrl+Alt+M", NOTEPAD).unwrap();
    let expected = [
        register("Ctrl+Alt+M"),
        write(&["Notes", "Browser", "Drawing"]),
        unregister("Ctrl+Alt+N"),
        check(&[1, 2, 3]),
    ];
    assert_eq!(app.calls(), expected);
    app.press("Ctrl+Alt+M", Instant::now());
    assert_eq!(app.world().launches.len(), 1);
    assert_eq!(app.token("Ctrl+Alt+N"), None);
}

#[test]
fn rule_29_example_12_the_old_shortcut_survives_both_kinds_of_failure() {
    for write_fails in [false, true] {
        let mut app = App::with(three());
        if write_fails {
            app.world_mut().save_fails = true;
        } else {
            app.refuse("Ctrl+Alt+M", RegisterError::AlreadyInUse);
        }
        let result = app.edit(1, "Jotter", "Ctrl+Alt+M", DRAW);
        let expected = if write_fails {
            Message::SaveFailed
        } else {
            Message::InUseElsewhere(combo("Ctrl+Alt+M"))
        };
        assert_eq!(result, Err(expected));
        assert_eq!(app.controller.bindings(), three());
        assert!(!app.calls().contains(&unregister("Ctrl+Alt+N")));
        assert_eq!(app.token("Ctrl+Alt+M"), None);
        app.press("Ctrl+Alt+N", Instant::now());
        let launches = app.world().launches.clone();
        assert_eq!(launches.len(), 1);
        assert_eq!(launches[0].program, program(NOTEPAD));
    }
}

#[test]
fn rule_30_example_3_a_rename_does_not_register_again() {
    let mut app = App::with(three());
    app.edit(1, "Quick notes", "Ctrl+Alt+N", NOTEPAD).unwrap();
    let expected = [
        write(&["Quick notes", "Browser", "Drawing"]),
        check(&[1, 2, 3]),
    ];
    assert_eq!(app.calls(), expected);
    assert_eq!(app.controller.status(id(1)), Status::Active);
}

/// Three shortcuts of which Browser was refused at startup.
fn browser_unavailable() -> App {
    let mut world = World::default();
    let refusal = RegisterError::AlreadyInUse;
    world.refused.insert("Ctrl+Alt+B".to_owned(), refusal);
    let outcome = LoadOutcome::Loaded {
        bindings: three(),
        sort: SortOrder::OldestFirst,
    };
    let app = App::start(outcome, false, world);
    app.forget_calls();
    app
}

#[test]
fn rule_30_an_unavailable_shortcut_is_tried_once_and_saved_either_way() {
    for still_refused in [true, false] {
        let mut app = browser_unavailable();
        assert_eq!(app.controller.status(id(2)), Status::Unavailable);
        if !still_refused {
            app.world_mut().refused.clear();
        }
        app.edit(2, "Web", "Ctrl+Alt+B", FIREFOX).unwrap();
        let expected = [
            register("Ctrl+Alt+B"),
            write(&["Notes", "Web", "Drawing"]),
            check(&[1, 2, 3]),
        ];
        assert_eq!(app.calls(), expected);
        let status = if still_refused {
            Status::Unavailable
        } else {
            Status::Active
        };
        assert_eq!(app.controller.status(id(2)), status);
    }
}

#[test]
fn rule_30_a_failed_write_after_the_retry_leaves_it_unavailable() {
    let mut app = browser_unavailable();
    app.world_mut().refused.clear();
    app.world_mut().save_fails = true;
    let result = app.edit(2, "Web", "Ctrl+Alt+B", FIREFOX);
    assert_eq!(result, Err(Message::SaveFailed));
    assert_eq!(app.token("Ctrl+Alt+B"), None);
    assert_eq!(app.controller.status(id(2)), Status::Unavailable);
}

#[test]
fn rule_29_reassigning_an_unavailable_shortcut_releases_nothing() {
    let mut app = browser_unavailable();
    app.edit(2, "Browser", "Ctrl+Alt+W", FIREFOX).unwrap();
    let expected = [
        register("Ctrl+Alt+W"),
        write(&["Notes", "Browser", "Drawing"]),
        check(&[1, 2, 3]),
    ];
    assert_eq!(app.calls(), expected);
}

#[test]
fn rule_6_names_are_unique_whatever_the_case() {
    let mut app = App::with(three());
    let taken = Err(Message::NameTaken(name("Notes")));
    assert_eq!(app.add("notes", "Ctrl+Alt+K", NOTEPAD), taken);
    assert_eq!(app.add(" NOTES ", "Ctrl+Alt+K", NOTEPAD), taken);
    assert_eq!(app.edit(2, "nOtes", "Ctrl+Alt+B", FIREFOX), taken);
    assert_eq!(app.calls(), []);
    // Its own name, also in another case, is fine.
    assert_eq!(app.edit(1, "Notes", "Ctrl+Alt+N", NOTEPAD), Ok(1));
    assert_eq!(app.edit(1, "NOTES", "Ctrl+Alt+N", NOTEPAD), Ok(1));
}

#[test]
fn rule_13_a_duplicate_or_swapped_combination_is_refused() {
    let mut app = App::with(three());
    let used = Err(Message::UsedBy {
        combo: combo("Ctrl+Alt+B"),
        name: name("Browser"),
    });
    assert_eq!(app.edit(1, "Notes", "Ctrl+Alt+B", NOTEPAD), used);
    assert_eq!(app.add("Extra", "Ctrl+Alt+B", NOTEPAD), used);
    let touched = app
        .calls()
        .into_iter()
        .any(|call| !matches!(call, Call::IsFile(_)));
    assert!(!touched);
}

#[test]
fn rule_27_the_first_failure_is_shown_in_order() {
    let mut app = App::with(three());
    app.world_mut().absent.insert(PathBuf::from(DRAW));
    app.refuse("Ctrl+Alt+K", RegisterError::AlreadyInUse);
    // Each step repairs the first problem and leaves the later ones.
    assert_eq!(app.add("  ", "Ctrl+Alt+K", DRAW), Err(Message::NameInvalid));
    let taken = Message::NameTaken(name("Notes"));
    assert_eq!(app.add("notes", "Ctrl+Alt+K", DRAW), Err(taken));
    assert_eq!(app.calls(), []);
    let missing = app.add("Extra", "Ctrl+Alt+K", DRAW);
    assert_eq!(missing, Err(Message::ProgramUnusable));
    let refused = app.add("Extra", "Ctrl+Alt+K", NOTEPAD);
    assert_eq!(refused, Err(Message::InUseElsewhere(combo("Ctrl+Alt+K"))));
    assert_eq!(app.controller.bindings(), three());
}

#[test]
fn rule_20_and_21_unusable_programs_give_m13() {
    let mut app = App::with(three());
    for path in [r"C:\a.bat", "notepad.exe", r"C:\a"] {
        let result = app.add("Extra", "Ctrl+Alt+K", path);
        assert_eq!(result, Err(Message::ProgramUnusable), "{path}");
    }
    app.world_mut().absent.insert(PathBuf::from(r"C:\gone.exe"));
    let result = app.edit(1, "Notes", "Ctrl+Alt+N", r"C:\gone.exe");
    assert_eq!(result, Err(Message::ProgramUnusable));
    assert_eq!(app.calls(), [look(r"C:\gone.exe")]);
    // One program may serve many shortcuts.
    assert_eq!(app.add("Second notes", "Ctrl+Alt+K", NOTEPAD), Ok(4));
}

#[test]
fn rule_21_an_unchanged_missing_program_cannot_stop_a_save() {
    let mut app = App::with(three());
    app.world_mut().absent.insert(PathBuf::from(DRAW));
    assert_eq!(app.edit(3, "Sketch", "Ctrl+Alt+D", DRAW), Ok(3));
    // It is not looked at before the save. Afterwards the whole list is (R46).
    let expected = [write(&["Notes", "Browser", "Sketch"]), check(&[1, 2, 3])];
    assert_eq!(app.calls(), expected);
}

#[test]
fn rule_20_a_path_with_a_control_character_gives_m13() {
    let mut app = App::with(three());
    // To Windows the first one is C:\a.bat: it stops reading at NUL.
    for path in [
        "C:\\a.bat\0.exe",
        "C:\\a\0.exe",
        "C:\\a.exe\0",
        "C:\\a\n.exe",
        "C:\\a\r.lnk",
        "C:\\a\tb.exe",
        "C:\\a\u{1b}.exe",
        "C:\\a\u{7f}.exe",
        "C:\\a\u{85}.exe",
    ] {
        let added = app.add("Extra", "Ctrl+Alt+K", path);
        assert_eq!(added, Err(Message::ProgramUnusable), "{path:?}");
        let edited = app.edit(1, "Notes", "Ctrl+Alt+N", path);
        assert_eq!(edited, Err(Message::ProgramUnusable), "{path:?}");
    }
    // Nothing was looked up, registered or written.
    assert_eq!(app.calls(), []);
    assert_eq!(app.controller.bindings(), three());
}

#[test]
fn rule_10_and_11_save_refuses_a_combination_the_form_would_block() {
    let mut app = App::with(Vec::new());
    let shift_only = app.add("a", "Shift+N", NOTEPAD);
    assert_eq!(shift_only, Err(Message::NeedsCtrlOrAlt));
    let reserved = app.add("a", "Alt+F4", NOTEPAD);
    assert_eq!(reserved, Err(Message::Reserved(combo("Alt+F4"))));
    assert_eq!(app.controller.bindings(), []);
}

#[test]
fn rule_31_a_delete_writes_then_releases() {
    let mut app = App::with(three());
    app.controller.delete(id(2));
    let expected = [write(&["Notes", "Drawing"]), unregister("Ctrl+Alt+B")];
    assert_eq!(app.calls(), expected);
    assert_eq!(app.stored(), ["Notes", "Drawing"]);
}

#[test]
fn rule_31_a_failed_delete_keeps_the_shortcut_working() {
    let mut app = App::with(three());
    app.world_mut().save_fails = true;
    let effects = app.controller.delete(id(2));
    assert_eq!(banners(&effects), [Message::SaveFailed]);
    assert_eq!(app.calls(), [write(&["Notes", "Drawing"])]);
    assert_eq!(app.controller.bindings(), three());
    app.press("Ctrl+Alt+B", Instant::now());
    assert_eq!(app.world().launches.len(), 1);
}

#[test]
fn rule_31_deleting_an_unavailable_shortcut_releases_nothing() {
    let mut app = browser_unavailable();
    app.controller.delete(id(2));
    assert_eq!(app.calls(), [write(&["Notes", "Drawing"])]);
    assert_eq!(app.controller.attention_count(), 0);
}

#[test]
fn edge_5_2_a_failed_release_does_not_stop_an_edit_or_delete() {
    let mut app = App::with(three());
    app.world_mut().unregister_fails = true;
    assert_eq!(app.edit(1, "Notes", "Ctrl+Alt+M", NOTEPAD), Ok(1));
    // The old keypress still arrives, and is ignored.
    assert_eq!(app.press("Ctrl+Alt+N", Instant::now()), []);
    assert_eq!(app.world().launches, []);
    assert_eq!(banners(&app.controller.delete(id(2))), []);
    assert_eq!(app.stored(), ["Notes", "Drawing"]);
}

#[test]
fn data_4_1_a_new_id_is_the_highest_plus_1() {
    let mut app = App::with(vec![
        binding(7, "a", "Ctrl+Alt+A", NOTEPAD),
        binding(3, "b", "Ctrl+Alt+B", NOTEPAD),
    ]);
    assert_eq!(app.add("c", "Ctrl+Alt+C", NOTEPAD), Ok(8));
}

#[test]
fn data_4_1_after_the_largest_id_the_first_free_one_is_used() {
    let mut app = App::with(vec![
        binding(1, "a", "Ctrl+Alt+A", NOTEPAD),
        binding(BindingId::MAX, "b", "Ctrl+Alt+B", NOTEPAD),
    ]);
    assert_eq!(app.add("c", "Ctrl+Alt+C", NOTEPAD), Ok(2));
    assert_eq!(app.stored(), ["a", "b", "c"]);
}

#[test]
fn rule_31_a_shortcut_that_is_gone_cannot_be_edited_or_deleted() {
    let mut app = App::with(three());
    assert_eq!(app.controller.delete(id(9)), []);
    let draft = draft("Ghost", "Ctrl+Alt+K", NOTEPAD);
    assert!(app.controller.save(Some(id(9)), draft).is_err());
    assert_eq!(app.calls(), []);
}
