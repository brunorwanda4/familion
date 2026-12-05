use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use umuryango_core_domain::models::TransactionType;
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::common::{Avatar, AvatarSize, Button, ButtonSize, ButtonVariant, PresetRadius};
use crate::components::icon::AppIcon;
use crate::state::{DashboardTxFilter, MoneyTab, Screen};
use crate::theme::SemanticTheme;

/// Display mode for [`RecentTransactionsCard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecentTxMode {
    /// Family scope: shows circular custodian avatar + authorizer `(Role)` on right.
    DetailedWithAvatar,
    /// Personal scope: shows `[All | Income | Expense]` filter pills in header and compact 2-line rows.
    CompactWithFilter(DashboardTxFilter),
}

/// Destination for the bottom `View All` link in [`RecentTransactionsCard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecentTxFooterAction {
    TransactionsScreen,
    SwitchToCashFlow,
}

/// Pre-formatted item rendered by [`RecentTransactionsCard`].
#[derive(Debug, Clone)]
pub struct RecentTxItem {
    pub title: String,
    pub subtitle: String,
    pub amount_text: String,
    pub tx_type: TransactionType,
    pub actor_name: String,
    pub actor_avatar_url: Option<String>,
    pub actor_role_short: String,
}

/// Recent transactions card supporting Family detailed rows and Personal filtered compact rows.
pub struct RecentTransactionsCard;

impl RecentTransactionsCard {
    pub fn render(
        id: &'static str,
        items: &[RecentTxItem],
        mode: RecentTxMode,
        locale: Locale,
        is_mobile: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        Self::render_with_footer(
            id,
            items,
            mode,
            RecentTxFooterAction::TransactionsScreen,
            locale,
            is_mobile,
            theme,
            cx,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_with_footer(
        id: &'static str,
        items: &[RecentTxItem],
        mode: RecentTxMode,
        footer_action: RecentTxFooterAction,
        locale: Locale,
        is_mobile: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let pad = if is_mobile { 16.0 } else { 20.0 };

        let mut root = div()
            .id(id)
            .w_full()
            .h_full()
            .p(px(pad))
            .rounded(PresetRadius::XL)
            .bg(theme.bg_surface)
            .border_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(12.0));

        // Header row
        let mut header = div()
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
                    .child(t(locale, "dashboard.recent_transactions_title")),
            );

        if let RecentTxMode::CompactWithFilter(active_filter) = mode {
            header = header.child(render_filter_pills(active_filter, locale, theme, cx));
        }

        root = root.child(header);

        // Rows or empty state
        if items.is_empty() {
            root = root.child(
                div()
                    .w_full()
                    .py(px(20.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(t(locale, "dashboard.no_recent_activity")),
                    )
                    .child(
                        Button::new(format!("{id}-quick-log"))
                            .variant(ButtonVariant::Outline)
                            .size(ButtonSize::Xs)
                            .icon_start(AppIcon::Add)
                            .label(t(locale, "dashboard.quick_log_btn"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_quick_entry(window, cx);
                            })),
                    ),
            );
        } else {
            let show_avatar = matches!(mode, RecentTxMode::DetailedWithAvatar);
            let mut list = div().w_full().flex().flex_col();
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    list = list.child(
                        div()
                            .w_full()
                            .h(px(1.0))
                            .bg(theme.border_subtle.opacity(0.65)),
                    );
                }
                list = list.child(render_tx_item(item, show_avatar, theme));
            }
            root = root.child(list);
        }

        // Bottom "View All" button
        root.child(
            div()
                .id(format!("{id}-view-all"))
                .w_full()
                .pt(px(6.0))
                .pb(px(2.0))
                .border_t_1()
                .border_color(theme.border_subtle.opacity(0.65))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_primary)
                .hover(|s| s.text_color(theme.primary_hover))
                .on_click(cx.listener(move |this, _, _, cx| match footer_action {
                    RecentTxFooterAction::TransactionsScreen => {
                        this.select_screen(Screen::Transactions, cx);
                    }
                    RecentTxFooterAction::SwitchToCashFlow => {
                        this.set_money_tab(MoneyTab::CashFlow, cx);
                    }
                }))
                .child(t(locale, "dashboard.view_all")),
        )
    }
}

fn render_filter_pills(
    active: DashboardTxFilter,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let options = [
        (
            "dash-tx-filter-all",
            DashboardTxFilter::All,
            t(locale, "dashboard.filter_all"),
        ),
        (
            "dash-tx-filter-inc",
            DashboardTxFilter::Income,
            t(locale, "dashboard.filter_income"),
        ),
        (
            "dash-tx-filter-exp",
            DashboardTxFilter::Expense,
            t(locale, "dashboard.filter_expense"),
        ),
    ];

    div()
        .flex_shrink_0()
        .p(px(2.0))
        .rounded(PresetRadius::MD)
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .children(options.into_iter().map(|(id, filter, label)| {
            let is_active = active == filter;
            div()
                .id(id)
                .px(px(10.0))
                .py(px(4.0))
                .rounded(PresetRadius::SM)
                .bg(if is_active {
                    theme.primary
                } else {
                    gpui_kit::transparent_black()
                })
                .cursor_pointer()
                .text_size(px(11.0))
                .font_weight(if is_active {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if is_active {
                    gpui_kit::white()
                } else {
                    theme.text_muted
                })
                .hover(|s| {
                    if is_active {
                        s.bg(theme.primary_hover)
                    } else {
                        s.text_color(theme.text_primary)
                    }
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_dashboard_tx_filter(filter, cx);
                }))
                .child(label)
        }))
}

pub fn render_tx_item(
    item: &RecentTxItem,
    show_avatar: bool,
    theme: &SemanticTheme,
) -> impl IntoElement {
    let amount_color = match item.tx_type {
        TransactionType::Income => theme.income_color,
        TransactionType::Expense => theme.expense_color,
        TransactionType::Handover => theme.warning_color,
    };

    let mut row = div()
        .w_full()
        .py(px(10.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(10.0));

    let mut left = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0));

    if show_avatar {
        left = left.child(Avatar::from_profile(
            &item.actor_name,
            item.actor_avatar_url.as_deref(),
            AvatarSize::Default,
            theme,
        ));
    }

    left = left.child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_primary)
                    .child(item.title.clone()),
            )
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .child(item.subtitle.clone()),
            ),
    );

    let mut right = div()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(2.0))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(amount_color)
                .child(item.amount_text.clone()),
        );

    if show_avatar && !item.actor_role_short.is_empty() {
        right = right.child(
            div()
                .text_size(px(10.5))
                .text_color(theme.text_muted)
                .child(item.actor_role_short.clone()),
        );
    }

    row = row.child(left).child(right);
    row
}
