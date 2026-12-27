//! Small pieces used by several pages: focus handles, outlines and buttons.

use gpui_kit::{
    AnyElement, App, Context, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    component::{Disableable as _, button::Button, tooltip::Tooltip},
    div, px, transparent_black,
};

use crate::{
    model::BindingId,
    navigation::Page,
    ui::{
        main_window::MainView,
        theme::{BUTTON, MUTED, WORKS},
    },
};

/// Everything that can get the keyboard focus and is remembered by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum FocusKey {
    Sidebar(Page),
    BannerClose(usize),
    AddShortcut,
    ReadGuide,
    Test(BindingId),
    Edit(BindingId),
    Delete(BindingId),
    Record,
    Browse,
    FormCancel,
    SaveAndTest,
    Save,
    TestCancel,
    TestAgain,
    TestClose,
    Switch,
    DialogCancel,
    DialogDelete,
}

impl FocusKey {
    pub(crate) fn element_id(self) -> ElementId {
        ElementId::Name(format!("{self:?}").into())
    }
}

/// True if focus got here by keyboard, so an outline must show.
pub(crate) fn keyboard_focus(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window) && window.last_input_was_keyboard()
}

/// A 1 px outline around a control which draws its own 1 px one when focused,
/// making the 2 px of SPEC.md 3.10. It takes its space even when invisible, so
/// nothing moves.
pub(crate) fn outline(focused: bool, child: impl IntoElement) -> gpui_kit::Div {
    div()
        .flex_shrink_0()
        .rounded(px(8.))
        .border_1()
        .border_color(if focused {
            WORKS.color().into()
        } else {
            transparent_black()
        })
        .child(child)
}

/// Which button, what it says, and whether it can be used.
#[derive(Debug, Clone)]
pub(crate) struct ButtonSpec {
    pub(crate) key: FocusKey,
    pub(crate) label: &'static str,
    pub(crate) enabled: bool,
    /// What screen readers say, if not the label.
    pub(crate) spoken: Option<String>,
}

impl ButtonSpec {
    /// A button that can be used.
    pub(crate) fn new(key: FocusKey, label: &'static str) -> Self {
        Self {
            key,
            label,
            enabled: true,
            spoken: None,
        }
    }

    /// Gives screen readers more than the label says.
    pub(crate) fn spoken(self, spoken: String) -> Self {
        Self {
            spoken: Some(spoken),
            ..self
        }
    }

    /// Makes it usable only if `enabled`.
    pub(crate) fn enabled(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }
}

/// A button with its outline. A disabled one keeps its background and outline and
/// changes only the text colour (3.10).
pub(crate) fn button(
    spec: ButtonSpec,
    handle: &FocusHandle,
    window: &Window,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let mut button = Button::new(spec.key.element_id())
        .label(spec.label)
        .track_focus(handle)
        .disabled(!spec.enabled);
    if let Some(spoken) = spec.spoken {
        button = button.accessibility_label(spoken);
    }
    if !spec.enabled {
        button = button
            .bg(BUTTON.color())
            .text_color(MUTED.color())
            .border_color(MUTED.color());
    }
    outline(
        keyboard_focus(handle, window),
        button.on_click(move |_, window, cx| on_click(window, cx)),
    )
    .into_any_element()
}

/// One line of text, cut with `...`, that shows `full` when the mouse rests on it.
pub(crate) fn cut_text(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    full: impl Into<SharedString>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let full: SharedString = full.into();
    div()
        .id(id.into())
        .min_w_0()
        .truncate()
        .child(text.into())
        .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
}

impl MainView {
    /// The focus handle remembered under this key.
    pub(crate) fn focus_handle_for(&mut self, key: FocusKey, cx: &mut App) -> FocusHandle {
        self.focus
            .entry(key)
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    pub(crate) fn focus_on(&mut self, key: FocusKey, window: &mut Window, cx: &mut App) {
        self.focus_handle_for(key, cx).focus(window, cx);
    }

    /// A button whose click calls a method of the view.
    pub(crate) fn view_button(
        &mut self,
        spec: ButtonSpec,
        window: &Window,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let handle = self.focus_handle_for(spec.key, cx);
        let view = cx.entity().downgrade();
        button(spec, &handle, window, move |window, cx| {
            // The view is gone only if the window is closing.
            let _ = view.update(cx, |view, cx| on_click(view, window, cx));
        })
    }
}
