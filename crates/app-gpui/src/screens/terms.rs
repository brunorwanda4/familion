use gpui_kit::prelude::*;
use gpui_kit::{Context, ElementId, FontWeight, IntoElement, ParentElement, Styled, div, px};

use crate::RootView;
use crate::common::{
    Badge, Button, ButtonSize, Card, CardContent, CardHeader, CardSize, CardTitle,
};
use crate::components::LangToggle;
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::state::AppState;
use crate::theme::SemanticTheme;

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

pub struct TermsScreen;

impl TermsScreen {
    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let locale = state.locale;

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
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .pl(px(20.0) + state.safe_area.left_px())
                    .pr(px(20.0) + state.safe_area.right_px())
                    .pt(px(16.0) + state.safe_area.top_px())
                    .pb(px(12.0))
                    .child(
                        Button::new("terms-back-btn")
                            .ghost()
                            .size(ButtonSize::Sm)
                            .rounded(px(10.0))
                            .icon_start(AppIcon::ArrowLeft)
                            .label(umuryango_i18n::t(locale, "common.back"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_terms_screen(cx);
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child(umuryango_i18n::t(locale, "legal.title")),
                    )
                    .child(LangToggle::render(
                        "terms-language-toggle",
                        locale,
                        theme,
                        cx,
                    )),
            )
            .child(
                div()
                    .id("terms-policy-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .pl(px(20.0) + state.safe_area.left_px())
                    .pr(px(20.0) + state.safe_area.right_px())
                    .pt(px(8.0))
                    .pb(px(24.0) + state.safe_area.total_bottom_px())
                    .children(LEGAL_RULES.iter().enumerate().map(
                        |(index, (title, body, icon))| {
                            render_rule_card(index + 1, title, body, *icon, locale, theme)
                        },
                    )),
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
        .gap(px(10.0))
        .py(px(16.0))
        .border_1()
        .border_color(theme.border_subtle)
        .theme(theme)
        .child(
            CardHeader::new().size(CardSize::Sm).theme(theme).child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .child(app_icon(icon, IconSize::Sm, IconTone::AccentPrimary, theme))
                    .child(Badge::new(format!("{index:02}")).secondary().theme(theme))
                    .child(
                        div().flex_1().min_w_0().child(
                            CardTitle::new(umuryango_i18n::t(locale, title_key))
                                .text_base()
                                .theme(theme),
                        ),
                    ),
            ),
        )
        .child(
            CardContent::new().size(CardSize::Sm).child(
                div()
                    .text_sm()
                    .text_color(theme.text_secondary)
                    .child(umuryango_i18n::t(locale, body_key)),
            ),
        )
}
