//! Rounded pill segmented tab bar shared across Money primary and secondary sub-tabs.

use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::RootView;
use crate::common::PresetRadius;
use crate::theme::SemanticTheme;

pub struct SegmentedTabBar;

impl SegmentedTabBar {
    pub fn render<F>(
        id: &'static str,
        labels: &[String],
        active_index: usize,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
        on_select: F,
    ) -> impl IntoElement
    where
        F: Fn(usize, &mut RootView, &mut Window, &mut Context<RootView>) + Clone + 'static,
    {
        let cols = (labels.len().max(1)) as u16;

        div()
            .id(id)
            .w_full()
            .p(px(3.0))
            .rounded(PresetRadius::LG)
            .bg(theme.bg_surface)
            .border_1()
            .border_color(theme.border_subtle)
            .grid()
            .grid_cols(cols)
            .gap(px(2.0))
            .children(labels.iter().enumerate().map(|(idx, label)| {
                let is_active = idx == active_index;
                let cb = on_select.clone();
                div()
                    .id(format!("{id}-seg-{idx}"))
                    .min_w_0()
                    .py(px(7.0))
                    .px(px(6.0))
                    .rounded(PresetRadius::MD)
                    .bg(if is_active {
                        theme.primary
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|s| {
                        if is_active {
                            s.bg(theme.primary_hover)
                        } else {
                            s.bg(theme.bg_elevated.opacity(0.45))
                        }
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cb(idx, this, window, cx);
                    }))
                    .child(
                        div()
                            .truncate()
                            .text_center()
                            .text_xs()
                            .font_weight(if is_active {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if is_active {
                                gpui_kit::white()
                            } else {
                                theme.text_muted
                            })
                            .child(label.clone()),
                    )
            }))
    }
}
