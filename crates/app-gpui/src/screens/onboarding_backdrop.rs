//! Theme-adaptive geometric HUD backdrop for the Onboarding flow.
//!
//! Renders chamfered octagonal double corner lines (outer + inner), 4 corner
//! crimson crosshairs (`auth-crosshair.svg`) intersected by full-height vertical
//! edge hairlines, a subtle bottom-center tick, and vertical dashed column guide
//! rails (`onboarding-guide-dashed.svg`) framing the centered onboarding column
//! across both Dark Mode (`#0b090a`) and Light Mode (`#f5f3f4`).

use gpui_kit::{InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px, rgb, svg};

use crate::assets::AppAssets;
use crate::hooks::use_mobile::viewport_width;
use crate::safe_area::SafeAreaInsets;
use crate::theme::{SemanticTheme, ThemeMode};

const CORNER_SVG_SIZE_PX: f32 = 128.0;
const OUTER_LINE_Y_PX: f32 = 24.0;
const INNER_LINE_Y_PX: f32 = 38.0;
const CROSSHAIR_CENTER_X_PX: f32 = 22.0;
const CROSSHAIR_CENTER_Y_PX: f32 = 24.5;
const CROSSHAIR_SIZE_PX: f32 = 14.0;
const DASHED_SEGMENT_HEIGHT_PX: f32 = 128.0;
const DASHED_SEGMENT_COUNT: usize = 10;

pub struct OnboardingBackdrop;

impl OnboardingBackdrop {
    pub fn render(
        window: &Window,
        safe_area: SafeAreaInsets,
        theme: &SemanticTheme,
    ) -> impl IntoElement {
        let is_dark = theme.mode == ThemeMode::Dark;
        let raw_vw = viewport_width(window);
        let vw = if raw_vw > 0.0 {
            raw_vw
        } else if gpui_kit::is_mobile() {
            375.0
        } else {
            1280.0
        };
        let usable_w = (vw - safe_area.left - safe_area.right).max(260.0);
        let rail_width = (usable_w - 72.0).clamp(240.0, 360.0);

        let base_crimson = if is_dark {
            theme.primary_hover
        } else {
            theme.accent_primary
        };
        let corner_tint = base_crimson.opacity(if is_dark { 0.62 } else { 0.45 });
        let outer_bar_color = base_crimson.opacity(if is_dark { 0.59 } else { 0.43 });
        let inner_bar_color = base_crimson.opacity(if is_dark { 0.24 } else { 0.17 });
        let crosshair_color = base_crimson.opacity(if is_dark { 0.88 } else { 0.72 });

        let hairline_color = if is_dark {
            rgb(0xffffff).opacity(0.055)
        } else {
            rgb(0x0b090a).opacity(0.07)
        };
        let dashed_color: gpui_kit::Hsla = if is_dark {
            rgb(0xffffff).opacity(0.085).into()
        } else {
            rgb(0x0b090a).opacity(0.11).into()
        };

        let top_safe = safe_area.top_px();
        let bottom_safe = safe_area.bottom_px();
        let cross_top = top_safe + px(CROSSHAIR_CENTER_Y_PX - CROSSHAIR_SIZE_PX / 2.0);
        let cross_bottom = bottom_safe + px(CROSSHAIR_CENTER_Y_PX - CROSSHAIR_SIZE_PX / 2.0);
        let cross_side = px(CROSSHAIR_CENTER_X_PX - CROSSHAIR_SIZE_PX / 2.0);

        div()
            .id("onboarding-hud-backdrop")
            .absolute()
            .inset_0()
            .overflow_hidden()
            .bg(theme.bg_canvas)
            // Full-height subtle vertical edge hairlines passing through the corner crosshairs
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(CROSSHAIR_CENTER_X_PX))
                    .w(px(1.0))
                    .bg(hairline_color),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(px(CROSSHAIR_CENTER_X_PX))
                    .w(px(1.0))
                    .bg(hairline_color),
            )
            // Bottom-center vertical tick rising through the bottom chamfer
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .w(px(1.0))
                            .h(px(84.0) + bottom_safe)
                            .bg(hairline_color),
                    ),
            )
            // Two subtle vertical dashed inner guide rails framing the centered content column
            .child(
                div()
                    .absolute()
                    .top(top_safe + px(116.0))
                    .bottom(bottom_safe + px(116.0))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .w(px(rail_width))
                            .h_full()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .child(render_dashed_rail(dashed_color))
                            .child(render_dashed_rail(dashed_color)),
                    ),
            )
            // Top chamfer corners + connecting outer/inner horizontal rails
            .child(
                svg()
                    .path(AppAssets::ONBOARDING_CORNER_TOP_LEFT_PATH)
                    .size(px(CORNER_SVG_SIZE_PX))
                    .text_color(corner_tint)
                    .absolute()
                    .top(top_safe)
                    .left_0(),
            )
            .child(
                svg()
                    .path(AppAssets::ONBOARDING_CORNER_TOP_RIGHT_PATH)
                    .size(px(CORNER_SVG_SIZE_PX))
                    .text_color(corner_tint)
                    .absolute()
                    .top(top_safe)
                    .right_0(),
            )
            .child(
                div()
                    .absolute()
                    .top(top_safe + px(OUTER_LINE_Y_PX))
                    .left(px(CORNER_SVG_SIZE_PX))
                    .right(px(CORNER_SVG_SIZE_PX))
                    .h(px(1.0))
                    .bg(outer_bar_color),
            )
            .child(
                div()
                    .absolute()
                    .top(top_safe + px(INNER_LINE_Y_PX))
                    .left(px(CORNER_SVG_SIZE_PX))
                    .right(px(CORNER_SVG_SIZE_PX))
                    .h(px(1.0))
                    .bg(inner_bar_color),
            )
            // Bottom chamfer corners + connecting outer/inner horizontal rails
            .child(
                svg()
                    .path(AppAssets::ONBOARDING_CORNER_BOTTOM_LEFT_PATH)
                    .size(px(CORNER_SVG_SIZE_PX))
                    .text_color(corner_tint)
                    .absolute()
                    .bottom(bottom_safe)
                    .left_0(),
            )
            .child(
                svg()
                    .path(AppAssets::ONBOARDING_CORNER_BOTTOM_RIGHT_PATH)
                    .size(px(CORNER_SVG_SIZE_PX))
                    .text_color(corner_tint)
                    .absolute()
                    .bottom(bottom_safe)
                    .right_0(),
            )
            .child(
                div()
                    .absolute()
                    .bottom(bottom_safe + px(OUTER_LINE_Y_PX))
                    .left(px(CORNER_SVG_SIZE_PX))
                    .right(px(CORNER_SVG_SIZE_PX))
                    .h(px(1.0))
                    .bg(outer_bar_color),
            )
            .child(
                div()
                    .absolute()
                    .bottom(bottom_safe + px(INNER_LINE_Y_PX))
                    .left(px(CORNER_SVG_SIZE_PX))
                    .right(px(CORNER_SVG_SIZE_PX))
                    .h(px(1.0))
                    .bg(inner_bar_color),
            )
            // 4 corner crimson '+' crosshairs
            .child(
                svg()
                    .path(AppAssets::AUTH_CROSSHAIR_PATH)
                    .size(px(CROSSHAIR_SIZE_PX))
                    .text_color(crosshair_color)
                    .absolute()
                    .top(cross_top)
                    .left(cross_side),
            )
            .child(
                svg()
                    .path(AppAssets::AUTH_CROSSHAIR_PATH)
                    .size(px(CROSSHAIR_SIZE_PX))
                    .text_color(crosshair_color)
                    .absolute()
                    .top(cross_top)
                    .right(cross_side),
            )
            .child(
                svg()
                    .path(AppAssets::AUTH_CROSSHAIR_PATH)
                    .size(px(CROSSHAIR_SIZE_PX))
                    .text_color(crosshair_color)
                    .absolute()
                    .bottom(cross_bottom)
                    .left(cross_side),
            )
            .child(
                svg()
                    .path(AppAssets::AUTH_CROSSHAIR_PATH)
                    .size(px(CROSSHAIR_SIZE_PX))
                    .text_color(crosshair_color)
                    .absolute()
                    .bottom(cross_bottom)
                    .right(cross_side),
            )
    }
}

fn render_dashed_rail(color: gpui_kit::Hsla) -> impl IntoElement {
    div()
        .w(px(2.0))
        .h_full()
        .overflow_hidden()
        .flex()
        .flex_col()
        .children((0..DASHED_SEGMENT_COUNT).map(move |_| {
            svg()
                .path(AppAssets::ONBOARDING_GUIDE_DASHED_PATH)
                .w(px(2.0))
                .h(px(DASHED_SEGMENT_HEIGHT_PX))
                .flex_shrink_0()
                .text_color(color)
        }))
}
