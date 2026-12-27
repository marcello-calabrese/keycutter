//! Pages, forms, tests and banners (R59, R62 to R64, SPEC.md 3.1).

use keycutter::{
    messages::Message,
    navigation::{Banners, Leaving, Navigation, Page, Task},
};

use crate::support::id;

const PAGES: [Page; 4] = [
    Page::Shortcuts,
    Page::NeedsAttention,
    Page::Settings,
    Page::Guide,
];

const NOTHING: Leaving = Leaving {
    stop_recording: false,
    cancel_test: false,
};

#[test]
fn rule_59_a_new_window_starts_on_shortcuts() {
    let mut nav = Navigation::new();
    assert_eq!(nav.page(), Page::Shortcuts);
    assert_eq!(nav.visible_task(), None);
    for page in PAGES {
        assert_eq!(nav.select(page), NOTHING);
        assert_eq!(nav.page(), page);
    }
}

#[test]
fn rule_62_example_17_a_form_survives_other_pages() {
    for form in [Task::Form(None), Task::Form(Some(id(2)))] {
        let mut nav = Navigation::new();
        nav.open(form);
        assert_eq!(nav.visible_task(), Some(&form));
        for (page, visible) in [
            (Page::Settings, false),
            (Page::Guide, false),
            (Page::NeedsAttention, true),
            (Page::Shortcuts, true),
        ] {
            let leaving = nav.select(page);
            assert!(leaving.stop_recording && !leaving.cancel_test);
            assert_eq!(nav.page(), page);
            assert_eq!(nav.visible_task(), visible.then_some(&form));
        }
    }
}

#[test]
fn rule_39_example_19_every_sidebar_item_ends_a_test() {
    for page in PAGES {
        let mut nav = Navigation::new();
        nav.open(Task::Test(id(1)));
        assert!(nav.select(page).cancel_test);
        assert_eq!(nav.page(), page);
        nav.select(Page::Shortcuts);
        assert_eq!(nav.visible_task(), None);
    }
}

#[test]
fn rule_63_closing_a_task_shows_the_highlighted_list() {
    for page in [Page::Shortcuts, Page::NeedsAttention] {
        for task in [Task::Form(Some(id(1))), Task::Test(id(1))] {
            let mut nav = Navigation::new();
            nav.select(page);
            nav.open(task);
            nav.close_task();
            assert_eq!(nav.page(), page);
            assert_eq!(nav.visible_task(), None);
        }
    }
}

#[test]
fn rule_63_a_test_replaces_the_form_after_save_and_test() {
    let mut nav = Navigation::new();
    nav.open(Task::Form(None));
    nav.open(Task::Test(id(1)));
    assert_eq!(nav.visible_task(), Some(&Task::Test(id(1))));
    nav.close_task();
    assert_eq!(nav.visible_task(), None);
}

fn blocked() -> Message {
    Message::FileBlocked { path: "f".into() }
}

#[test]
fn rule_64_banners_stack_without_repeats_and_at_most_3() {
    let mut banners = Banners::default();
    banners.push(blocked());
    banners.push(Message::SaveFailed);
    banners.push(Message::SaveFailed);
    banners.push(Message::SortNotSaved);
    let three = [blocked(), Message::SaveFailed, Message::SortNotSaved];
    assert_eq!(banners.messages(), three);
    // The fourth removes the oldest that can be closed, not M26.
    banners.push(Message::NoTray);
    let three = [blocked(), Message::SortNotSaved, Message::NoTray];
    assert_eq!(banners.messages(), three);
}

#[test]
fn rule_64_m26_and_m29_cannot_be_closed() {
    let mut banners = Banners::default();
    let refused = Message::NoShortcutsRegistered(5);
    banners.push(blocked());
    banners.push(Message::SaveFailed);
    banners.push(refused.clone());
    banners.close(0);
    banners.close(2);
    banners.close(9);
    assert_eq!(banners.messages().len(), 3);
    banners.close(1);
    assert_eq!(banners.messages(), [blocked(), refused.clone()]);
    // Closing the window clears the others only.
    banners.push(Message::SortNotSaved);
    banners.window_closed();
    assert_eq!(banners.messages(), [blocked(), refused]);
}
