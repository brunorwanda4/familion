use gpui_kit::{
    ElementId, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px,
};

use crate::components::icon::{BrandMark, brand_mark, brand_wordmark};
use crate::hooks::use_mobile::{MOBILE_BREAKPOINT, viewport_height, viewport_width};
use crate::safe_area::SafeAreaInsets;
use crate::state::AppState;
use crate::theme::hex_to_hsla;

const ULTRA_NARROW_WIDTH_PX: f32 = 360.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplashResponsiveLayout {
    pub is_mobile: bool,
    pub logo_size: f32,
    pub wordmark_width: f32,
    pub stack_gap: f32,
    pub optical_lift_pb: f32,
}

impl SplashResponsiveLayout {
    pub fn compute(raw_vw: f32, raw_vh: f32, safe_area: SafeAreaInsets) -> Self {
        let (vw, vh) = if raw_vw > 0.0 && raw_vh > 0.0 {
            (raw_vw, raw_vh)
        } else if gpui_kit::is_mobile() {
            (375.0, 667.0)
        } else {
            (1280.0, 800.0)
        };

        let usable_w = (vw - safe_area.left - safe_area.right).max(240.0);
        let usable_h = (vh - safe_area.top - safe_area.total_bottom()).max(300.0);
        let is_mobile = vw < MOBILE_BREAKPOINT;
        let is_ultra_narrow = usable_w < ULTRA_NARROW_WIDTH_PX;

        let logo_size = if is_ultra_narrow {
            88.0
        } else if is_mobile {
            100.0
        } else {
            116.0
        };

        let wordmark_width = if is_ultra_narrow {
            168.0
        } else if is_mobile {
            192.0
        } else {
            224.0
        };

        let stack_gap = if is_mobile { 14.0 } else { 18.0 };
        let optical_lift_pb = (usable_h * 0.06).clamp(16.0, 40.0);

        Self {
            is_mobile,
            logo_size,
            wordmark_width,
            stack_gap,
            optical_lift_pb,
        }
    }
}

pub struct SplashScreen;

impl SplashScreen {
    pub fn render(id: impl Into<ElementId>, state: &AppState, window: &Window) -> impl IntoElement {
        let layout = SplashResponsiveLayout::compute(
            viewport_width(window),
            viewport_height(window),
            state.safe_area,
        );
        let bg = hex_to_hsla(&state.theme_config.dark_canvas);

        div()
            .id(id)
            .w_full()
            .h_full()
            .bg(bg)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .pt(state.safe_area.top_px())
            .pb(state.safe_area.total_bottom_px() + px(layout.optical_lift_pb))
            .pl(state.safe_area.left_px() + px(24.0))
            .pr(state.safe_area.right_px() + px(24.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(layout.stack_gap))
                    .child(brand_mark(BrandMark::Logo, layout.logo_size))
                    .child(brand_wordmark(BrandMark::TextLogo, layout.wordmark_width)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_splash_layout_uses_compact_logo_and_wordmark() {
        let layout = SplashResponsiveLayout::compute(390.0, 844.0, SafeAreaInsets::zero());
        assert!(layout.is_mobile);
        assert_eq!(layout.logo_size, 100.0);
        assert_eq!(layout.wordmark_width, 192.0);
        assert_eq!(layout.stack_gap, 14.0);
        assert!(layout.optical_lift_pb >= 16.0 && layout.optical_lift_pb <= 40.0);
    }

    #[test]
    fn ultra_narrow_android_scales_down_cleanly() {
        let layout = SplashResponsiveLayout::compute(320.0, 568.0, SafeAreaInsets::zero());
        assert!(layout.is_mobile);
        assert_eq!(layout.logo_size, 88.0);
        assert_eq!(layout.wordmark_width, 168.0);
    }

    #[test]
    fn desktop_splash_layout_uses_generous_brand_scale() {
        let layout = SplashResponsiveLayout::compute(1280.0, 800.0, SafeAreaInsets::zero());
        assert!(!layout.is_mobile);
        assert_eq!(layout.logo_size, 116.0);
        assert_eq!(layout.wordmark_width, 224.0);
        assert_eq!(layout.stack_gap, 18.0);
    }
}
