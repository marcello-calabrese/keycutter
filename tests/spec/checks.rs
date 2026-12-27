//! Numbered file checks: which answer counts, and what starts a check (R4, R46, R61,
//! SPEC.md 6.6). The answers arrive in any order, or never.

use std::path::PathBuf;

use keycutter::{controller::Status, messages::Message, ports::RegisterError};

use crate::support::{App, Call, DRAW, NOTEPAD, id, three};

/// Three shortcuts whose first file check has been answered: all are there.
fn settled() -> App {
    let mut app = App::with(three());
    app.programs_checked(&[(1, true), (2, true), (3, true)]);
    app.forget_calls();
    app
}

/// The same, but Drawing's program is missing.
fn drawing_missing() -> App {
    let mut app = settled();
    app.controller.window_opened();
    app.programs_checked(&[(1, true), (2, true), (3, false)]);
    assert_eq!(app.controller.status(id(3)), Status::ProgramMissing);
    app.forget_calls();
    app
}

/// The ids of every file check asked for since the calls were last forgotten.
fn asked(app: &App) -> Vec<Vec<u32>> {
    let calls = app.calls().into_iter();
    let checks = calls.filter_map(|call| match call {
        Call::CheckAll(ids) => Some(ids),
        Call::Register(_)
        | Call::Unregister(_)
        | Call::Save(..)
        | Call::Launch(_)
        | Call::IsFile(_)
        | Call::SetAutostart(_) => None,
    });
    checks.collect()
}

/// Opens the window, which starts a check, and returns that check's number.
fn check_by_opening(app: &mut App) -> u64 {
    app.controller.window_opened();
    app.world().check
}

fn status(app: &App, number: u32) -> Status {
    app.controller.status(id(number))
}

#[test]
fn rule_46_every_check_has_a_higher_number() {
    let mut app = App::with(three());
    assert_eq!(app.world().check, 1);
    assert_eq!(check_by_opening(&mut app), 2);
    app.edit(1, "Jotter", "Ctrl+Alt+N", NOTEPAD).unwrap();
    assert_eq!(app.world().check, 3);
    assert_eq!(check_by_opening(&mut app), 4);
}

#[test]
fn rule_46_only_the_newest_of_three_checks_counts_in_any_order() {
    let orders = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for order in orders {
        // Every check gives another answer. Only the last one is right.
        for newest_present in [true, false] {
            let mut app = settled();
            let numbers = [(); 3].map(|()| check_by_opening(&mut app));
            let answers = [!newest_present, !newest_present, newest_present];
            let newest = if newest_present {
                Status::Active
            } else {
                Status::ProgramMissing
            };
            let mut expected = Status::Active;
            for check in order {
                let found = [(1, true), (2, true), (3, answers[check])];
                let effects = app.programs_checked_as(numbers[check], &found);
                if check == 2 {
                    expected = newest;
                } else {
                    assert_eq!(effects, [], "{order:?}");
                }
                assert_eq!(status(&app, 3), expected, "{order:?}");
            }
            assert_eq!(status(&app, 3), newest);
        }
    }
}

#[test]
fn rule_61_an_old_answer_does_not_mark_a_repaired_shortcut() {
    for old_first in [true, false] {
        for new_is_there in [true, false] {
            let mut app = drawing_missing();
            let old = check_by_opening(&mut app);
            app.edit(3, "Drawing", "Ctrl+Alt+D", NOTEPAD).unwrap();
            let new = app.world().check;
            // Repaired at once, before any answer.
            assert_eq!(status(&app, 3), Status::Active);
            let after = if new_is_there {
                Status::Active
            } else {
                Status::ProgramMissing
            };
            if old_first {
                app.programs_checked_as(old, &[(1, true), (2, true), (3, false)]);
                assert_eq!(status(&app, 3), Status::Active);
            }
            app.programs_checked_as(new, &[(1, true), (2, true), (3, new_is_there)]);
            assert_eq!(status(&app, 3), after);
            // The opposite of what is true now.
            app.programs_checked_as(old, &[(1, true), (2, true), (3, !new_is_there)]);
            assert_eq!(status(&app, 3), after);
        }
    }
}

#[test]
fn rule_4_an_old_answer_does_not_mark_a_new_shortcut_with_a_used_id() {
    let mut app = settled();
    let old = check_by_opening(&mut app);
    app.controller.delete(id(3));
    assert_eq!(app.add("Sums", "Ctrl+Alt+S", NOTEPAD), Ok(3));
    app.programs_checked_as(old, &[(1, true), (2, true), (3, false)]);
    assert_eq!(status(&app, 3), Status::Active);
    // The check that the save started is the one that counts.
    app.programs_checked(&[(1, true), (2, true), (3, false)]);
    assert_eq!(status(&app, 3), Status::ProgramMissing);
}

#[test]
fn rule_4_a_deleted_shortcut_leaves_no_mark_for_the_next_with_its_id() {
    let mut app = drawing_missing();
    let newest = app.world().check;
    app.controller.delete(id(3));
    assert_eq!(app.controller.attention_count(), 0);
    // An answer about an id that is no longer in the list is ignored.
    app.programs_checked_as(newest, &[(1, true), (2, true), (3, false)]);
    assert_eq!(app.controller.attention_count(), 0);
    assert_eq!(app.add("Sums", "Ctrl+Alt+S", NOTEPAD), Ok(3));
    assert_eq!(status(&app, 3), Status::Active);
}

#[test]
fn rule_46_every_successful_save_starts_one_check_of_the_whole_list() {
    let mut app = settled();
    app.add("Sums", "Ctrl+Alt+S", NOTEPAD).unwrap();
    assert_eq!(asked(&app), [[1, 2, 3, 4]]);

    // Another program, another combination, only another name, and no change at all.
    for (name, keys, program) in [
        ("Drawing", "Ctrl+Alt+D", NOTEPAD),
        ("Drawing", "Ctrl+Alt+W", NOTEPAD),
        ("Sketch", "Ctrl+Alt+W", NOTEPAD),
        ("Sketch", "Ctrl+Alt+W", NOTEPAD),
    ] {
        app.forget_calls();
        app.edit(3, name, keys, program).unwrap();
        assert_eq!(asked(&app), [[1, 2, 3, 4]], "{name} {keys} {program}");
    }
}

#[test]
fn rule_46_a_failed_save_starts_no_check_and_ends_none() {
    let mut app = settled();
    let running = check_by_opening(&mut app);
    app.forget_calls();
    app.world_mut().absent.insert(PathBuf::from(r"C:\gone.exe"));

    let no_name = app.edit(3, " ", "Ctrl+Alt+D", DRAW);
    assert_eq!(no_name, Err(Message::NameInvalid));
    let no_program = app.edit(3, "Drawing", "Ctrl+Alt+D", r"C:\gone.exe");
    assert_eq!(no_program, Err(Message::ProgramUnusable));
    app.refuse("Ctrl+Alt+K", RegisterError::AlreadyInUse);
    app.edit(3, "Drawing", "Ctrl+Alt+K", DRAW).unwrap_err();
    app.world_mut().save_fails = true;
    let not_written = app.edit(3, "Sketch", "Ctrl+Alt+D", NOTEPAD);
    assert_eq!(not_written, Err(Message::SaveFailed));
    let not_added = app.add("Sums", "Ctrl+Alt+S", NOTEPAD);
    assert_eq!(not_added, Err(Message::SaveFailed));

    assert_eq!(asked(&app).len(), 0);
    // So the check that was running is still the newest.
    app.programs_checked_as(running, &[(1, true), (2, true), (3, false)]);
    assert_eq!(status(&app, 3), Status::ProgramMissing);
}

#[test]
fn rule_61_a_failed_save_does_not_clear_program_missing() {
    let mut app = drawing_missing();
    app.world_mut().save_fails = true;
    app.edit(3, "Drawing", "Ctrl+Alt+D", NOTEPAD).unwrap_err();
    assert_eq!(status(&app, 3), Status::ProgramMissing);
}

#[test]
fn rule_46_a_program_put_back_is_active_after_the_next_save() {
    let mut app = drawing_missing();
    // The file is back. Saving another shortcut is enough to notice it.
    app.edit(1, "Jotter", "Ctrl+Alt+N", NOTEPAD).unwrap();
    assert_eq!(status(&app, 3), Status::ProgramMissing);
    app.programs_checked(&[(1, true), (2, true), (3, true)]);
    assert_eq!(status(&app, 3), Status::Active);
    assert_eq!(app.controller.attention_count(), 0);
}

#[test]
fn edge_5_2_without_an_answer_the_statuses_stay() {
    let mut app = drawing_missing();
    let silent = check_by_opening(&mut app);
    app.edit(1, "Jotter", "Ctrl+Alt+N", NOTEPAD).unwrap();
    app.edit(3, "Sketch", "Ctrl+Alt+D", DRAW).unwrap();
    assert_eq!(status(&app, 1), Status::Active);
    assert_eq!(status(&app, 2), Status::Active);
    assert_eq!(status(&app, 3), Status::ProgramMissing);
    // The next check replaces the silent one, whose late answer is ignored.
    app.programs_checked(&[(1, true), (2, false), (3, true)]);
    app.programs_checked_as(silent, &[(1, false), (2, true), (3, false)]);
    let now = [1, 2, 3].map(|number| status(&app, number));
    let expected = [Status::Active, Status::ProgramMissing, Status::Active];
    assert_eq!(now, expected);
}

#[test]
fn rule_46_an_empty_list_does_not_block_later_checks() {
    let mut app = App::with(Vec::new());
    app.controller.window_opened();
    assert_eq!(app.add("Notes", "Ctrl+Alt+N", NOTEPAD), Ok(1));
    app.programs_checked(&[(1, false)]);
    assert_eq!(status(&app, 1), Status::ProgramMissing);
}
