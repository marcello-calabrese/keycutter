//! The test page, in the style of a "scan completed" screen (SPEC.md 3.3).

use std::time::Instant;

use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, Window, div, px,
};

use crate::{
    messages::{
        CANCEL, CLOSE, DOES_NOT_WORK, Message, NOT_FINISHED, OPENING, TEST_AGAIN, WORKS,
        keypress_received, test_heading,
    },
    test_session::{TestState, Verdict},
    ui::{
        main_window::MainView,
        theme::{SECONDARY, TEXT, WARNING, WORKS as WORKS_COLOUR},
        widgets::{ButtonSpec, FocusKey},
    },
};

impl MainView {
    pub(crate) fn test_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let controller = self.controller(cx);
        let Some(test) = controller.test() else {
            return div().into_any_element();
        };
        let id = test.id();
        let Some(binding) = controller.binding(id) else {
            return div().into_any_element();
        };
        let title = test_heading(binding.name());
        let (big, colour, text, waiting, finished) = match test.state() {
            TestState::Waiting { .. } => (
                test.seconds_left(Instant::now())
                    .unwrap_or_default()
                    .to_string(),
                TEXT,
                Message::PressNow(binding.combo()).to_string(),
                true,
                false,
            ),
            TestState::Opening { request } => (
                OPENING.to_owned(),
                TEXT,
                keypress_received(&request.program.file_name()),
                false,
                false,
            ),
            TestState::Finished { verdict, message } => {
                let (label, colour) = match verdict {
                    Verdict::Works => (WORKS, WORKS_COLOUR),
                    Verdict::DoesNotWork => (DOES_NOT_WORK, WARNING),
                    Verdict::NotFinished => (NOT_FINISHED, TEXT),
                };
                (label.to_owned(), colour, message.to_string(), false, true)
            }
        };

        let mut buttons = div().flex().gap(px(8.));
        if waiting {
            let cancel = self.view_button(
                ButtonSpec::new(FocusKey::TestCancel, CANCEL),
                window,
                cx,
                Self::close_task,
            );
            buttons = buttons.child(cancel);
        } else {
            if finished {
                let again = self.view_button(
                    ButtonSpec::new(FocusKey::TestAgain, TEST_AGAIN),
                    window,
                    cx,
                    move |view, window, cx| view.start_test(id, window, cx),
                );
                buttons = buttons.child(again);
            }
            let close = self.view_button(
                ButtonSpec::new(FocusKey::TestClose, CLOSE),
                window,
                cx,
                Self::close_task,
            );
            buttons = buttons.child(close);
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(16.))
            .p(px(20.))
            .child(title)
            .child(
                div()
                    .text_size(px(64.))
                    .font_weight(FontWeight::LIGHT)
                    .text_color(colour.color())
                    .child(big),
            )
            .child(
                div()
                    .w_full()
                    .max_w(px(480.))
                    .text_center()
                    .text_color(SECONDARY.color())
                    .child(text),
            )
            .child(buttons)
            .into_any_element()
    }
}
