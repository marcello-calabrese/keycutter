//! The sort order (R2, R68, R69, examples 20 to 22).

use std::cmp::Ordering;

use keycutter::{
    controller::Status,
    messages::Message,
    model::Binding,
    ports::RegisterError,
    sorting::{SortOrder, ViewOrder, compare_names},
};

use crate::support::{App, Call, NOTEPAD, banners, binding, many, nth_keys, three};

const CHOICES: [SortOrder; 3] = [
    SortOrder::OldestFirst,
    SortOrder::NewestFirst,
    SortOrder::NameAToZ,
];

fn named(names: &[&str]) -> Vec<Binding> {
    let numbered = names.iter().zip(1..).enumerate();
    numbered
        .map(|(index, (name, id))| binding(id, name, &nth_keys(index), NOTEPAD))
        .collect()
}

fn rows(view: &ViewOrder, count: usize) -> Vec<usize> {
    let rows = 0..count;
    rows.map(|row| view.stored_index(row, count).expect("a row"))
        .collect()
}

fn names_in(choice: SortOrder, names: &[&str]) -> Vec<String> {
    App::with_sort(named(names), choice).shown()
}

#[test]
fn rule_68_each_choice_shows_0_1_2_and_100_shortcuts_once_and_in_order() {
    for count in [0, 1, 2, 100] {
        let stored = many(count);
        let before = stored.clone();
        for choice in CHOICES {
            let view = ViewOrder::new(choice, &stored);
            assert_eq!(view.choice(), choice);
            let mut expected: Vec<usize> = (0..count).collect();
            match choice {
                SortOrder::OldestFirst => {}
                SortOrder::NewestFirst => expected.reverse(),
                // These names are plain, so ordinary text order is the right answer.
                SortOrder::NameAToZ => expected.sort_by_key(|&i| stored[i].name().to_string()),
            }
            assert_eq!(rows(&view, count), expected, "{choice:?} with {count}");
            assert_eq!(view.stored_index(count, count), None);
            assert_eq!(view.stored_index(usize::MAX, count), None);
        }
        assert_eq!(stored, before);
    }
}

#[test]
fn rule_68_default_is_oldest_first() {
    assert_eq!(SortOrder::default(), SortOrder::OldestFirst);
    assert_eq!(ViewOrder::default().choice(), SortOrder::OldestFirst);
}

#[test]
fn rule_68_name_order_of_case_digits_and_accents() {
    let sorted = |names: &[&str]| names_in(SortOrder::NameAToZ, names);
    assert_eq!(sorted(&["b", "A", "C"]), ["A", "b", "C"]);
    assert_eq!(sorted(&["a", "9", "Z", "0"]), ["0", "9", "a", "Z"]);
    assert_eq!(sorted(&["Item 2", "Item 10"]), ["Item 10", "Item 2"]);
    let accents = ["\u{c9}clair", "z", "\u{e9}a", "Zoo", "e"];
    assert_eq!(
        sorted(&accents),
        ["e", "z", "Zoo", "\u{e9}a", "\u{c9}clair"]
    );
    assert_eq!(sorted(&["Notes 2", "notes"]), ["notes", "Notes 2"]);
}

#[test]
fn rule_68_compare_names() {
    assert_eq!(compare_names("NOTES", "notes"), Ordering::Equal);
    assert_eq!(compare_names("a", "B"), Ordering::Less);
    assert_eq!(compare_names("B", "a"), Ordering::Greater);
    assert_eq!(compare_names("a", "ab"), Ordering::Less);
    assert_eq!(compare_names("z", "\u{e9}"), Ordering::Less);
    assert_eq!(compare_names("\u{c9}", "\u{e9}"), Ordering::Equal);
    // Between Z and a in Unicode, so the case must be changed before comparing.
    assert_eq!(compare_names("_", "Z"), Ordering::Less);
}

#[test]
fn rule_68_equal_names_show_the_older_first() {
    // R6 keeps these two apart, but character by character they are equal.
    let names = ["\u{391}\u{3a3}", "\u{3b1}\u{3c3}"];
    assert_eq!(names_in(SortOrder::NameAToZ, &names), names);
    let turned = [names[1], names[0]];
    assert_eq!(names_in(SortOrder::NameAToZ, &turned), turned);
}

#[test]
fn example_20_three_orders_and_the_stored_list() {
    let created = ["Notes", "browser", "Drawing"];
    let mut app = App::with(named(&created));
    let expected = [
        (SortOrder::NewestFirst, ["Drawing", "browser", "Notes"]),
        (SortOrder::NameAToZ, ["browser", "Drawing", "Notes"]),
        (SortOrder::OldestFirst, created),
    ];
    for (choice, shown) in expected {
        app.forget_calls();
        app.controller.set_sort(choice);
        assert_eq!(app.shown(), shown);
        assert_eq!(app.stored(), created);
        let names = created.map(String::from).to_vec();
        assert_eq!(app.calls(), [Call::Save(names, choice)]);
    }
}

#[test]
fn example_21_add_rename_and_delete_in_each_order() {
    for (choice, added, renamed, deleted) in [
        (
            SortOrder::OldestFirst,
            ["Notes", "browser", "Drawing", "Calculator"],
            ["Notes", "browser", "Drawing", "Sums"],
            ["Notes", "Drawing", "Sums"],
        ),
        (
            SortOrder::NewestFirst,
            ["Calculator", "Drawing", "browser", "Notes"],
            ["Sums", "Drawing", "browser", "Notes"],
            ["Sums", "Drawing", "Notes"],
        ),
        (
            SortOrder::NameAToZ,
            ["browser", "Calculator", "Drawing", "Notes"],
            ["browser", "Drawing", "Notes", "Sums"],
            ["Drawing", "Notes", "Sums"],
        ),
    ] {
        let mut app = App::with_sort(named(&["Notes", "browser", "Drawing"]), choice);
        assert_eq!(app.add("Calculator", "Ctrl+Alt+Shift+F5", NOTEPAD), Ok(4));
        assert_eq!(app.shown(), added);
        assert_eq!(app.edit(4, "Sums", "Ctrl+Alt+Shift+F5", NOTEPAD), Ok(4));
        assert_eq!(app.shown(), renamed);
        app.controller.delete(crate::support::id(2));
        assert_eq!(app.shown(), deleted);
        assert_eq!(app.stored(), ["Notes", "Drawing", "Sums"]);
    }
}

#[test]
fn rule_68_needs_attention_follows_the_same_order() {
    let mut app = App::with(three());
    app.programs_checked(&[(1, false), (2, true), (3, false)]);
    let attention = |app: &App| -> Vec<String> {
        let shown = app.controller.shown();
        shown
            .filter(|b| app.controller.status(b.id()) != Status::Active)
            .map(|b| b.name().to_string())
            .collect()
    };
    assert_eq!(attention(&app), ["Notes", "Drawing"]);
    app.controller.set_sort(SortOrder::NewestFirst);
    assert_eq!(attention(&app), ["Drawing", "Notes"]);
    app.controller.set_sort(SortOrder::OldestFirst);
    app.controller.set_sort(SortOrder::NameAToZ);
    assert_eq!(attention(&app), ["Drawing", "Notes"]);
}

#[test]
fn rule_69_the_current_choice_again_does_nothing() {
    for choice in CHOICES {
        let mut app = App::with_sort(three(), choice);
        assert_eq!(app.controller.set_sort(choice), []);
        assert_eq!(app.calls(), []);
        assert_eq!(app.controller.sort(), choice);
    }
}

#[test]
fn rule_69_example_22_a_failed_write_keeps_the_new_order() {
    let mut app = App::with(three());
    app.world_mut().save_fails = true;
    let effects = app.controller.set_sort(SortOrder::NewestFirst);
    assert_eq!(banners(&effects), [Message::SortNotSaved]);
    assert_eq!(app.controller.sort(), SortOrder::NewestFirst);
    assert_eq!(app.shown(), ["Drawing", "Browser", "Notes"]);
    assert_eq!(app.world().registered.len(), 3);
    assert_eq!(app.world().file, None);
    // One write was tried, and no combination was touched.
    assert_eq!(app.calls().len(), 1);

    // The next successful save of any kind stores the choice.
    app.world_mut().save_fails = false;
    app.edit(1, "Jotter", "Ctrl+Alt+N", NOTEPAD).unwrap();
    let stored = app.world().file.as_ref().map(|(_, sort)| *sort);
    assert_eq!(stored, Some(SortOrder::NewestFirst));
}

#[test]
fn rule_69_a_delete_also_stores_the_choice() {
    let mut app = App::with_sort(three(), SortOrder::NameAToZ);
    app.controller.delete(crate::support::id(1));
    let names = vec!["Browser".to_owned(), "Drawing".to_owned()];
    let calls = app.calls();
    assert_eq!(calls[0], Call::Save(names, SortOrder::NameAToZ));
}

#[test]
fn rule_69_an_unavailable_shortcut_is_not_retried_by_sorting() {
    let mut app = App::with(three());
    app.refuse("Ctrl+Alt+K", RegisterError::AlreadyInUse);
    app.controller.set_sort(SortOrder::NameAToZ);
    let registrations = app.calls().into_iter();
    let count = registrations
        .filter(|call| matches!(call, Call::Register(_) | Call::Unregister(_)))
        .count();
    assert_eq!(count, 0);
}
