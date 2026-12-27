//! The two lists, Shortcuts and Needs attention, with the sort dropdown (SPEC.md
//! 3.1, 3.7 and R70).

use gpui_kit::{
    AnyElement, App, Context, ElementId, Focusable as _, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, ScrollHandle, SharedString, Size,
    StatefulInteractiveElement as _, Styled as _, Window,
    component::scroll::ScrollableElement as _,
    component::{searchable_list::SearchableListItem, select::Select},
    div,
    prelude::FluentBuilder as _,
    px,
};

use crate::{
    controller::Status,
    messages::{
        ACTIVE, ADD_SHORTCUT, DELETE, EDIT, Message, NEEDS_ATTENTION, PROGRAM_NOT_FOUND,
        READ_THE_GUIDE, SHORTCUTS, SORT, SORT_PREFIX, TEST, UNAVAILABLE,
    },
    model::BindingId,
    navigation::Page,
    sorting::SortOrder,
    ui::{
        main_window::MainView,
        theme::{ACTIVE as ACTIVE_COLOUR, BUTTON, COMBO, MONO_FONT, ROW_LINE, SECONDARY, WARNING},
        widgets::{ButtonSpec, FocusKey, cut_text, keyboard_focus, outline},
    },
};

/// One choice of the sort dropdown.
#[derive(Debug, Clone)]
pub(crate) struct SortItem(SortOrder);

impl SearchableListItem for SortItem {
    type Value = SortOrder;

    fn title(&self) -> SharedString {
        self.0.label().into()
    }

    fn value(&self) -> &SortOrder {
        &self.0
    }
}

pub(crate) fn sort_items() -> Vec<SortItem> {
    SortOrder::ALL.map(SortItem).to_vec()
}

/// What one row shows.
struct Row {
    id: BindingId,
    name: String,
    combo: String,
    file_name: String,
    path: String,
    status: Status,
}

/// The height of a row's line of buttons: a button and its outline.
const BUTTON_LINE: f32 = 34.;
/// The space above and below the content of a row.
const ROW_PADDING: f32 = 8.;

/// What decides where the rows of a list are: the page, and the window's size
/// and number of banners.
pub(crate) type ListSurroundings = (Page, Size<Pixels>, usize);

/// The page heading in Segoe UI Light 30.
pub(crate) fn heading(text: &'static str) -> gpui_kit::Div {
    div()
        .flex_1()
        .text_size(px(30.))
        .font_weight(FontWeight::LIGHT)
        .child(text)
}

impl MainView {
    fn rows(&self, problems_only: bool, cx: &App) -> Vec<Row> {
        let controller = self.controller(cx);
        controller
            .shown()
            .map(|binding| Row {
                id: binding.id(),
                name: binding.name().to_string(),
                combo: binding.combo().to_string(),
                file_name: binding.program().file_name(),
                path: binding.program().as_path().display().to_string(),
                status: controller.status(binding.id()),
            })
            .filter(|row| !problems_only || row.status != Status::Active)
            .collect()
    }

    fn row(
        &mut self,
        row: Row,
        first: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = row.id;
        let part = |name: &str| ElementId::Name(format!("{name}-{}", id.get()).into());
        let (status, colour) = match row.status {
            Status::Active => (ACTIVE, ACTIVE_COLOUR),
            Status::Unavailable => (UNAVAILABLE, WARNING),
            Status::ProgramMissing => (PROGRAM_NOT_FOUND, WARNING),
        };
        // Screen readers hear which shortcut a button belongs to (3.11).
        let spoken = |label: &str| format!("{label} {}", row.name);
        let test = self.view_button(
            ButtonSpec::new(FocusKey::Test(id), TEST).spoken(spoken(TEST)),
            window,
            cx,
            {
                move |view, window, cx| {
                    view.opener = Some(FocusKey::Test(id));
                    view.start_test(id, window, cx);
                }
            },
        );
        let edit = self.view_button(
            ButtonSpec::new(FocusKey::Edit(id), EDIT).spoken(spoken(EDIT)),
            window,
            cx,
            {
                move |view, window, cx| {
                    view.opener = Some(FocusKey::Edit(id));
                    view.open_form(Some(id), window, cx);
                }
            },
        );
        let delete = self.view_button(
            ButtonSpec::new(FocusKey::Delete(id), DELETE).spoken(spoken(DELETE)),
            window,
            cx,
            move |view, window, cx| view.ask_delete(id, window, cx),
        );
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(4.))
            .py(px(ROW_PADDING))
            .when(!first, |d| d.border_t_1().border_color(ROW_LINE.color()))
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .child(cut_text(part("name"), row.name.clone(), row.name).flex_1())
                    .child(
                        cut_text(part("keys"), row.combo.clone(), row.combo)
                            .w(px(180.))
                            .flex_shrink_0()
                            .font_family(MONO_FONT)
                            .text_color(COMBO.color()),
                    )
                    .child(
                        cut_text(part("program"), row.file_name, row.path)
                            .flex_1()
                            .text_color(SECONDARY.color()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(BUTTON_LINE))
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(colour.color())
                            .child(status),
                    )
                    .child(test)
                    .child(edit)
                    .child(delete),
            )
            .into_any_element()
    }

    fn surroundings(&self, window: &Window, cx: &App) -> ListSurroundings {
        let banners = self.app.read(cx).banners.messages().len();
        (self.nav.page(), window.viewport_size(), banners)
    }

    /// Asks the list to show this row, unless its buttons are already fully in
    /// view: R70 scrolls only as far as needed. If where they are is not known,
    /// the row is shown to be safe.
    pub(crate) fn reveal_if_hidden(&mut self, id: BindingId, window: &Window, cx: &App) {
        let problems_only = self.nav.page() == Page::NeedsAttention;
        let scroll = if problems_only {
            &self.attention_scroll
        } else {
            &self.list_scroll
        };
        let rows = self.rows(problems_only, cx);
        let in_view = self.list_drawn_in == Some(self.surroundings(window, cx))
            && rows
                .iter()
                .position(|row| row.id == id)
                .and_then(|index| scroll.bounds_for_item(index))
                .is_some_and(|row| {
                    // The row's place does not count the scrolling.
                    let bottom = row.bottom() + scroll.offset().y - px(ROW_PADDING);
                    let view = scroll.bounds();
                    bottom - px(BUTTON_LINE) >= view.top() && bottom <= view.bottom()
                });
        if !in_view {
            self.reveal = Some(id);
        }
    }

    /// The scrolling part of a list page. Each row is a direct child, so that the
    /// scroll handle can be asked to show one.
    fn list(
        &mut self,
        rows: Vec<Row>,
        scroll: &ScrollHandle,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        self.list_drawn_in = Some(self.surroundings(window, cx));
        if let Some(id) = self.reveal.take()
            && let Some(index) = rows.iter().position(|row| row.id == id)
        {
            scroll.scroll_to_item(index);
        }
        let mut list = div()
            .id("list")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(scroll)
            // Keeps the scrollbar off the buttons.
            .pr(px(20.));
        for (index, row) in rows.into_iter().enumerate() {
            list = list.child(self.row(row, index == 0, window, cx));
        }
        // Added after the rows, so that a row's child index is its row number.
        list.vertical_scrollbar(scroll)
    }

    pub(crate) fn shortcuts_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let controller = self.controller(cx);
        let (blocked, full) = (controller.is_blocked(), controller.is_full());
        let empty = controller.bindings().is_empty();

        // The dropdown comes before the button, also in the Tab order.
        let dropdown = (!blocked).then(|| {
            let handle = self.sort.focus_handle(cx);
            outline(
                keyboard_focus(&handle, window),
                div().w(px(190.)).child(
                    Select::new(&self.sort)
                        .title_prefix(SORT_PREFIX)
                        .accessibility_label(SORT)
                        .bg(BUTTON.color()),
                ),
            )
        });
        let add = self.view_button(
            ButtonSpec::new(FocusKey::AddShortcut, ADD_SHORTCUT).enabled(!blocked && !full),
            window,
            cx,
            |view, window, cx| {
                view.opener = Some(FocusKey::AddShortcut);
                view.open_form(None, window, cx);
            },
        );
        let body = if blocked {
            div()
                .pr(px(20.))
                .child(Message::NotOpened.to_string())
                .into_any_element()
        } else if empty {
            let read = self.view_button(
                ButtonSpec::new(FocusKey::ReadGuide, READ_THE_GUIDE),
                window,
                cx,
                |view, window, cx| {
                    view.select_page(Page::Guide, cx);
                    view.focus_on(FocusKey::Sidebar(Page::Guide), window, cx);
                },
            );
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(12.))
                .pr(px(20.))
                .child(Message::EmptyList.to_string())
                .child(read)
                .into_any_element()
        } else {
            let rows = self.rows(false, cx);
            let scroll = self.list_scroll.clone();
            self.list(rows, &scroll, window, cx).into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .py(px(20.))
            .pl(px(20.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .pr(px(20.))
                    .child(heading(SHORTCUTS))
                    .children(dropdown)
                    .child(add),
            )
            .when(full, |d| {
                d.child(div().pr(px(20.)).child(Message::LimitReached.to_string()))
            })
            .child(body)
            .into_any_element()
    }

    pub(crate) fn attention_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let blocked = self.controller(cx).is_blocked();
        let rows = self.rows(true, cx);
        let body = if blocked {
            div()
                .pr(px(20.))
                .child(Message::NotOpened.to_string())
                .into_any_element()
        } else if rows.is_empty() {
            // R70: the saved shortcut is not on this page, so forget it.
            self.reveal = None;
            div()
                .pr(px(20.))
                .child(Message::NothingNeedsAttention.to_string())
                .into_any_element()
        } else {
            let scroll = self.attention_scroll.clone();
            self.list(rows, &scroll, window, cx).into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .py(px(20.))
            .pl(px(20.))
            .child(div().flex().pr(px(20.)).child(heading(NEEDS_ATTENTION)))
            .child(body)
            .into_any_element()
    }
}
