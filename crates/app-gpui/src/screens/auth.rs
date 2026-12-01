use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ElementId, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px,
};

use super::auth_backdrop::AuthBackdrop;
use super::auth_inputs::AuthInputs;
use super::auth_views::{
    render_login_view, render_register_view, render_terms_dialog, render_welcome_view,
};
use crate::RootView;
use crate::common::utils::StyleComposeExt as _;
use crate::common::{Button, ButtonSize};
use crate::components::icon::AppIcon;
use crate::components::lang_toggle::LangToggle;
use crate::hooks::use_mobile::{MOBILE_BREAKPOINT, viewport_height, viewport_width};
use crate::safe_area::SafeAreaInsets;
use crate::state::{AppState, AuthViewMode};
use crate::theme::{SemanticTheme, ThemeMode};

const AUTH_MAX_WIDTH_PX: f32 = 380.0;
const NARROW_SCREEN_WIDTH_PX: f32 = 420.0;
const ULTRA_NARROW_WIDTH_PX: f32 = 360.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuthResponsiveLayout {
    pub is_mobile: bool,
    pub is_narrow: bool,
    pub center_vertically: bool,
    pub outer_px: f32,
    pub top_bar_pt: f32,
    pub body_pt: f32,
    pub body_pb: f32,
    pub section_gap: f32,
    pub form_gap: f32,
    pub logo_size: f32,
    pub wordmark_width: f32,
}

impl AuthResponsiveLayout {
    pub fn compute(raw_vw: f32, raw_vh: f32, safe_area: SafeAreaInsets, is_register: bool) -> Self {
        let (vw, vh) = if raw_vw > 0.0 && raw_vh > 0.0 {
            (raw_vw, raw_vh)
        } else if gpui_kit::is_mobile() {
            (375.0, 667.0)
        } else {
            (1280.0, 800.0)
        };

        let usable_w = (vw - safe_area.left - safe_area.right).max(260.0);
        let usable_h = (vh - safe_area.top - safe_area.total_bottom()).max(300.0);

        let is_mobile = vw < MOBILE_BREAKPOINT;
        let is_narrow = usable_w < NARROW_SCREEN_WIDTH_PX;
        let is_ultra_narrow = usable_w < ULTRA_NARROW_WIDTH_PX;

        let min_center_height = if is_register { 560.0 } else { 520.0 };
        let center_vertically = usable_h >= min_center_height;
        let compact_vertical = is_mobile || !center_vertically;

        let outer_px = if is_ultra_narrow {
            24.0
        } else if is_mobile {
            28.0
        } else {
            32.0
        };

        let top_bar_pt = if is_mobile { 26.0 } else { 32.0 };
        let body_pt = if center_vertically { 8.0 } else { 4.0 };
        let body_pb = if center_vertically { 8.0 } else { 16.0 };

        let section_gap = if compact_vertical { 28.0 } else { 36.0 };
        let form_gap = if compact_vertical { 12.0 } else { 14.0 };
        let logo_size = if compact_vertical { 76.0 } else { 92.0 };
        let wordmark_width = if compact_vertical { 190.0 } else { 220.0 };

        Self {
            is_mobile,
            is_narrow,
            center_vertically,
            outer_px,
            top_bar_pt,
            body_pt,
            body_pb,
            section_gap,
            form_gap,
            logo_size,
            wordmark_width,
        }
    }
}

pub struct AuthScreen;

impl AuthScreen {
    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        inputs: &AuthInputs,
        theme: &SemanticTheme,
        window: &Window,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let is_register = state.auth_view_mode == AuthViewMode::Register;
        let is_dark = state.theme_mode == ThemeMode::Dark;
        let show_back = state.auth_view_mode != AuthViewMode::Welcome;
        let layout = AuthResponsiveLayout::compute(
            viewport_width(window),
            viewport_height(window),
            state.safe_area,
            is_register,
        );

        let body_content = match state.auth_view_mode {
            AuthViewMode::Welcome => {
                render_welcome_view(state, inputs, layout, theme, window, cx).into_any_element()
            }
            AuthViewMode::Login => {
                render_login_view(state, inputs, layout, theme, window, cx).into_any_element()
            }
            AuthViewMode::Register => {
                render_register_view(state, inputs, layout, theme, window, cx).into_any_element()
            }
        };

        div()
            .id(id)
            .relative()
            .flex_1()
            .w_full()
            .h_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            // Geometric dark/light SVG backdrop
            .child(AuthBackdrop::render(window, theme))
            // Top Bar: Back button (left, when not on Welcome) + Lang & Theme toggles (right)
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .pt(px(layout.top_bar_pt) + state.safe_area.top_px())
                    .pb(px(8.0))
                    .pl(px(layout.outer_px) + state.safe_area.left_px())
                    .pr(px(layout.outer_px) + state.safe_area.right_px())
                    .child(if show_back {
                        Button::new("auth-top-back-btn")
                            .ghost()
                            .size(ButtonSize::Sm)
                            .rounded(px(10.0))
                            .icon_start(AppIcon::ArrowLeft)
                            .theme(theme)
                            .disabled(state.is_busy)
                            .child(umuryango_i18n::t(state.locale, "common.back"))
                            .on_click(cx.listener(|this, _, _, cx| this.handle_auth_back(cx)))
                            .into_any_element()
                    } else {
                        div().w(px(1.0)).into_any_element()
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(LangToggle::render(
                                "auth-lang-toggle",
                                state.locale,
                                theme,
                                cx,
                            ))
                            .child(
                                Button::new("auth-theme-toggle")
                                    .outline()
                                    .size(ButtonSize::IconSm)
                                    .rounded(px(10.0))
                                    .icon(if is_dark { AppIcon::Sun } else { AppIcon::Moon })
                                    .theme(theme)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_theme(cx);
                                    })),
                            ),
                    ),
            )
            // Scrollable Main Body
            .child(
                div()
                    .id("auth-scroll-body")
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .items_center()
                    .cx_when(layout.center_vertically, |d| d.justify_center())
                    .cx_when(!layout.center_vertically, |d| d.justify_start())
                    .pt(px(layout.body_pt))
                    .pb(if layout.center_vertically {
                        px(layout.body_pb)
                    } else {
                        px(layout.body_pb) + state.safe_area.total_bottom_px()
                    })
                    .pl(px(layout.outer_px) + state.safe_area.left_px())
                    .pr(px(layout.outer_px) + state.safe_area.right_px())
                    .child(
                        div()
                            .w_full()
                            .max_w(px(AUTH_MAX_WIDTH_PX))
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(body_content),
                    )
                    .children((!layout.center_vertically).then(|| {
                        div()
                            .w_full()
                            .mt(px(20.0))
                            .child(Self::render_terms_footer(state, theme, cx))
                    })),
            )
            // Bottom Terms · Privacy Anchor on taller viewports
            .children(layout.center_vertically.then(|| {
                div()
                    .w_full()
                    .flex_shrink_0()
                    .pt(px(6.0))
                    .pb(px(32.0) + state.safe_area.total_bottom_px())
                    .pl(px(layout.outer_px) + state.safe_area.left_px())
                    .pr(px(layout.outer_px) + state.safe_area.right_px())
                    .child(Self::render_terms_footer(state, theme, cx))
            }))
            .child(render_terms_dialog(state, theme, cx))
    }

    fn render_terms_footer(
        state: &AppState,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let hover_color = theme.text_primary;
        div()
            .id("auth-terms-privacy-footer")
            .w_full()
            .flex()
            .justify_center()
            .child(
                div()
                    .id("auth-terms-privacy-trigger")
                    .px(px(10.0))
                    .py(px(4.0))
                    .text_xs()
                    .text_color(theme.text_muted)
                    .cursor_pointer()
                    .hover(move |s| s.text_color(hover_color))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.show_terms_dialog = true;
                        cx.notify();
                    }))
                    .child(umuryango_i18n::t(state.locale, "auth.terms_privacy")),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use umuryango_i18n::Locale;

    #[test]
    fn small_phone_layout_uses_compact_logo_and_wordmark() {
        let layout = AuthResponsiveLayout::compute(375.0, 667.0, SafeAreaInsets::zero(), false);
        assert!(layout.is_mobile);
        assert!(layout.is_narrow);
        assert!(layout.center_vertically);
        assert_eq!(layout.outer_px, 28.0);
        assert_eq!(layout.logo_size, 76.0);
        assert_eq!(layout.wordmark_width, 190.0);
    }

    #[test]
    fn ultra_narrow_phone_reduces_outer_gutter() {
        let layout = AuthResponsiveLayout::compute(320.0, 568.0, SafeAreaInsets::zero(), true);
        assert!(layout.is_mobile);
        assert!(layout.is_narrow);
        assert!(layout.center_vertically);
        assert_eq!(layout.outer_px, 24.0);
    }

    #[test]
    fn short_viewport_or_open_ime_disables_vertical_centering() {
        let mut insets = SafeAreaInsets::zero();
        insets.ime_height = 360.0;
        let layout = AuthResponsiveLayout::compute(390.0, 844.0, insets, true);
        assert!(!layout.center_vertically);
    }

    #[test]
    fn desktop_layout_preserves_generous_spacing_and_full_logo() {
        let layout = AuthResponsiveLayout::compute(1280.0, 800.0, SafeAreaInsets::zero(), false);
        assert!(!layout.is_mobile);
        assert!(!layout.is_narrow);
        assert!(layout.center_vertically);
        assert_eq!(layout.outer_px, 32.0);
        assert_eq!(layout.logo_size, 92.0);
        assert_eq!(layout.wordmark_width, 220.0);
    }

    #[test]
    fn auth_bilingual_keys_exist_in_both_locales() {
        for key in [
            "auth.welcome_back",
            "auth.continue_with_google",
            "auth.or",
            "auth.continue_btn",
            "auth.next_btn",
            "auth.show_password",
            "auth.hide_password",
            "auth.terms_and_conditions",
            "auth.terms_required",
            "auth.terms_privacy",
            "auth.terms_dialog_title",
            "auth.terms_dialog_body",
            "auth.google_auth_opening",
            "auth.google_auth_failed",
            "auth.google_auth_cancelled",
            "auth.google_auth_not_configured",
            "auth.phone_required",
            "auth.phone_invalid",
            "auth.password_required",
            "auth.passwords_mismatch",
            "auth.google_no_password_hint",
        ] {
            let en = umuryango_i18n::t(Locale::En, key);
            let rw = umuryango_i18n::t(Locale::Rw, key);
            assert_ne!(en, key, "Missing English key {key}");
            assert_ne!(rw, key, "Missing Kinyarwanda key {key}");
        }
    }
}
