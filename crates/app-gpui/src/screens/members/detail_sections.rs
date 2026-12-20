use gpui_kit::prelude::*;
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div, px, relative,
};
use umuryango_core_domain::models::TransactionType;
use umuryango_i18n::{Locale, t};

use super::detail_metrics::{
    MemberDetailSnapshot, MemberProjectItem, MemberRecurringItem, MemberWalletItem,
};
use crate::RootView;
use crate::common::{Badge, BadgeVariant, PresetRadius};
use crate::components::dashboard::{CategorySpendingCard, render_tx_item};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::components::money::SegmentedTabBar;
use crate::components::wallet_card::WalletCard;
use crate::screens::dashboard::formatters::DashboardLayoutTier;
use crate::state::MemberTxFilter;
use crate::theme::SemanticTheme;

pub(super) fn render_wallets_section(
    snap: &MemberDetailSnapshot,
    tier: DashboardLayoutTier,
    loc: Locale,
    theme: &SemanticTheme,
) -> impl IntoElement {
    let pad = if tier.is_mobile() { 16.0 } else { 20.0 };
    let cols = if tier.is_mobile() { 1 } else { 2 };

    let mut card = div()
        .w_full()
        .p(px(pad))
        .rounded(theme.radius_xl())
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(t(loc, "members.wallets_held_title")),
                )
                .child(
                    Badge::new(snap.wallets_count_label.clone())
                        .secondary()
                        .theme(theme),
                ),
        );

    if snap.held_wallets.is_empty() {
        card = card.child(
            div()
                .w_full()
                .py(px(12.0))
                .text_xs()
                .text_color(theme.text_muted)
                .child(t(loc, "members.no_wallets_held")),
        );
    } else {
        card = card.child(
            div()
                .w_full()
                .grid()
                .grid_cols(cols)
                .gap(px(10.0))
                .children(
                    snap.held_wallets
                        .iter()
                        .map(|w| render_wallet_row(w, theme)),
                ),
        );
    }

    card
}

fn render_wallet_row(wallet: &MemberWalletItem, theme: &SemanticTheme) -> impl IntoElement {
    let mut card = div()
        .id(format!("member-wallet-{}", wallet.id))
        .min_w_0()
        .p(px(12.0))
        .rounded(theme.radius_lg())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle.opacity(0.85))
        .flex()
        .flex_col()
        .gap(px(8.0));

    if !wallet.is_active {
        card = card.opacity(0.65);
    }

    card.child(
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(app_icon(
                        WalletCard::channel_icon(wallet.channel),
                        IconSize::Sm,
                        IconTone::AccentPrimary,
                        theme,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child(wallet.name.clone()),
                    ),
            )
            .child(
                Badge::new(wallet.channel_label.clone())
                    .secondary()
                    .theme(theme),
            ),
    )
    .child(
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_baseline()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.income_color)
                    .child(wallet.balance_text.clone()),
            )
            .children(wallet.account_number.as_ref().map(|acc| {
                div()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .child(acc.clone())
            })),
    )
}

pub(super) fn render_analytics_and_plans_grid(
    snap: &MemberDetailSnapshot,
    tier: DashboardLayoutTier,
    gap: f32,
    loc: Locale,
    theme: &SemanticTheme,
) -> impl IntoElement {
    let mobile = tier.is_mobile();
    let cols = if mobile { 1 } else { 2 };

    let categories_card = CategorySpendingCard::render_custom(
        "member-detail-expense-donut",
        &t(loc, "members.top_expenses_title"),
        &t(loc, "dashboard.spent_caps"),
        &snap.total_spent_compact,
        &t(loc, "dashboard.rwf_pct_header"),
        &t(loc, "members.no_expense_categories"),
        &snap.expense_categories,
        mobile,
        theme,
    );

    let plans_card = render_plans_and_recurring_card(snap, mobile, loc, theme);

    div()
        .w_full()
        .grid()
        .grid_cols(cols)
        .gap(px(gap))
        .child(categories_card)
        .child(plans_card)
}

fn render_plans_and_recurring_card(
    snap: &MemberDetailSnapshot,
    mobile: bool,
    loc: Locale,
    theme: &SemanticTheme,
) -> impl IntoElement {
    let pad = if mobile { 16.0 } else { 20.0 };

    let mut root = div()
        .w_full()
        .h_full()
        .p(px(pad))
        .rounded(theme.radius_xl())
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .gap(px(14.0));

    let mut plans_block = div().w_full().flex().flex_col().gap(px(8.0)).child(
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_primary)
                    .child(t(loc, "members.assigned_plans_title")),
            )
            .child(
                Badge::new(snap.projects.len().to_string())
                    .secondary()
                    .theme(theme),
            ),
    );

    if snap.projects.is_empty() {
        plans_block = plans_block.child(
            div()
                .text_xs()
                .text_color(theme.text_muted)
                .child(t(loc, "members.no_assigned_plans")),
        );
    } else {
        plans_block = plans_block.children(
            snap.projects
                .iter()
                .take(5)
                .map(|item| render_project_row(item, theme)),
        );
    }

    let mut recurring_block = div()
        .w_full()
        .pt(px(10.0))
        .border_t_1()
        .border_color(theme.border_subtle.opacity(0.65))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(t(loc, "members.recurring_title")),
                )
                .child(
                    Badge::new(snap.recurring_rules.len().to_string())
                        .secondary()
                        .theme(theme),
                ),
        );

    if snap.recurring_rules.is_empty() {
        recurring_block = recurring_block.child(
            div()
                .text_xs()
                .text_color(theme.text_muted)
                .child(t(loc, "members.no_linked_recurring")),
        );
    } else {
        recurring_block = recurring_block.children(
            snap.recurring_rules
                .iter()
                .take(4)
                .map(|rule| render_recurring_row(rule, loc, theme)),
        );
    }

    root = root.child(plans_block).child(recurring_block);
    root
}

fn render_project_row(item: &MemberProjectItem, theme: &SemanticTheme) -> impl IntoElement {
    let mut subtitle = item.kind_label.clone();
    if let Some(ref d) = item.target_date_label {
        subtitle.push_str(" · ");
        subtitle.push_str(d);
    }
    if let Some(ref p) = item.progress_text {
        subtitle.push_str(" · ");
        subtitle.push_str(p);
    }

    let pct_ratio = (item.pct.clamp(0, 100) as f32) / 100.0;

    div()
        .id(format!("member-project-{}", item.id))
        .w_full()
        .px(px(10.0))
        .py(px(8.0))
        .rounded(theme.radius_md())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle.opacity(0.75))
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(item.title.clone()),
                )
                .child(
                    Badge::new(item.status_label.clone())
                        .variant(if item.is_completed {
                            BadgeVariant::Default
                        } else {
                            BadgeVariant::Secondary
                        })
                        .theme(theme),
                ),
        )
        .child(
            div()
                .w_full()
                .truncate()
                .text_size(px(11.0))
                .text_color(theme.text_muted)
                .child(subtitle),
        )
        .when(item.progress_text.is_some(), |d| {
            d.child(
                div()
                    .w_full()
                    .h(px(3.5))
                    .rounded(PresetRadius::FULL)
                    .bg(theme.bg_elevated)
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(relative(pct_ratio))
                            .rounded(PresetRadius::FULL)
                            .bg(theme.primary),
                    ),
            )
        })
}

fn render_recurring_row(
    rule: &MemberRecurringItem,
    loc: Locale,
    theme: &SemanticTheme,
) -> impl IntoElement {
    let amount_color = match rule.tx_type {
        TransactionType::Income => theme.income_color,
        TransactionType::Expense => theme.expense_color,
        TransactionType::Handover => theme.warning_color,
    };

    div()
        .id(format!("member-recurring-{}", rule.id))
        .w_full()
        .px(px(10.0))
        .py(px(8.0))
        .rounded(theme.radius_md())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle.opacity(0.75))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .child(rule.title.clone()),
                        )
                        .when(!rule.is_active, |d| {
                            d.child(
                                Badge::new(t(loc, "money_page.recurring_paused_badge"))
                                    .outline()
                                    .theme(theme),
                            )
                        }),
                )
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child(format!(
                            "{} · {} · {}",
                            rule.frequency_label, rule.wallet_name, rule.next_due_label
                        )),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(amount_color)
                .child(rule.amount_text.clone()),
        )
}

pub(super) fn render_transactions_section(
    snap: &MemberDetailSnapshot,
    active_filter: MemberTxFilter,
    mobile: bool,
    loc: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let pad = if mobile { 16.0 } else { 20.0 };
    let labels = vec![
        t(loc, "dashboard.filter_all"),
        t(loc, "dashboard.filter_income"),
        t(loc, "dashboard.filter_expense"),
        t(loc, "members.filter_handovers"),
    ];

    let tabs = SegmentedTabBar::render(
        "member-detail-tx-filter",
        &labels,
        active_filter.to_index(),
        theme,
        cx,
        |idx, this, _, cx| {
            this.set_member_detail_tx_filter(MemberTxFilter::from_index(idx), cx);
        },
    );

    let mut card = div()
        .w_full()
        .p(px(pad))
        .rounded(theme.radius_xl())
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .min_w_0()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(t(loc, "members.transactions_title")),
                )
                .child(
                    Badge::new(snap.transactions.len().to_string())
                        .secondary()
                        .theme(theme),
                ),
        )
        .child(tabs);

    if snap.transactions.is_empty() {
        card = card.child(
            div()
                .w_full()
                .py(px(20.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .child(app_icon(
                    AppIcon::Transactions,
                    IconSize::Lg,
                    IconTone::Muted,
                    theme,
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(t(loc, "members.no_member_transactions")),
                ),
        );
    } else {
        let mut list = div().w_full().flex().flex_col();
        for (idx, item) in snap.transactions.iter().enumerate() {
            if idx > 0 {
                list = list.child(
                    div()
                        .w_full()
                        .h(px(1.0))
                        .bg(theme.border_subtle.opacity(0.65)),
                );
            }
            list = list.child(render_tx_item(item, false, theme));
        }
        card = card.child(list);
    }

    card
}
