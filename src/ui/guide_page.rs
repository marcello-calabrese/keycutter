//! The guide page (R66, SPEC.md 3.9). It only draws the text of `guide`.

use gpui_kit::{
    AnyElement, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, component::scroll::ScrollableElement as _, div,
    px,
};

use crate::{
    guide::{GuideBlock, GuideTopic, topics},
    messages::GUIDE,
    ui::{main_window::MainView, shortcuts_page::heading},
};

/// One topic: its numbered title and its blocks.
fn topic(topic: &GuideTopic) -> gpui_kit::Div {
    let title = format!("{}. {}", topic.number, topic.title);
    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(div().text_size(px(18.)).child(title));
    let mut step = 0;
    for block in topic.blocks {
        let (mark, text) = match *block {
            GuideBlock::Paragraph(text) => {
                step = 0;
                (None, text)
            }
            GuideBlock::Step(text) => {
                step += 1;
                (Some(format!("{step}.")), text)
            }
            GuideBlock::Point(text) => {
                step = 0;
                (Some("-".to_owned()), text)
            }
        };
        column = column.child(
            div()
                .flex()
                .items_start()
                .children(mark.map(|mark| div().w(px(20.)).flex_shrink_0().child(mark)))
                .child(div().flex_1().min_w_0().child(text)),
        );
    }
    column
}

impl MainView {
    pub(crate) fn guide_page(&self) -> AnyElement {
        div()
            .id("guide")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.guide_scroll)
            // The padding is inside: see the form page.
            .child(
                div().p(px(20.)).child(
                    div()
                        .w_full()
                        .max_w(px(640.))
                        .flex()
                        .flex_col()
                        .gap(px(20.))
                        .child(div().flex().child(heading(GUIDE)))
                        .children(topics().iter().map(topic)),
                ),
            )
            .vertical_scrollbar(&self.guide_scroll)
            .into_any_element()
    }
}
