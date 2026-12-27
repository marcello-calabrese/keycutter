//! The window: title strip, banners, the delete question, the keyboard, and moving
//! between pages. A new one is made each time the window opens.

use std::{collections::HashMap, time::Instant};

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, HighlightStyle,
    InteractiveElement as _, IntoElement, KeyUpEvent, Keystroke, KeystrokeEvent,
    ModifiersChangedEvent, ParentElement as _, Render, ScrollHandle, Styled as _, StyledText,
    Subscription, Window,
    assets::IconName,
    component::{
        Icon, IndexPath, TitleBar, WindowExt as _,
        button::Button,
        select::{SelectEvent, SelectState},
    },
    div,
    prelude::FluentBuilder as _,
    px,
};

use crate::{
    controller::{Controller, KeyScan, Status, UiEffect},
    messages::{CANCEL, CLOSE, DELETE, DELETE_TITLE, Message},
    model::BindingId,
    navigation::{Navigation, Page, Task},
    platform::keys,
    sorting::SortOrder,
    test_session::TestState,
    ui::{
        app::AppState,
        form::Form,
        shortcuts_page::{ListSurroundings, SortItem, sort_items},
        theme::{BUTTON, MAIN, STRIP, TEXT, WARNING},
        widgets::{ButtonSpec, FocusKey, button, keyboard_focus, outline},
    },
};

/// How far an arrow key scrolls.
const LINE: f32 = 40.;

/// The window's content. It holds only things that may be lost on closing.
pub(crate) struct MainView {
    pub(crate) app: Entity<AppState>,
    pub(crate) nav: Navigation,
    pub(crate) form: Option<Form>,
    pub(crate) sort: Entity<SelectState<Vec<SortItem>>>,
    pub(crate) list_scroll: ScrollHandle,
    pub(crate) attention_scroll: ScrollHandle,
    pub(crate) guide_scroll: ScrollHandle,
    pub(crate) form_scroll: ScrollHandle,
    /// A shortcut to scroll to when a list next shows (R70).
    pub(crate) reveal: Option<BindingId>,
    /// What the list was last drawn in, so that old row places are not trusted.
    pub(crate) list_drawn_in: Option<ListSurroundings>,
    pub(crate) focus: HashMap<FocusKey, FocusHandle>,
    /// The button that opened the form, test or question.
    pub(crate) opener: Option<FocusKey>,
    /// Whether the test on screen was still waiting when last looked at.
    test_waiting: bool,
    /// Ctrl or Alt was held during this recording.
    ctrl_alt_held: bool,
    /// The key that ended a recording; its repeats are swallowed until released.
    swallow: Option<String>,
    /// Esc did its work and is still held: ignore it until its key-up (R18).
    pub(crate) swallow_escape: bool,
    _subscriptions: Vec<Subscription>,
}

impl MainView {
    pub(crate) fn new(app: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // R46, R55: try again and read again each time the window opens.
        app.update(cx, |app, cx| {
            let effects = app.controller.window_opened();
            app.apply(effects, cx);
        });
        let choice = app.read(cx).controller.sort();
        let selected = SortOrder::ALL.iter().position(|&s| s == choice);
        let sort =
            cx.new(|cx| SelectState::new(sort_items(), selected.map(IndexPath::new), window, cx));

        let view = cx.entity().downgrade();
        let this_window = window.window_handle();
        let subscriptions = vec![
            cx.observe_in(&app, window, |view, _, window, cx| view.sync(window, cx)),
            cx.subscribe_in(
                &sort,
                window,
                |view, _, event: &SelectEvent<Vec<SortItem>>, _, cx| {
                    let SelectEvent::Confirm(choice) = event;
                    if let Some(choice) = *choice {
                        view.choose_sort(choice, cx);
                    }
                },
            ),
            // R18: losing focus ends a recording.
            cx.observe_window_activation(window, |view, window, cx| {
                if !window.is_window_active() {
                    view.stop_recording(cx);
                    // The key-up now goes to another window.
                    view.swallow_escape = false;
                }
            }),
            // Sees each keystroke before anything else in the window does.
            cx.intercept_keystrokes(move |event, window, cx| {
                if window.window_handle() != this_window {
                    return;
                }
                let _ = view.update(cx, |view, cx| {
                    if view.keystroke(event, window, cx) {
                        cx.stop_propagation();
                    }
                });
            }),
        ];

        let mut view = Self {
            app,
            nav: Navigation::new(),
            form: None,
            sort,
            list_scroll: ScrollHandle::new(),
            attention_scroll: ScrollHandle::new(),
            guide_scroll: ScrollHandle::new(),
            form_scroll: ScrollHandle::new(),
            reveal: None,
            list_drawn_in: None,
            focus: HashMap::new(),
            opener: None,
            test_waiting: false,
            ctrl_alt_held: false,
            swallow: None,
            swallow_escape: false,
            _subscriptions: subscriptions,
        };
        view.focus_on(FocusKey::Sidebar(Page::Shortcuts), window, cx);
        view
    }

    pub(crate) fn controller<'a>(&self, cx: &'a App) -> &'a Controller {
        &self.app.read(cx).controller
    }

    /// Calls the controller and carries out what it asks.
    pub(crate) fn command(
        &mut self,
        cx: &mut Context<Self>,
        command: impl FnOnce(&mut Controller) -> Vec<UiEffect>,
    ) {
        self.app.update(cx, |app, cx| {
            let effects = command(&mut app.controller);
            app.apply(effects, cx);
        });
        cx.notify();
    }

    /// Takes over changes that came from outside the window.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // R19: a registered combination can end a recording.
        self.take_recording(cx);
        // When the wait ends, focus moves from Cancel to Close (3.11).
        let waiting = self
            .controller(cx)
            .test()
            .is_some_and(|test| matches!(test.state(), TestState::Waiting { .. }));
        let shown = matches!(self.nav.visible_task(), Some(Task::Test(_)));
        if self.test_waiting && !waiting && shown {
            self.focus_on(FocusKey::TestClose, window, cx);
        }
        self.test_waiting = waiting;
        cx.notify();
    }

    pub(crate) fn select_page(&mut self, page: Page, cx: &mut Context<Self>) {
        let leaving = self.nav.select(page);
        if leaving.stop_recording {
            self.stop_recording(cx);
        }
        if leaving.cancel_test {
            self.command(cx, |controller| {
                controller.cancel_test();
                vec![UiEffect::Refresh]
            });
        }
        match page {
            // R66: the guide opens at the top each time.
            Page::Guide => self.guide_scroll.set_offset(Default::default()),
            Page::Settings => self.command(cx, Controller::settings_opened),
            Page::Shortcuts | Page::NeedsAttention => {}
        }
        cx.notify();
    }

    fn choose_sort(&mut self, choice: SortOrder, cx: &mut Context<Self>) {
        if choice == self.controller(cx).sort() {
            return;
        }
        self.command(cx, |controller| controller.set_sort(choice));
        // R70: a new order starts at the top.
        self.list_scroll.set_offset(Default::default());
        self.attention_scroll.set_offset(Default::default());
    }

    pub(crate) fn start_test(
        &mut self,
        id: BindingId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.form = None;
        self.nav.open(Task::Test(id));
        self.command(cx, |controller| controller.start_test(id, Instant::now()));
        let waiting = self
            .controller(cx)
            .test()
            .is_some_and(|test| matches!(test.state(), TestState::Waiting { .. }));
        self.test_waiting = waiting;
        let key = if waiting {
            FocusKey::TestCancel
        } else {
            FocusKey::TestClose
        };
        self.focus_on(key, window, cx);
    }

    /// Closes a form or test and gives the focus back (3.11).
    pub(crate) fn close_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_recording(cx);
        self.form = None;
        self.nav.close_task();
        self.command(cx, |controller| {
            controller.cancel_test();
            vec![UiEffect::Refresh]
        });
        self.restore_focus(window, cx);
    }

    /// True if the button under this key is on the current list page.
    fn is_on_screen(&self, key: FocusKey, cx: &App) -> bool {
        let controller = self.controller(cx);
        let page = self.nav.page();
        let listed = |id| {
            controller.binding(id).is_some()
                && (page == Page::Shortcuts || controller.status(id) != Status::Active)
        };
        match key {
            FocusKey::Test(id) | FocusKey::Edit(id) | FocusKey::Delete(id) => listed(id),
            FocusKey::AddShortcut => {
                page == Page::Shortcuts && !controller.is_full() && !controller.is_blocked()
            }
            FocusKey::ReadGuide => page == Page::Shortcuts && controller.bindings().is_empty(),
            _ => false,
        }
    }

    fn restore_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self
            .opener
            .take()
            .filter(|&key| self.is_on_screen(key, cx))
            .unwrap_or(FocusKey::Sidebar(self.nav.page()));
        // The scrollbar follows only focus moved by keys, so the list is told.
        if let FocusKey::Test(id) | FocusKey::Edit(id) | FocusKey::Delete(id) = key {
            self.reveal_if_hidden(id, window, cx);
        }
        self.focus_on(key, window, cx);
    }

    /// Opens the delete question (R31).
    pub(crate) fn ask_delete(
        &mut self,
        id: BindingId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(binding) = self.controller(cx).binding(id) else {
            return;
        };
        let question = Message::ConfirmDelete {
            name: binding.name().clone(),
            combo: binding.combo(),
        }
        .to_string();
        // The box gives the focus back to whatever had it. A mouse click does not
        // always focus the button, so it is focused here.
        self.focus_on(FocusKey::Delete(id), window, cx);
        self.reveal_if_hidden(id, window, cx);
        let cancel = self.focus_handle_for(FocusKey::DialogCancel, cx);
        let delete = self.focus_handle_for(FocusKey::DialogDelete, cx);
        let view = cx.entity().downgrade();
        let cancel_focus = cancel.clone();
        // The box lies outside #root, so the key-up of a held Esc would be missed (6.6).
        self.swallow_escape = false;
        window.open_dialog(cx, move |dialog, window, _| {
            let view = view.clone();
            let cancel_button = button(
                ButtonSpec::new(FocusKey::DialogCancel, CANCEL),
                &cancel,
                window,
                |window, cx| window.close_dialog(cx),
            );
            let delete_button = button(
                ButtonSpec::new(FocusKey::DialogDelete, DELETE),
                &delete,
                window,
                move |window, cx| {
                    window.close_dialog(cx);
                    let _ = view.update(cx, |view, cx| view.delete(id, window, cx));
                },
            );
            dialog
                // As plain text the title also names the box for screen readers,
                // and the library draws it at 16 px (3.10).
                .title(DELETE_TITLE)
                // The box is outside the window's root, so the text size is set.
                .text_size(px(14.))
                .overlay_closable(false)
                .close_button(false)
                .centered()
                // Enter presses the focused button and nothing else.
                .on_ok(|_, _, _| false)
                .bg(STRIP.color())
                .text_color(TEXT.color())
                .child(question.clone())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(cancel_button)
                        .child(delete_button),
                )
        });
        cancel_focus.focus(window, cx);
    }

    fn delete(&mut self, id: BindingId, window: &mut Window, cx: &mut Context<Self>) {
        self.command(cx, |controller| controller.delete(id));
        // If it failed, the dialog has already given the focus back.
        if self.controller(cx).binding(id).is_none() {
            self.focus_on(FocusKey::Sidebar(self.nav.page()), window, cx);
        }
    }

    pub(crate) fn start_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.form else {
            return;
        };
        let editing = form.editing;
        self.ctrl_alt_held = false;
        // The focus must be inside the window for modifier changes to arrive.
        self.focus_on(FocusKey::Record, window, cx);
        self.command(cx, |controller| {
            controller.start_recording(editing);
            Vec::new()
        });
    }

    pub(crate) fn stop_recording(&mut self, cx: &mut Context<Self>) {
        if self.is_recording(cx) {
            self.command(cx, |controller| {
                controller.stop_recording();
                vec![UiEffect::Refresh]
            });
        }
    }

    pub(crate) fn is_recording(&self, cx: &App) -> bool {
        self.controller(cx)
            .recording()
            .is_some_and(|recording| recording.is_active())
    }

    /// Returns true if the keystroke must go no further.
    fn keystroke(
        &mut self,
        event: &KeystrokeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let stroke = &event.keystroke;
        if stroke.key == "escape"
            && (self.swallow_escape || self.form.as_ref().is_some_and(Form::is_picking))
        {
            return true;
        }
        if self.is_recording(cx) {
            return self.record_keystroke(stroke, cx);
        }
        // Repeats of a held combination still carry Ctrl or Alt.
        let held = stroke.modifiers.control || stroke.modifiers.alt;
        if held && self.swallow.as_deref() == Some(stroke.key.as_str()) {
            return true;
        }
        if window.has_active_dialog(cx) || stroke.modifiers.modified() {
            return false;
        }
        if stroke.key == "escape" && self.nav.visible_task().is_some() {
            self.close_task(window, cx);
            return true;
        }
        self.scroll_by_key(&stroke.key, window, cx)
    }

    fn record_keystroke(&mut self, stroke: &Keystroke, cx: &mut Context<Self>) -> bool {
        // A modifier released on its own must pass, or the modifiers-changed
        // event that follows it is lost (SPEC.md 6.6).
        if stroke.is_modifier_key() {
            return false;
        }
        let held = stroke.modifiers;
        if stroke.key == "escape" && !(held.control || held.alt || held.shift || held.platform) {
            self.stop_recording(cx);
            self.swallow_escape = true;
            return true;
        }
        let scan = keys::scan();
        self.ctrl_alt_held |= held.control || held.alt;
        self.command(cx, |controller| controller.key_scanned(scan));
        // R17: without Ctrl or Alt, this key's press is already over.
        if !self.ctrl_alt_held && !matches!(scan, KeyScan::One(_)) {
            self.command(cx, Controller::modifiers_released);
        }
        self.take_recording(cx);
        if !self.is_recording(cx) {
            self.swallow = Some(stroke.key.clone());
        }
        true
    }

    fn key_released(&mut self, event: &KeyUpEvent, _: &mut Window, _: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            self.swallow_escape = false;
        }
    }

    fn modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let held = event.modifiers;
        self.ctrl_alt_held |= held.control || held.alt;
        if held.control || held.alt || held.shift || held.platform {
            return;
        }
        self.swallow = None;
        // R17: Shift alone, with no key, says nothing.
        let tell = std::mem::take(&mut self.ctrl_alt_held);
        if tell && self.is_recording(cx) {
            self.command(cx, Controller::modifiers_released);
        }
    }

    /// 3.11: arrows, Page Up, Page Down, Home and End scroll a list or the guide.
    fn scroll_by_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.sort.focus_handle(cx).contains_focused(window, cx) {
            return false;
        }
        let scroll = match self.nav.page() {
            _ if self.nav.visible_task().is_some() => return false,
            Page::Shortcuts => &self.list_scroll,
            Page::NeedsAttention => &self.attention_scroll,
            Page::Guide => &self.guide_scroll,
            Page::Settings => return false,
        };
        let page = scroll.bounds().size.height;
        // Offsets are zero at the top and negative further down.
        let lowest = -scroll.max_offset().y;
        let mut offset = scroll.offset();
        offset.y = match key {
            "up" => offset.y + px(LINE),
            "down" => offset.y - px(LINE),
            "pageup" => offset.y + page,
            "pagedown" => offset.y - page,
            "home" => px(0.),
            "end" => lowest,
            _ => return false,
        }
        .clamp(lowest, px(0.));
        scroll.set_offset(offset);
        cx.notify();
        true
    }

    fn banners(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let messages = self.app.read(cx).banners.messages().to_vec();
        let mut list = div().flex().flex_col().gap(px(8.)).px(px(20.)).pt(px(12.));
        for (index, message) in messages.iter().enumerate() {
            let prefix = message.prefix();
            let text = StyledText::new(format!("{prefix} {message}")).with_highlights([(
                0..prefix.len(),
                HighlightStyle {
                    color: Some(WARNING.color().into()),
                    ..Default::default()
                },
            )]);
            let close = message.can_be_closed().then(|| {
                let key = FocusKey::BannerClose(index);
                let handle = self.focus_handle_for(key, cx);
                let app = self.app.clone();
                outline(
                    keyboard_focus(&handle, window),
                    Button::new(key.element_id())
                        .icon(Icon::new(IconName::Close))
                        .accessibility_label(CLOSE)
                        .track_focus(&handle)
                        .on_click(move |_, _, cx| {
                            app.update(cx, |app, cx| {
                                app.banners.close(index);
                                cx.notify();
                            });
                        }),
                )
            });
            list = list.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .p(px(8.))
                    .rounded(px(6.))
                    .bg(BUTTON.color())
                    .child(div().flex_1().min_w_0().child(text))
                    .children(close),
            );
        }
        list.when(messages.is_empty(), |list| list.pt_0())
            .into_any_element()
    }

    fn page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.nav.visible_task() {
            Some(Task::Form(_)) => self.form_page(window, cx),
            Some(Task::Test(_)) => self.test_page(window, cx),
            None => match self.nav.page() {
                Page::Shortcuts => self.shortcuts_page(window, cx),
                Page::NeedsAttention => self.attention_page(window, cx),
                Page::Settings => self.settings_page(window, cx),
                Page::Guide => self.guide_page(),
            },
        }
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sidebar = self.sidebar(window, cx);
        let banners = self.banners(window, cx);
        let page = self.page(window, cx);
        div()
            .id("root")
            .size_full()
            .flex()
            .text_size(px(14.))
            .text_color(TEXT.color())
            .bg(MAIN.color())
            .on_modifiers_changed(cx.listener(Self::modifiers_changed))
            .capture_key_up(cx.listener(Self::key_released))
            .child(sidebar)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    // The default strip is a gradient, so the colour is set.
                    .child(TitleBar::new().bg(STRIP.color()))
                    .child(banners)
                    .child(div().flex_1().min_h_0().child(page)),
            )
    }
}
