use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ElementId, FontWeight, IntoElement, ParentElement, Styled, div, px, relative,
};

use crate::RootView;
use crate::common::{ActionButton, ButtonSize, Card, CardContent, CardHeader, CardSize};
use crate::components::LangToggle;
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::state::{AppState, Screen};
use crate::theme::SemanticTheme;
use crate::updater::ui::UpdateBanner;

const LEGAL_RULES: [(&str, &str, AppIcon); 7] = [
    ("legal.free_app_title", "legal.free_app_body", AppIcon::Info),
    (
        "legal.no_selling_or_sharing_title",
        "legal.no_selling_or_sharing_body",
        AppIcon::Error,
    ),
    (
        "legal.private_families_codes_title",
        "legal.private_families_codes_body",
        AppIcon::FamilyLedger,
    ),
    (
        "legal.same_family_visibility_title",
        "legal.same_family_visibility_body",
        AppIcon::Members,
    ),
    (
        "legal.local_neon_storage_title",
        "legal.local_neon_storage_body",
        AppIcon::SyncOffline,
    ),
    (
        "legal.user_security_title",
        "legal.user_security_body",
        AppIcon::Settings,
    ),
    (
        "legal.data_safety_truth_title",
        "legal.data_safety_truth_body",
        AppIcon::Check,
    ),
];

const TERMS_MAX_WIDTH_PX: f32 = 760.0;

pub struct TermsScreen;

impl TermsScreen {
    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let locale = state.locale;
        let in_public_shell = state.terms_return_screen == Some(Screen::Auth);
        let top_safe_area = if in_public_shell && !UpdateBanner::is_visible(&state.updater.status) {
            state.safe_area.top_px()
        } else {
            px(0.0)
        };

        div()
            .id(id)
            .flex_1()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(theme.border_subtle)
                    .bg(theme.bg_canvas)
                    .child(
                        div()
                            .w_full()
                            .max_w(px(TERMS_MAX_WIDTH_PX))
                            .mx_auto()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(12.0))
                            .pl(px(16.0) + state.safe_area.left_px())
                            .pr(px(16.0) + state.safe_area.right_px())
                            .pt(px(14.0) + top_safe_area)
                            .pb(px(14.0))
                            .child(
                                ActionButton::go_back("terms-back-btn", locale, theme).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.close_terms_screen(cx);
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_primary)
                                    .truncate()
                                    .child(umuryango_i18n::t(locale, "legal.title")),
                            )
                            .child(LangToggle::render(
                                "terms-language-toggle",
                                locale,
                                theme,
                                cx,
                            )),
                    ),
            )
            .child(
                div()
                    .id("terms-policy-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(TERMS_MAX_WIDTH_PX))
                            .mx_auto()
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .pl(px(16.0) + state.safe_area.left_px())
                            .pr(px(16.0) + state.safe_area.right_px())
                            .pt(px(16.0))
                            .pb(px(28.0) + state.safe_area.total_bottom_px())
                            .children(LEGAL_RULES.iter().enumerate().map(
                                |(index, (title, body, icon))| {
                                    render_rule_card(index + 1, title, body, *icon, locale, theme)
                                },
                            ))
                            .child(
                                div()
                                    .w_full()
                                    .pt(px(6.0))
                                    .flex()
                                    .flex_row()
                                    .justify_end()
                                    .child(
                                        ActionButton::go_back(
                                            "terms-bottom-back-btn",
                                            locale,
                                            theme,
                                        )
                                        .outline()
                                        .size(ButtonSize::Default)
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.close_terms_screen(cx);
                                            }),
                                        ),
                                    ),
                            ),
                    ),
            )
    }
}

fn render_rule_card(
    index: usize,
    title_key: &str,
    body_key: &str,
    icon: AppIcon,
    locale: umuryango_i18n::Locale,
    theme: &SemanticTheme,
) -> impl IntoElement {
    Card::new()
        .size(CardSize::Sm)
        .w_full()
        .flex_shrink_0()
        .gap(px(8.0))
        .py(px(16.0))
        .border_1()
        .border_color(theme.border_subtle)
        .theme(theme)
        .child(
            CardHeader::new().size(CardSize::Sm).theme(theme).child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_shrink_0()
                            .size(px(32.0))
                            .rounded(theme.radius_md())
                            .bg(theme.primary.opacity(0.12))
                            .border_1()
                            .border_color(theme.primary.opacity(0.24))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(app_icon(icon, IconSize::Sm, IconTone::AccentPrimary, theme)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(theme.radius_sm())
                                    .bg(theme.bg_elevated)
                                    .border_1()
                                    .border_color(theme.border_subtle)
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text_muted)
                                    .child(format!("{index:02}")),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text_primary)
                                    .child(umuryango_i18n::t(locale, title_key)),
                            ),
                    ),
            ),
        )
        .child(
            CardContent::new().size(CardSize::Sm).child(
                div()
                    .w_full()
                    .pl(px(44.0))
                    .text_sm()
                    .line_height(relative(1.55))
                    .text_color(theme.text_muted)
                    .child(umuryango_i18n::t(locale, body_key)),
            ),
        )
}
