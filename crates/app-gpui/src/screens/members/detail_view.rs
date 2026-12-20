use gpui_kit::prelude::*;
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use umuryango_core_domain::models::FamilyRole;
use umuryango_i18n::{Locale, t};

use super::detail_metrics::MemberDetailSnapshot;
use super::detail_sections::{
    render_analytics_and_plans_grid, render_transactions_section, render_wallets_section,
};
use crate::RootView;
use crate::common::{
    Avatar, AvatarSize, Button, ButtonSize, ButtonVariant, Empty, EmptyContent, EmptyDescription,
    EmptyHeader, EmptyMedia,
};
use crate::components::icon::AppIcon;
use crate::hooks::use_mobile::is_mobile;
use crate::screens::dashboard::formatters::DashboardLayoutTier;
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub struct MemberDetailView;

impl MemberDetailView {
    pub fn render(
        id: &'static str,
        state: &AppState,
        target_user_id: uuid::Uuid,
        theme: &SemanticTheme,
        window: &Window,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let mobile = is_mobile(window);
        let tier = DashboardLayoutTier::from_content_width(f32::from(window.viewport_size().width));
        let pad = if mobile { 14.0 } else { 24.0 };
        let gap = if mobile { 12.0 } else { 16.0 };
        let loc = state.locale;

        let Some(snap) = MemberDetailSnapshot::compute(state, target_user_id, theme) else {
            return render_not_found(id, state, mobile, pad, loc, theme, cx).into_any_element();
        };

        let mut content = div()
            .w_full()
            .max_w(px(960.0))
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(gap));

        if !mobile {
            content = content.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        Button::new("member-detail-back-btn")
                            .variant(ButtonVariant::Outline)
                            .size(ButtonSize::Sm)
                            .icon_start(AppIcon::ArrowLeft)
                            .label(t(loc, "members.back_to_members"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_member_detail(cx);
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_muted)
                            .child(t(loc, "members.detail_title")),
                    ),
            );
        }

        content = content
            .child(render_profile_hero(&snap, tier, loc, theme, cx))
            .child(render_wallets_section(&snap, tier, loc, theme))
            .child(render_analytics_and_plans_grid(
                &snap, tier, gap, loc, theme,
            ))
            .child(render_transactions_section(
                &snap,
                state.member_detail_tx_filter,
                mobile,
                loc,
                theme,
                cx,
            ));

        div()
            .id(id)
            .flex_1()
            .h_full()
            .pt(px(pad))
            .pb(px(24.0) + state.safe_area.total_bottom_px())
            .pl(px(pad) + state.safe_area.left_px())
            .pr(px(pad) + state.safe_area.right_px())
            .overflow_y_scroll()
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            .child(content)
            .into_any_element()
    }
}

fn render_not_found(
    id: &'static str,
    state: &AppState,
    mobile: bool,
    pad: f32,
    loc: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .h_full()
        .pt(px(pad))
        .pb(px(24.0) + state.safe_area.total_bottom_px())
        .pl(px(pad) + state.safe_area.left_px())
        .pr(px(pad) + state.safe_area.right_px())
        .overflow_y_scroll()
        .bg(theme.bg_canvas)
        .font_family(theme.font_family)
        .child(
            div().w_full().max_w(px(640.0)).mx_auto().child(
                Empty::new()
                    .bordered(true)
                    .p(px(if mobile { 20.0 } else { 32.0 }))
                    .rounded(theme.radius_xl())
                    .bg(theme.bg_surface)
                    .theme(theme)
                    .child(
                        EmptyHeader::new()
                            .child(EmptyMedia::from_icon(AppIcon::Members).theme(theme))
                            .child(
                                EmptyDescription::new(t(loc, "members.member_not_found"))
                                    .theme(theme),
                            ),
                    )
                    .child(
                        EmptyContent::new().child(
                            Button::new("member-not-found-back-btn")
                                .size(ButtonSize::Sm)
                                .icon_start(AppIcon::ArrowLeft)
                                .label(t(loc, "members.back_to_members"))
                                .theme(theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_member_detail(cx);
                                })),
                        ),
                    ),
            ),
        )
}

fn render_profile_hero(
    snap: &MemberDetailSnapshot,
    tier: DashboardLayoutTier,
    loc: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let pad = if tier.is_mobile() { 16.0 } else { 20.0 };
    let role_color = match snap.role {
        FamilyRole::Head => theme.income_color,
        FamilyRole::Custodian => theme.primary_hover,
        FamilyRole::Member => theme.text_muted,
    };
    let member_id = snap.member_id;
    let next_role = snap.next_role;

    let mut role_pill = div()
        .id(format!("member-detail-role-{member_id}"))
        .px(px(10.0))
        .py(px(4.0))
        .rounded(theme.radius_md())
        .bg(role_color.opacity(0.16))
        .border_1()
        .border_color(role_color.opacity(0.45))
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(role_color)
        .child(snap.role_full_label.clone());

    if snap.can_cycle_role {
        role_pill = role_pill
            .cursor_pointer()
            .hover(|s| s.bg(role_color.opacity(0.28)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.handle_update_member_role(member_id, next_role, cx);
            }));
    }

    let rel_badge = snap.relationship_label.as_ref().map(|rel| {
        div()
            .px(px(9.0))
            .py(px(4.0))
            .rounded(theme.radius_md())
            .bg(theme.primary_deep.opacity(0.55))
            .border_1()
            .border_color(theme.primary.opacity(0.45))
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.text_primary)
            .child(rel.clone())
    });

    let mut meta_parts = vec![snap.phone.clone(), snap.joined_label.clone()];
    if let Some(ref bday) = snap.birthday_label {
        meta_parts.push(bday.clone());
    }

    let kpi_cols = match tier {
        DashboardLayoutTier::NarrowMobile => 1,
        DashboardLayoutTier::Compact | DashboardLayoutTier::Medium => 2,
        DashboardLayoutTier::Wide => 4,
    };

    div()
        .w_full()
        .p(px(pad))
        .rounded(theme.radius_xl())
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_start()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(200.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(12.0))
                        .child(Avatar::from_profile(
                            &snap.name,
                            snap.avatar_url.as_deref(),
                            AvatarSize::Lg,
                            theme,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .truncate()
                                                .text_lg()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme.text_primary)
                                                .child(snap.name.clone()),
                                        )
                                        .when(snap.is_you, |d| {
                                            d.child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.text_muted)
                                                    .child(t(loc, "common.you_badge")),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .text_xs()
                                        .text_color(theme.text_muted)
                                        .child(meta_parts.join(" · ")),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.0))
                                .children(rel_badge)
                                .child(role_pill),
                        )
                        .when(snap.can_cycle_role, |d| {
                            d.child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(theme.text_muted)
                                    .child(t(loc, "members.cycle_role_hint")),
                            )
                        }),
                ),
        )
        .child(
            div()
                .w_full()
                .text_xs()
                .text_color(theme.text_secondary)
                .child(snap.role_desc.clone()),
        )
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(kpi_cols)
                .gap(px(10.0))
                .child(render_kpi_box(
                    t(loc, "members.custody_balance_label"),
                    snap.total_custody_balance_text.clone(),
                    snap.wallets_count_label.clone(),
                    theme.text_primary,
                    theme,
                ))
                .child(render_kpi_box(
                    t(loc, "members.income_label"),
                    snap.income_total_text.clone(),
                    snap.income_count_label.clone(),
                    theme.income_color,
                    theme,
                ))
                .child(render_kpi_box(
                    t(loc, "members.expenses_label"),
                    snap.expense_total_text.clone(),
                    snap.expense_count_label.clone(),
                    theme.expense_color,
                    theme,
                ))
                .child(render_kpi_box(
                    t(loc, "members.net_flow_label"),
                    snap.net_flow_text.clone(),
                    format!(
                        "{}: {}",
                        t(loc, "members.handovers_label"),
                        snap.handovers_breakdown_label
                    ),
                    if snap.net_flow_positive {
                        theme.income_color
                    } else {
                        theme.expense_color
                    },
                    theme,
                )),
        )
}

fn render_kpi_box(
    label: String,
    value: String,
    subtitle: String,
    value_color: gpui_kit::Hsla,
    theme: &SemanticTheme,
) -> impl IntoElement {
    div()
        .min_w_0()
        .p(px(12.0))
        .rounded(theme.radius_lg())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle.opacity(0.85))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .truncate()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_muted)
                .child(label),
        )
        .child(
            div()
                .truncate()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(value_color)
                .child(value),
        )
        .child(
            div()
                .truncate()
                .text_size(px(10.5))
                .text_color(theme.text_muted)
                .child(subtitle),
        )
}
