//! The sidebar (R59, R60, SPEC.md 3.1).

use gpui_kit::{
    AccessibleAction, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, Window,
    WindowControlArea, assets::IconName, component::Icon, div, prelude::FluentBuilder as _, px,
    transparent_black,
};

use crate::{
    messages::{APP_HEADING, APP_NAME, GUIDE, NEEDS_ATTENTION, SETTINGS, SHORTCUTS},
    navigation::Page,
    ui::{
        main_window::MainView,
        theme::{BADGE_OUTLINE, LABEL_BACKGROUND, LABEL_TEXT, MUTED, SELECTED, SIDEBAR, WORKS},
        widgets::{FocusKey, keyboard_focus},
    },
};

/// What one sidebar item shows.
struct Item {
    page: Page,
    label: &'static str,
    icon: IconName,
    /// The count beside the label, if any.
    badge: Option<usize>,
}

impl MainView {
    fn sidebar_item(&mut self, item: Item, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Item {
            page,
            label,
            icon,
            badge,
        } = item;
        let key = FocusKey::Sidebar(page);
        let handle = self.focus_handle_for(key, cx);
        let outline = if keyboard_focus(&handle, window) {
            WORKS.color().into()
        } else {
            transparent_black()
        };
        let selected = self.nav.page() == page;
        div()
            .id(key.element_id())
            // A focused element with `on_click` also takes Enter and Space.
            .track_focus(&handle)
            // Names the item for screen readers.
            .role(Role::Button)
            .aria_label(label)
            .on_a11y_action(AccessibleAction::Click, {
                let view = cx.entity().downgrade();
                move |_, _, cx| {
                    // The view is gone only if the window is closing.
                    let _ = view.update(cx, |view, cx| view.select_page(page, cx));
                }
            })
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(8.))
            .mx(px(6.))
            .px(px(8.))
            .h(px(34.))
            .rounded(px(6.))
            .border_2()
            .border_color(outline)
            .whitespace_nowrap()
            .when(selected, |item| item.bg(SELECTED.color()))
            .hover(|item| item.bg(SELECTED.color()))
            .child(Icon::new(icon))
            .child(div().flex_1().child(label))
            .children(badge.map(|count| {
                div()
                    .px(px(6.))
                    .rounded_full()
                    .border_1()
                    .border_color(BADGE_OUTLINE.color())
                    .text_size(px(12.))
                    .child(count.to_string())
            }))
            .on_click(cx.listener(move |view, _, _, cx| view.select_page(page, cx)))
            .into_any_element()
    }

    pub(crate) fn sidebar(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let controller = self.controller(cx);
        let count = controller.bindings().len();
        let problems = controller.attention_count();
        let [shortcuts, attention, settings, guide] = [
            Item {
                page: Page::Shortcuts,
                label: SHORTCUTS,
                icon: IconName::Keyboard,
                badge: Some(count),
            },
            Item {
                page: Page::NeedsAttention,
                label: NEEDS_ATTENTION,
                icon: IconName::TriangleAlert,
                badge: (problems > 0).then_some(problems),
            },
            Item {
                page: Page::Settings,
                label: SETTINGS,
                icon: IconName::Settings,
                badge: None,
            },
            Item {
                page: Page::Guide,
                label: GUIDE,
                icon: IconName::BookOpen,
                badge: None,
            },
        ]
        .map(|item| self.sidebar_item(item, window, cx));
        div()
            .w(px(185.))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(SIDEBAR.color())
            .child(
                // Only this block moves the window, so the items keep their clicks.
                div()
                    .window_control_area(WindowControlArea::Drag)
                    .p(px(14.))
                    .child(
                        div()
                            .w_full()
                            .py(px(7.))
                            .rounded(px(16.))
                            .bg(LABEL_BACKGROUND.color())
                            .text_color(LABEL_TEXT.color())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_center()
                            .child(APP_NAME),
                    ),
            )
            .child(shortcuts)
            .child(attention)
            .child(
                div()
                    .px(px(18.))
                    .pt(px(12.))
                    .pb(px(4.))
                    .text_size(px(12.))
                    .text_color(MUTED.color())
                    .child(APP_HEADING),
            )
            .child(settings)
            .child(guide)
            .into_any_element()
    }
}
