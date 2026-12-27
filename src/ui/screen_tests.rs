//! Screen tests (SPEC.md 10.1): the real screen on fake ports, in a window that is
//! not shown. Keys and clicks are simulated inside that window only.

use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};

use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, MouseButton, Pixels, Point, Role, ScrollHandle,
    TestAppContext, VisualTestContext, Window,
    base::Root,
    point, px, size,
    test::{ElementSnapshot, TestEventExt as _, TestQueryExt as _, TestWindowExt as _},
};

use crate::{
    controller::{Controller, KeyScan, Ports, UiEffect},
    messages::NAME,
    model::{Binding, BindingId, BindingName, KeyCombo, MainKey, ProgramPath},
    navigation::Page,
    ports::{
        AppEvent, Autostart, AutostartError, BindingStore, CheckNumber, HotkeyRegistrar,
        HotkeyToken, KeyboardLayout, LaunchRequest, Launcher, LoadOutcome, ProgramFiles,
        RegisterError, StoreError,
    },
    sorting::SortOrder,
    ui::{app::AppState, main_window::MainView, theme, widgets::FocusKey},
};

/// One type stands in for every port. It accepts everything and does nothing.
struct Fake(Vec<Binding>);

impl HotkeyRegistrar for Fake {
    fn register(&mut self, _: KeyCombo) -> Result<HotkeyToken, RegisterError> {
        Ok(HotkeyToken(1))
    }

    fn unregister(&mut self, _: HotkeyToken) -> Result<(), RegisterError> {
        Ok(())
    }
}

impl BindingStore for Fake {
    fn load(&mut self) -> LoadOutcome {
        LoadOutcome::Loaded {
            bindings: std::mem::take(&mut self.0),
            sort: SortOrder::OldestFirst,
        }
    }

    fn save(&mut self, _: &[Binding], _: SortOrder) -> Result<(), StoreError> {
        Ok(())
    }
}

impl Launcher for Fake {
    fn launch(&self, _: LaunchRequest) {}
}

impl ProgramFiles for Fake {
    fn is_file(&self, _: &ProgramPath) -> bool {
        true
    }

    fn check_all(&self, _: CheckNumber, _: Vec<(BindingId, ProgramPath)>) {}
}

impl Autostart for Fake {
    fn is_enabled(&self) -> Result<bool, AutostartError> {
        Ok(false)
    }

    fn set_enabled(&self, _: bool) -> Result<(), AutostartError> {
        Ok(())
    }
}

impl KeyboardLayout for Fake {
    fn altgr_character(&self, _: MainKey, _: bool) -> Option<char> {
        None
    }
}

/// This many shortcuts, with ids from 1.
fn bindings(count: u32) -> Vec<Binding> {
    (1..=count)
        .filter_map(|number| {
            let key = MainKey::ALL[number as usize % MainKey::ALL.len()];
            Some(Binding::new(
                BindingId::new(number)?,
                BindingName::parse(&format!("Item {number}")).ok()?,
                format!("Ctrl+Alt+{}", key.name()).parse().ok()?,
                ProgramPath::parse(&PathBuf::from(r"C:\Windows\notepad.exe")).ok()?,
            ))
        })
        .collect()
}

/// The screen in its hidden window, and what the tests do to it.
struct Screen<'a> {
    cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
    app: Entity<AppState>,
    view: Entity<MainView>,
    /// Where each sidebar item is.
    items: HashMap<Page, Point<Pixels>>,
}

/// Opens the screen at its smallest size with this many shortcuts.
fn open(count: u32, cx: &mut TestAppContext) -> Screen<'_> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::apply(cx);
    });
    let ports = Ports {
        hotkeys: Box::new(Fake(Vec::new())),
        store: Box::new(Fake(bindings(count))),
        launcher: Box::new(Fake(Vec::new())),
        files: Box::new(Fake(Vec::new())),
        autostart: Box::new(Fake(Vec::new())),
        layout: Box::new(Fake(Vec::new())),
    };
    let (controller, _) = Controller::start(ports, false);
    let app = cx.new(|_| AppState::for_test(controller));
    let state = app.clone();
    let mut view = None;
    let window = cx.open_window(size(px(760.), px(480.)), |window, cx| {
        let main = cx.new(|cx| MainView::new(state, window, cx));
        view = Some(main.clone());
        Root::new(main, window, cx)
    });
    let mut screen = Screen {
        cx,
        window: window.into(),
        app,
        view: view.expect("the window was built"),
        items: HashMap::new(),
    };
    screen.act(|window, _| window.activate_window());
    screen.find_sidebar_items();
    screen
}

impl Screen<'_> {
    /// Does something in the window, lets it settle and draws one frame.
    fn act<R>(&mut self, action: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = self
            .cx
            .update_window(self.window, |_, window, cx| action(window, cx))
            .expect("the window is open");
        self.cx.run_until_parked();
        self.cx
            .update_window(self.window, |_, window, cx| window.render_frame(cx))
            .expect("the window is open");
        result
    }

    /// Reads something from the last frame.
    fn look<R>(&mut self, read: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.cx
            .update_window(self.window, |_, window, cx| read(window, cx))
            .expect("the window is open")
    }

    /// The test tools do not see the sidebar's items, so this clicks down and up the
    /// sidebar and notes where the page changes. It ends on Shortcuts.
    fn find_sidebar_items(&mut self) {
        let mut page = Page::Shortcuts;
        let steps = (0_u8..12).chain((0..12).rev());
        for y in steps.map(|step| px(20. * f32::from(step) + 50.)) {
            let place = point(px(90.), y);
            self.click_place(place);
            let now = self.view.read_with(self.cx, |view, _| view.nav.page());
            if now != page {
                self.items.insert(now, place);
                page = now;
            }
        }
        assert_eq!(self.items.len(), 4, "{:?}", self.items);
        assert_eq!(page, Page::Shortcuts);
    }

    fn click_place(&mut self, place: Point<Pixels>) {
        self.act(|window, cx| {
            window.pointer_move(place, None, cx);
            window.pointer_down(place, MouseButton::Left, cx);
            window.pointer_up(place, MouseButton::Left, cx);
        });
    }

    /// Presses and releases a key.
    fn press(&mut self, key: &str) {
        self.act(|window, cx| window.press(key, cx));
    }

    /// Presses a key, or repeats it if `held`, without releasing it.
    fn key_down(&mut self, key: &str, held: bool) {
        self.act(|window, cx| window.key_down(key, held, cx));
    }

    fn key_up(&mut self, key: &str) {
        self.act(|window, cx| window.key_up(key, cx));
    }

    fn click(&mut self, key: FocusKey) {
        if let FocusKey::Sidebar(page) = key {
            return self.click_place(self.items[&page]);
        }
        self.act(|window, cx| window.click(key.element_id(), cx));
    }

    fn find(&mut self, key: FocusKey) -> ElementSnapshot {
        self.look(|window, _| window.find(key.element_id()))
    }

    fn is_shown(&mut self, key: FocusKey) -> bool {
        self.look(|window, _| window.try_find(key.element_id()).is_some())
    }

    fn has_focus(&mut self, key: FocusKey) -> bool {
        let view = self.view.clone();
        self.look(|window, cx| {
            let handle = view.read(cx).focus.get(&key);
            handle.is_some_and(|handle| handle.is_focused(window))
        })
    }

    /// Everything that screen readers know under this name.
    fn named(&mut self, name: &str) -> Vec<ElementSnapshot> {
        self.look(|window, _| window.find_all_by_label(name))
    }

    /// The text in the Name box, or `None` if no form is on screen.
    fn name_text(&mut self) -> Option<String> {
        if !self.is_shown(FocusKey::FormCancel) {
            return None;
        }
        let boxes = self.named(NAME);
        let found = boxes.iter().find(|b| b.role() == Some(Role::TextInput))?;
        Some(found.value().unwrap_or_default().to_owned())
    }

    /// Empties the Name box, which has the focus.
    fn clear_name(&mut self) {
        self.press("ctrl-a");
        self.press("backspace");
    }

    fn controller<R>(&mut self, read: impl FnOnce(&Controller) -> R) -> R {
        self.app.read_with(self.cx, |app, _| read(&app.controller))
    }

    /// Changes the controller as something outside the window would.
    fn change(&mut self, change: impl FnOnce(&mut Controller) -> Vec<UiEffect>) {
        self.app.update(self.cx, |app, cx| {
            let effects = change(&mut app.controller);
            app.apply(effects, cx);
            cx.notify();
        });
        self.act(|_, _| ());
    }

    fn is_recording(&mut self) -> bool {
        self.controller(|c| c.recording().is_some_and(|r| r.is_active()))
    }

    fn count(&mut self) -> usize {
        self.controller(|c| c.bindings().len())
    }

    fn list(&mut self) -> ScrollHandle {
        self.view.read_with(self.cx, |view, _| {
            if view.nav.page() == Page::NeedsAttention {
                view.attention_scroll.clone()
            } else {
                view.list_scroll.clone()
            }
        })
    }

    /// How far the list is scrolled down.
    fn scrolled(&mut self) -> Pixels {
        -self.list().offset().y
    }

    /// True if this button is completely inside the visible part of the list, and
    /// the scrollbar does not cover it.
    fn is_in_view(&mut self, key: FocusKey) -> bool {
        let button = self.find(key).bounds();
        let list = self.list().bounds();
        button.top() >= list.top()
            && button.bottom() <= list.bottom()
            && button.left() >= list.left()
            && button.right() <= list.right() - SCROLLBAR
    }

    /// Scrolls down until a row has its name above the edge but its buttons in view.
    /// Returns it and the row after it, which is completely in view.
    fn cut_row(&mut self) -> (BindingId, BindingId) {
        for _ in 0..30 {
            self.press("down");
            let list = self.list();
            let cut = (1..30).find(|&number| {
                // These places do not count the scrolling.
                let row = list.bounds_for_item(number as usize - 1);
                let top = row.map(|row| row.top() + list.offset().y);
                top.is_some_and(|top| top < list.bounds().top())
                    && self.is_in_view(FocusKey::Delete(id(number)))
            });
            if let Some(cut) = cut {
                return (id(cut), id(cut + 1));
            }
        }
        panic!("no row is cut by the edge");
    }

    /// The buttons of the list from the first to the last, in Tab order.
    fn row_buttons(&mut self) -> Vec<FocusKey> {
        let ids: Vec<_> = self.controller(|c| c.shown().map(Binding::id).collect());
        ids.into_iter()
            .flat_map(|id| [FocusKey::Test(id), FocusKey::Edit(id), FocusKey::Delete(id)])
            .collect()
    }
}

/// The width of the scrollbar (SPEC.md 3.10).
const SCROLLBAR: Pixels = px(16.);

fn id(number: u32) -> BindingId {
    BindingId::new(number).expect("a valid id")
}

/// The form of a new shortcut with this name typed, now recording.
fn recording<'a>(name: &str, cx: &'a mut TestAppContext) -> Screen<'a> {
    let mut screen = open(3, cx);
    screen.click(FocusKey::AddShortcut);
    screen.act(|window, cx| window.input(name, cx));
    screen.click(FocusKey::Record);
    assert!(screen.is_recording());
    screen
}

#[gpui_kit::test]
fn the_screen_can_be_built(cx: &mut TestAppContext) {
    let mut screen = open(3, cx);
    assert!(screen.is_shown(FocusKey::AddShortcut));
    assert!(screen.has_focus(FocusKey::Sidebar(Page::Shortcuts)));
    assert_eq!(screen.count(), 3);
}

#[gpui_kit::test]
fn rule_18_holding_esc_ends_only_the_recording(cx: &mut TestAppContext) {
    let mut screen = recording("Sums", cx);
    screen.key_down("escape", false);
    assert!(!screen.is_recording());
    for _ in 0..5 {
        screen.key_down("escape", true);
    }
    assert_eq!(screen.name_text().as_deref(), Some("Sums"));
    screen.key_up("escape");
    assert_eq!(screen.name_text().as_deref(), Some("Sums"));
    // The next press works as usual.
    screen.key_down("escape", false);
    assert_eq!(screen.name_text(), None);
    assert!(screen.has_focus(FocusKey::AddShortcut));
}

#[gpui_kit::test]
fn rule_18_a_second_recording_can_also_be_ended_with_esc(cx: &mut TestAppContext) {
    let mut screen = recording("Sums", cx);
    for _ in 0..2 {
        screen.press("escape");
        assert!(!screen.is_recording());
        assert_eq!(screen.name_text().as_deref(), Some("Sums"));
        screen.click(FocusKey::Record);
        assert!(screen.is_recording());
    }
}

#[gpui_kit::test]
fn rule_18_a_click_while_esc_is_held_does_not_lose_the_next_esc(cx: &mut TestAppContext) {
    // Each of these clicks moves the focus before Esc is released.
    for target in [
        FocusKey::Record,
        FocusKey::Sidebar(Page::Guide),
        FocusKey::FormCancel,
    ] {
        let mut screen = recording("Sums", cx);
        screen.key_down("escape", false);
        screen.click(target);
        screen.key_up("escape");
        // Leave whatever is open and open a new form.
        screen.click(FocusKey::Sidebar(Page::Shortcuts));
        if screen.name_text().is_some() {
            screen.click(FocusKey::FormCancel);
        }
        screen.click(FocusKey::AddShortcut);
        assert!(screen.name_text().is_some());
        screen.press("escape");
        assert_eq!(screen.name_text(), None, "after {target:?}");
    }
}

#[gpui_kit::test]
fn rule_18_esc_works_again_when_released_over_the_delete_question(cx: &mut TestAppContext) {
    let mut screen = recording("Sums", cx);
    screen.key_down("escape", false);
    screen.click(FocusKey::FormCancel);
    screen.click(FocusKey::Delete(id(2)));
    screen.key_up("escape");
    assert!(screen.has_focus(FocusKey::DialogCancel));
    // Esc was released, so this new press must close the question, which gives the
    // focus back to the row.
    screen.press("escape");
    assert!(screen.has_focus(FocusKey::Delete(id(2))));
}

#[gpui_kit::test]
fn rule_18_losing_the_window_focus_ends_the_recording(cx: &mut TestAppContext) {
    let mut screen = recording("Sums", cx);
    let window = screen.window;
    VisualTestContext::from_window(window, screen.cx).deactivate_window();
    assert!(!screen.is_recording());
    assert_eq!(screen.name_text().as_deref(), Some("Sums"));
}

#[gpui_kit::test]
fn rule_18_an_esc_released_in_another_window_is_forgotten(cx: &mut TestAppContext) {
    let mut screen = recording("Sums", cx);
    screen.key_down("escape", false);
    // The key-up goes to the other window.
    let window = screen.window;
    VisualTestContext::from_window(window, screen.cx).deactivate_window();
    screen.act(|window, _| window.activate_window());
    screen.press("escape");
    assert_eq!(screen.name_text(), None);
}

#[gpui_kit::test]
fn focus_3_11_tab_goes_through_30_rows_and_back_in_view(cx: &mut TestAppContext) {
    let mut screen = open(30, cx);
    for page in [Page::Shortcuts, Page::NeedsAttention] {
        // Every program is missing, so both pages show every row.
        screen.change(|controller| {
            let found = (1..=30).map(|number| (id(number), false)).collect();
            // The start and the window's opening each asked once.
            let number = CheckNumber(2);
            controller.handle(AppEvent::ProgramsChecked { number, found }, Instant::now())
        });
        screen.click(FocusKey::Sidebar(page));
        let buttons = screen.row_buttons();
        assert_eq!(buttons.len(), 90);
        // Up to the last control before the rows.
        for _ in 0..20 {
            if screen.has_focus(buttons[0]) {
                break;
            }
            screen.press("tab");
        }
        for &button in &buttons {
            assert!(screen.has_focus(button), "{page:?} {button:?}");
            assert!(screen.is_in_view(button), "{page:?} {button:?}");
            screen.press("tab");
        }
        assert!(!screen.has_focus(buttons[89]));
        if page == Page::NeedsAttention {
            // The way back uses the same code, and one long walk is slow enough.
            continue;
        }
        for &button in buttons.iter().rev() {
            screen.press("shift-tab");
            assert!(screen.has_focus(button), "back, {page:?} {button:?}");
            assert!(screen.is_in_view(button), "back, {page:?} {button:?}");
        }
    }
}

#[gpui_kit::test]
fn focus_3_11_the_sorter_comes_just_before_add_shortcut(cx: &mut TestAppContext) {
    let mut screen = open(3, cx);
    screen.act(|window, cx| window.input("", cx));
    let mut order = Vec::new();
    for _ in 0..6 {
        let known = [
            FocusKey::Sidebar(Page::Shortcuts),
            FocusKey::Sidebar(Page::NeedsAttention),
            FocusKey::Sidebar(Page::Settings),
            FocusKey::Sidebar(Page::Guide),
            FocusKey::AddShortcut,
            FocusKey::Test(id(1)),
        ];
        order.push(known.into_iter().find(|&key| screen.has_focus(key)));
        screen.press("tab");
    }
    // The dropdown is the one without a key of its own.
    let sorter = order.iter().position(Option::is_none);
    assert_eq!(sorter, Some(4), "{order:?}");
    assert_eq!(order[5], Some(FocusKey::AddShortcut));
}

#[gpui_kit::test]
fn focus_3_11_enter_in_the_name_box_does_nothing(cx: &mut TestAppContext) {
    let mut screen = open(3, cx);
    screen.click(FocusKey::Edit(id(1)));
    screen.press("enter");
    assert_eq!(screen.name_text().as_deref(), Some("Item 1"));
    screen.press("escape");
    assert!(screen.has_focus(FocusKey::Edit(id(1))));
}

#[gpui_kit::test]
fn focus_3_11_on_the_test_page(cx: &mut TestAppContext) {
    let mut screen = open(3, cx);
    screen.click(FocusKey::Test(id(2)));
    assert!(screen.has_focus(FocusKey::TestCancel));
    // The 15 seconds are over (R35).
    let end = Instant::now() + Duration::from_secs(16);
    screen.change(|controller| controller.tick(end));
    assert!(screen.has_focus(FocusKey::TestClose));
    screen.press("enter");
    assert!(screen.has_focus(FocusKey::Test(id(2))));
}

/// How a delete question is closed without deleting.
#[derive(Debug, Clone, Copy)]
enum Refusal {
    CancelByMouse,
    CancelByKeyboard,
    Esc,
}

#[gpui_kit::test]
fn focus_3_11_after_a_cancelled_delete(cx: &mut TestAppContext) {
    let mut screen = open(30, cx);
    let delete = FocusKey::Delete(id(3));
    for by_mouse in [true, false] {
        for refusal in [
            Refusal::CancelByMouse,
            Refusal::CancelByKeyboard,
            Refusal::Esc,
        ] {
            let way = format!("mouse: {by_mouse}, {refusal:?}");
            screen.click(FocusKey::Sidebar(Page::Shortcuts));
            if by_mouse {
                screen.click(delete);
            } else {
                for _ in 0..40 {
                    if screen.has_focus(delete) {
                        break;
                    }
                    screen.press("tab");
                }
                screen.press("enter");
            }
            assert!(screen.has_focus(FocusKey::DialogCancel), "{way}");
            match refusal {
                Refusal::CancelByMouse => screen.click(FocusKey::DialogCancel),
                Refusal::CancelByKeyboard => screen.press("enter"),
                Refusal::Esc => screen.press("escape"),
            }
            assert!(screen.has_focus(delete), "{way}");
            assert!(screen.is_in_view(delete), "{way}");
            assert_eq!(screen.count(), 30, "{way}");
        }
    }
}

#[gpui_kit::test]
fn focus_3_11_tab_stays_inside_the_delete_question(cx: &mut TestAppContext) {
    let mut screen = open(3, cx);
    screen.click(FocusKey::Delete(id(2)));
    for key in ["tab", "shift-tab"] {
        assert!(screen.has_focus(FocusKey::DialogCancel));
        screen.press(key);
        assert!(screen.has_focus(FocusKey::DialogDelete), "{key}");
        screen.press(key);
    }
}

#[gpui_kit::test]
fn rule_31_a_confirmed_delete_keeps_the_position(cx: &mut TestAppContext) {
    let mut screen = open(30, cx);
    for _ in 0..3 {
        screen.press("pagedown");
    }
    let button = FocusKey::Delete(screen.cut_row().1);
    let before = screen.scrolled();
    screen.click(button);
    screen.click(FocusKey::DialogDelete);
    assert_eq!(screen.count(), 29);
    assert!(!screen.is_shown(button));
    assert!(screen.has_focus(FocusKey::Sidebar(Page::Shortcuts)));
    assert_eq!(screen.scrolled(), before);
}

#[gpui_kit::test]
fn rule_27_save_needs_a_name_a_combination_and_a_program(cx: &mut TestAppContext) {
    fn can_save(screen: &mut Screen<'_>) -> bool {
        // A button that can be used does not mention it.
        let save = screen.find(FocusKey::Save).disabled() != Some(true);
        let and_test = screen.find(FocusKey::SaveAndTest).disabled() != Some(true);
        assert_eq!(save, and_test);
        save
    }
    let keys = |text: &str| KeyScan::One(text.parse().expect("a combination"));

    // A new shortcut. The program can be chosen only in the Windows file window, so
    // this part stops at the last step before it.
    let mut screen = open(3, cx);
    screen.click(FocusKey::AddShortcut);
    assert!(!can_save(&mut screen));
    screen.act(|window, cx| window.input("Sums", cx));
    assert!(!can_save(&mut screen));
    screen.click(FocusKey::Record);
    screen.change(|controller| controller.key_scanned(keys("Ctrl+Alt+F9")));
    assert!(!screen.is_recording());
    assert!(!can_save(&mut screen));
    screen.press("escape");

    // An existing one has all three.
    screen.click(FocusKey::Edit(id(1)));
    assert!(can_save(&mut screen));
    screen.clear_name();
    assert_eq!(screen.name_text().as_deref(), Some(""));
    assert!(!can_save(&mut screen));
    screen.act(|window, cx| window.input("Sums", cx));
    assert!(can_save(&mut screen));
    // Not while recording, and not with a combination of another shortcut (R13).
    screen.click(FocusKey::Record);
    assert!(!can_save(&mut screen));
    let taken = screen.controller(|c| c.bindings()[1].combo());
    screen.change(|controller| controller.key_scanned(KeyScan::One(taken)));
    assert!(!can_save(&mut screen));
    screen.click(FocusKey::Record);
    screen.change(|controller| controller.key_scanned(keys("Ctrl+Alt+F9")));
    assert!(can_save(&mut screen));
}

#[gpui_kit::test]
fn rule_62_the_form_survives_a_visit_to_guide_and_settings(cx: &mut TestAppContext) {
    let mut screen = open(3, cx);
    screen.click(FocusKey::AddShortcut);
    screen.act(|window, cx| window.input("Sums", cx));
    for page in [Page::Guide, Page::Settings] {
        // The form takes the place of both lists, so either item leads back to it.
        for list in [Page::Shortcuts, Page::NeedsAttention] {
            screen.click(FocusKey::Sidebar(page));
            assert_eq!(screen.name_text(), None, "{page:?}");
            screen.click(FocusKey::Sidebar(list));
            assert_eq!(screen.name_text().as_deref(), Some("Sums"), "{page:?}");
        }
    }
}

#[gpui_kit::test]
fn names_3_11_what_screen_readers_say(cx: &mut TestAppContext) {
    let mut screen = open(3, cx);
    for number in 1..=3 {
        for (key, name) in [
            (FocusKey::Test(id(number)), format!("Test Item {number}")),
            (FocusKey::Edit(id(number)), format!("Edit Item {number}")),
            (
                FocusKey::Delete(id(number)),
                format!("Delete Item {number}"),
            ),
        ] {
            assert_eq!(screen.find(key).label(), Some(name.as_str()));
            assert_eq!(screen.named(&name).len(), 1, "{name}");
        }
    }
    assert_eq!(screen.named("Sort").len(), 1);

    screen.click(FocusKey::Delete(id(2)));
    let named = screen.named("Delete shortcut");
    let is_box =
        |found: &&ElementSnapshot| matches!(found.role(), Some(Role::Dialog | Role::AlertDialog));
    assert_eq!(named.iter().filter(is_box).count(), 1, "{named:?}");
    screen.press("escape");

    screen.click(FocusKey::AddShortcut);
    let named = screen.named("Name");
    let is_text = |found: &&ElementSnapshot| found.role() == Some(Role::TextInput);
    assert_eq!(named.iter().filter(is_text).count(), 1, "{named:?}");
    assert_eq!(
        named.iter().find(is_text).and_then(|n| n.focused()),
        Some(true)
    );
}

#[gpui_kit::test]
fn rule_70_a_saved_shortcut_is_scrolled_into_view(cx: &mut TestAppContext) {
    let mut screen = open(30, cx);
    screen.change(|controller| controller.set_sort(SortOrder::NameAToZ));
    let edit = FocusKey::Edit(id(1));
    // The new name moves it from the first row to the last, and back.
    for (name, last) in [("Zebra", true), ("Aardvark", false)] {
        screen.click(edit);
        screen.clear_name();
        screen.act(|window, cx| window.input(name, cx));
        screen.click(FocusKey::Save);
        assert_eq!(screen.name_text(), None);
        let place = screen.controller(|c| c.shown().position(|b| b.id() == id(1)));
        assert_eq!(place, Some(if last { 29 } else { 0 }));
        assert!(screen.is_in_view(edit), "{name}");
        assert!(screen.has_focus(edit), "{name}");
        assert_eq!(screen.scrolled() > px(0.), last, "{name}");
    }
}

#[gpui_kit::test]
fn rule_70_nothing_scrolls_when_the_row_is_in_view(cx: &mut TestAppContext) {
    let mut screen = open(30, cx);
    for _ in 0..2 {
        screen.press("pagedown");
    }
    let (_, row) = screen.cut_row();
    let before = screen.scrolled();
    assert!(before > px(0.));
    screen.click(FocusKey::Edit(row));
    screen.click(FocusKey::FormCancel);
    assert_eq!(screen.scrolled(), before, "after Cancel");
    screen.click(FocusKey::Edit(row));
    screen.act(|window, cx| window.input("x", cx));
    screen.click(FocusKey::Save);
    assert_eq!(screen.scrolled(), before, "after Save");
    screen.click(FocusKey::Test(row));
    screen.click(FocusKey::TestCancel);
    assert_eq!(screen.scrolled(), before, "after a test");
    assert!(screen.has_focus(FocusKey::Test(row)));
    screen.click(FocusKey::Delete(row));
    screen.press("escape");
    assert_eq!(screen.scrolled(), before, "after a delete question");
}

#[gpui_kit::test]
fn rule_70_a_button_already_in_view_does_not_scroll_the_list(cx: &mut TestAppContext) {
    let mut screen = open(30, cx);
    for _ in 0..2 {
        screen.press("pagedown");
    }
    let (row, _) = screen.cut_row();
    let before = screen.scrolled();
    screen.click(FocusKey::Edit(row));
    screen.click(FocusKey::FormCancel);
    assert!(screen.has_focus(FocusKey::Edit(row)));
    // "Only as far as needed to show the control": here that is not at all.
    assert_eq!(screen.scrolled(), before);
}

#[gpui_kit::test]
fn rule_70_a_row_scrolled_away_is_shown_when_it_gets_the_focus_back(cx: &mut TestAppContext) {
    let mut screen = open(30, cx);
    for button in [
        FocusKey::Test(id(2)),
        FocusKey::Edit(id(2)),
        FocusKey::Delete(id(2)),
    ] {
        // Focus the button, scroll it out of view and then press it.
        screen.press("home");
        screen.click(FocusKey::Sidebar(Page::Shortcuts));
        for _ in 0..20 {
            if screen.has_focus(button) {
                break;
            }
            screen.press("tab");
        }
        screen.press("end");
        assert!(!screen.is_in_view(button));
        assert!(screen.has_focus(button));
        screen.press("enter");
        assert!(!screen.has_focus(button), "{button:?}");
        screen.press("escape");
        assert!(screen.has_focus(button), "{button:?}");
        assert!(screen.is_in_view(button), "{button:?}");
    }
}

#[gpui_kit::test]
fn rule_70_sorting_goes_to_the_top_and_keeps_the_focus(cx: &mut TestAppContext) {
    let mut screen = open(30, cx);
    screen.press("end");
    assert!(screen.scrolled() > px(0.));
    // With the keyboard: open it, one down, choose.
    let sorter = screen.view.read_with(screen.cx, |view, cx| {
        gpui_kit::Focusable::focus_handle(&view.sort, cx)
    });
    screen.act(|window, cx| sorter.focus(window, cx));
    for key in ["enter", "down", "enter"] {
        screen.press(key);
    }
    assert_ne!(screen.controller(Controller::sort), SortOrder::OldestFirst);
    assert_eq!(screen.scrolled(), px(0.));
    assert!(screen.look(|window, cx| sorter.contains_focused(window, cx)));
    screen.press("tab");
    assert!(screen.has_focus(FocusKey::AddShortcut));
}

#[gpui_kit::test]
fn scroll_3_11_keys_move_through_the_whole_list(cx: &mut TestAppContext) {
    let mut screen = open(30, cx);
    let (first, last) = (FocusKey::Delete(id(1)), FocusKey::Delete(id(30)));
    let page = screen.list().bounds().size.height;
    screen.press("end");
    let end = screen.scrolled();
    assert_eq!(end, screen.list().max_offset().y);
    assert!(screen.is_in_view(last));
    // Nothing but the row's own space is left below it.
    let left = screen.list().bounds().bottom() - screen.find(last).bounds().bottom();
    assert!(left <= px(12.), "{left:?}");
    screen.press("home");
    assert_eq!(screen.scrolled(), px(0.));
    assert!(screen.is_in_view(first));
    screen.press("pagedown");
    assert_eq!(screen.scrolled(), page);
    screen.press("down");
    assert!(screen.scrolled() > page);
    screen.press("up");
    screen.press("pageup");
    assert_eq!(screen.scrolled(), px(0.));
    // Page Down alone also reaches the end, and stops there.
    for _ in 0..30 {
        screen.press("pagedown");
    }
    assert_eq!(screen.scrolled(), end);
}

#[gpui_kit::test]
fn scroll_3_10_pages_that_fit_do_not_scroll(cx: &mut TestAppContext) {
    let mut screen = open(3, cx);
    assert_eq!(screen.list().max_offset().y, px(0.));
    screen.click(FocusKey::AddShortcut);
    let form = |screen: &mut Screen<'_>| {
        let scroll = screen
            .view
            .read_with(screen.cx, |view, _| view.form_scroll.clone());
        scroll.max_offset().y
    };
    assert_eq!(form(&mut screen), px(0.));
    // If a message makes it scroll, the scrollbar still covers no button.
    let edge = screen.look(|window, _| window.viewport_size().width);
    for key in [FocusKey::Record, FocusKey::Browse, FocusKey::Save] {
        assert!(screen.find(key).bounds().right() <= edge - SCROLLBAR);
    }
}
