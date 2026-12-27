//! The Settings page (SPEC.md 3.8).

use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    Window, component::switch::Switch, div, px,
};

use crate::{
    controller::Controller,
    messages::{Message, OFF, ON, SETTINGS, START_WITH_WINDOWS},
    ui::{
        main_window::MainView,
        shortcuts_page::heading,
        theme::{MUTED, ROW_LINE, WORKS},
        widgets::{FocusKey, outline},
    },
};

impl MainView {
    pub(crate) fn settings_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = self.controller(cx).autostart_on();
        let footer = if self.app.read(cx).has_tray() {
            Message::KeepsRunning
        } else {
            Message::NoTray
        };
        // The switch makes its own focus handle, so the box around it is asked
        // whether the focus is inside.
        let handle = self.focus_handle_for(FocusKey::Switch, cx).tab_stop(false);
        let focused = handle.contains_focused(window, cx) && window.last_input_was_keyboard();
        let switch = Switch::new("start-with-windows")
            .checked(on)
            .color(WORKS.color())
            .accessibility_label(START_WITH_WINDOWS)
            .on_click(cx.listener(|view, on: &bool, _, cx| {
                let on = *on;
                view.command(cx, |controller: &mut Controller| {
                    controller.set_autostart(on)
                });
            }));
        // The ready-made switch has no outline setting, so one is drawn (6.6).
        let bordered = div()
            .rounded_full()
            .border_1()
            // With the focus, both states add the same colour, so the line is 2 px.
            .border_color((if on || focused { WORKS } else { MUTED }).color())
            .child(switch);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(20.))
            .child(div().flex().child(heading(SETTINGS)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().child(START_WITH_WINDOWS))
                    .child(outline(focused, div().track_focus(&handle).child(bordered)))
                    .child(div().w(px(24.)).child(if on { ON } else { OFF })),
            )
            .child(div().h(px(1.)).bg(ROW_LINE.color()))
            .child(footer.to_string())
            .into_any_element()
    }
}
