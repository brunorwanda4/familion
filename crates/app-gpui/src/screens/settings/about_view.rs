//! About App subpage: brand icon, version/build info, OTA update check, and legal policy link.

use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, div, px};
use umuryango_i18n::{t, t_args};

use crate::RootView;
use crate::common::{Button, ButtonSize, Card, CardContent, CardHeader, CardSize, CardTitle};
use crate::components::icon::{AppIcon, BrandMark, brand_mark};
use crate::state::AppState;
use crate::theme::SemanticTheme;
use crate::updater::{UpdateStatus, current_build_number};

pub(super) fn render(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let is_checking = state.updater.status.is_busy();
    let build_str = current_build_number().to_string();
    let build_label = t_args(loc, "updater.build_label", &[("build", &build_str)]);
    let version_line = format!(
        "v{} ({}) · PostgreSQL + SQLite WAL",
        env!("CARGO_PKG_VERSION"),
        build_label
    );

    div()
        .id("settings-about-view")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            Card::new()
                .size(CardSize::Sm)
                .gap(px(14.0))
                .py(px(18.0))
                .border_1()
                .border_color(theme.border_subtle)
                .theme(theme)
                .child(
                    CardHeader::new().size(CardSize::Sm).theme(theme).child(
                        CardTitle::new(t(loc, "settings.about_app"))
                            .text_base()
                            .theme(theme),
                    ),
                )
                .child(
                    CardContent::new()
                        .size(CardSize::Sm)
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(14.0))
                                .child(brand_mark(BrandMark::AppIcon, 52.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(
                                            div()
                                                .text_base()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme.text_primary)
                                                .child(t(loc, "common.app_name")),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.text_muted)
                                                .child(version_line),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_secondary)
                                .child(t(loc, "settings.about_app_desc")),
                        )
                        .children(match &state.updater.status {
                            UpdateStatus::UpToDate { .. } => {
                                Some(div().text_xs().text_color(theme.income_color).child(t_args(
                                    loc,
                                    "updater.up_to_date",
                                    &[
                                        ("version", env!("CARGO_PKG_VERSION")),
                                        ("build", &build_str),
                                    ],
                                )))
                            }
                            _ => None,
                        })
                        .child(
                            Button::new("settings-check-updates-btn")
                                .w_full()
                                .size(ButtonSize::Sm)
                                .icon_start(AppIcon::UpdateAvailable)
                                .label(if is_checking {
                                    t(loc, "updater.checking")
                                } else {
                                    t(loc, "updater.check_updates_btn")
                                })
                                .loading(is_checking)
                                .disabled(is_checking)
                                .theme(theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.check_for_updates(true, cx);
                                })),
                        ),
                ),
        )
        .child(
            Card::new()
                .size(CardSize::Sm)
                .py(px(14.0))
                .border_1()
                .border_color(theme.border_subtle)
                .theme(theme)
                .child(
                    CardContent::new().size(CardSize::Sm).child(
                        Button::new("settings-legal-policy-btn")
                            .w_full()
                            .outline()
                            .icon_start(AppIcon::Info)
                            .label(t(loc, "legal.title"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_terms_screen(cx);
                            })),
                    ),
                ),
        )
}
