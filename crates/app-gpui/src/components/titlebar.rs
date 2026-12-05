//! Slim 36px custom desktop titlebar matching Light (`#f5f3f4`) & Dark (`#0b090a`) themes.

#[cfg(not(target_os = "windows"))]
use gpui_kit::StatefulInteractiveElement;
use gpui_kit::{
    ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled,
    WindowControlArea, div, px,
};
use umuryango_core_domain::SyncStatus;
use umuryango_i18n::t;

use crate::components::icon::{AppIcon, BrandMark, IconSize, IconTone, app_icon, brand_mark};
use crate::state::AppState;
use crate::theme::SemanticTheme;

/// Fixed height of the custom desktop titlebar in logical pixels.
pub const DESKTOP_TITLEBAR_HEIGHT: f32 = 36.0;

const WINDOW_CONTROL_WIDTH: f32 = 44.0;

/// Returns `true` on desktop targets where the custom integrated GPUI titlebar is rendered.
#[inline]
pub const fn is_desktop_titlebar_enabled() -> bool {
    cfg!(all(
        not(target_arch = "wasm32"),
        not(target_os = "android"),
        not(target_os = "ios")
    ))
}

pub struct TitleBar;

impl TitleBar {
    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        theme: &SemanticTheme,
        is_maximized: bool,
    ) -> impl IntoElement {
        let loc = state.locale;
        let sync_color = match state.sync_status {
            SyncStatus::Synced => theme.income_color,
            SyncStatus::PendingSync(_) => theme.accent_secondary,
            SyncStatus::Offline => theme.expense_color,
        };

        div()
            .id(id)
            .w_full()
            .h(px(DESKTOP_TITLEBAR_HEIGHT))
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .bg(theme.bg_canvas)
            .border_b_1()
            .border_color(theme.border_subtle)
            .font_family(theme.font_family)
            .text_color(theme.text_primary)
            .rounded_none()
            // Left cluster: brand emblem, app title, and live sync status dot (draggable)
            .child(
                div()
                    .id("titlebar-brand-drag")
                    .h_full()
                    .px(px(12.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .flex_shrink_0()
                    .window_control_area(WindowControlArea::Drag)
                    .child(brand_mark(BrandMark::AppIcon, 18.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .child(t(loc, "common.app_name")),
                    )
                    .child(
                        div()
                            .id("titlebar-sync-dot")
                            .size(px(7.0))
                            .flex_shrink_0()
                            .bg(sync_color),
                    ),
            )
            // Center spacer: full window drag / Aero snap region
            .child(
                div()
                    .id("titlebar-drag-spacer")
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            // Right cluster: Windows/Desktop window controls
            .child(render_window_controls(theme, is_maximized))
    }
}

fn render_window_controls(theme: &SemanticTheme, is_maximized: bool) -> impl IntoElement {
    let hover_neutral = theme.bg_surface;
    let hover_close = theme.primary;

    let min_btn = div()
        .id("titlebar-window-min")
        .w(px(WINDOW_CONTROL_WIDTH))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .rounded_none()
        .hover(move |s| s.bg(hover_neutral))
        .window_control_area(WindowControlArea::Min)
        .child(app_icon(
            AppIcon::WindowMinimize,
            IconSize::Xs,
            IconTone::Default,
            theme,
        ));
    #[cfg(not(target_os = "windows"))]
    let min_btn = min_btn.on_click(|_, window, _| window.minimize_window());

    let max_icon = if is_maximized {
        AppIcon::WindowRestore
    } else {
        AppIcon::WindowMaximize
    };
    let max_btn = div()
        .id("titlebar-window-max")
        .w(px(WINDOW_CONTROL_WIDTH))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .rounded_none()
        .hover(move |s| s.bg(hover_neutral))
        .window_control_area(WindowControlArea::Max)
        .child(app_icon(max_icon, IconSize::Xs, IconTone::Default, theme));
    #[cfg(not(target_os = "windows"))]
    let max_btn = max_btn.on_click(|_, window, _| window.zoom_window());

    let close_btn = div()
        .id("titlebar-window-close")
        .w(px(WINDOW_CONTROL_WIDTH))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .rounded_none()
        .hover(move |s| s.bg(hover_close))
        .window_control_area(WindowControlArea::Close)
        .child(app_icon(
            AppIcon::Close,
            IconSize::Xs,
            IconTone::Default,
            theme,
        ));
    #[cfg(not(target_os = "windows"))]
    let close_btn = close_btn.on_click(|_, window, _| window.remove_window());

    div()
        .flex()
        .flex_row()
        .items_center()
        .h_full()
        .flex_shrink_0()
        .child(min_btn)
        .child(max_btn)
        .child(close_btn)
}
