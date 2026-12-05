//! Theme-adaptive geometric backdrop for the Auth flow (Welcome, Login, Register).
//!
//! Renders subtle background grid hairlines, a thin inset crimson frame, 4 corner
//! crosshairs (`auth-crosshair.svg`), and diagonal top-right / bottom-left corner lines
//! using transparent monochrome SVG masks tinted for Dark Mode (`#0b090a`) and Light Mode (`#f5f3f4`).

use gpui_kit::{InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px, rgb, svg};

use crate::assets::AppAssets;
use crate::hooks::use_mobile::{viewport_height, viewport_width};
use crate::theme::{SemanticTheme, ThemeMode};

const GRID_STEP_PX: f32 = 64.0;
const FRAME_INSET_X_PX: f32 = 20.0;
const FRAME_INSET_Y_PX: f32 = 26.0;
const CROSSHAIR_SIZE_PX: f32 = 14.0;
const CORNER_DECOR_SIZE_PX: f32 = 144.0;

pub struct AuthBackdrop;

impl AuthBackdrop {
    pub fn render(window: &Window, theme: &SemanticTheme) -> impl IntoElement {
        let is_dark = theme.mode == ThemeMode::Dark;
        let vw = viewport_width(window).max(360.0);
        let vh = viewport_height(window).max(560.0);

        let grid_color = if is_dark {
            rgb(0xffffff).opacity(0.04)
        } else {
            rgb(0x0b090a).opacity(0.055)
        };
        let frame_border = if is_dark {
            theme.accent_primary.opacity(0.32)
        } else {
            theme.accent_primary.opacity(0.28)
        };
        let crosshair_color = if is_dark {
            theme.primary_hover.opacity(0.88)
        } else {
            theme.accent_primary.opacity(0.75)
        };
        let corner_color = if is_dark {
            theme.primary_hover.opacity(0.75)
        } else {
            theme.accent_primary.opacity(0.45)
        };

        let col_count = ((vw / GRID_STEP_PX).ceil() as usize).clamp(6, 28);
        let row_count = ((vh / GRID_STEP_PX).ceil() as usize).clamp(8, 22);

        div()
            .id("auth-geometric-backdrop")
            .absolute()
            .inset_0()
            .overflow_hidden()
            .bg(theme.bg_canvas)
            // Subtle vertical grid lines
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .children((0..col_count).map(|_| div().w(px(1.0)).h_full().bg(grid_color))),
            )
            // Subtle horizontal grid lines
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .children((0..row_count).map(|_| div().h(px(1.0)).w_full().bg(grid_color))),
            )
            // Top-right and bottom-left diagonal red accent lines
            .child(
                svg()
                    .path(AppAssets::AUTH_CORNER_TOP_RIGHT_PATH)
                    .size(px(CORNER_DECOR_SIZE_PX))
                    .text_color(corner_color)
                    .absolute()
                    .top_0()
                    .right_0(),
            )
            .child(
                svg()
                    .path(AppAssets::AUTH_CORNER_BOTTOM_LEFT_PATH)
                    .size(px(CORNER_DECOR_SIZE_PX))
                    .text_color(corner_color)
                    .absolute()
                    .bottom_0()
                    .left_0(),
            )
            // Inset crimson architectural border with 4 corner crosshairs
            .child(
                div()
                    .absolute()
                    .top(px(FRAME_INSET_Y_PX))
                    .bottom(px(FRAME_INSET_Y_PX))
                    .left(px(FRAME_INSET_X_PX))
                    .right(px(FRAME_INSET_X_PX))
                    .border_1()
                    .border_color(frame_border)
                    .child(
                        svg()
                            .path(AppAssets::AUTH_CROSSHAIR_PATH)
                            .size(px(CROSSHAIR_SIZE_PX))
                            .text_color(crosshair_color)
                            .absolute()
                            .top(px(-(CROSSHAIR_SIZE_PX / 2.0)))
                            .left(px(-(CROSSHAIR_SIZE_PX / 2.0))),
                    )
                    .child(
                        svg()
                            .path(AppAssets::AUTH_CROSSHAIR_PATH)
                            .size(px(CROSSHAIR_SIZE_PX))
                            .text_color(crosshair_color)
                            .absolute()
                            .top(px(-(CROSSHAIR_SIZE_PX / 2.0)))
                            .right(px(-(CROSSHAIR_SIZE_PX / 2.0))),
                    )
                    .child(
                        svg()
                            .path(AppAssets::AUTH_CROSSHAIR_PATH)
                            .size(px(CROSSHAIR_SIZE_PX))
                            .text_color(crosshair_color)
                            .absolute()
                            .bottom(px(-(CROSSHAIR_SIZE_PX / 2.0)))
                            .left(px(-(CROSSHAIR_SIZE_PX / 2.0))),
                    )
                    .child(
                        svg()
                            .path(AppAssets::AUTH_CROSSHAIR_PATH)
                            .size(px(CROSSHAIR_SIZE_PX))
                            .text_color(crosshair_color)
                            .absolute()
                            .bottom(px(-(CROSSHAIR_SIZE_PX / 2.0)))
                            .right(px(-(CROSSHAIR_SIZE_PX / 2.0))),
                    ),
            )
    }
}
