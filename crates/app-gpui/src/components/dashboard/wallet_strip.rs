use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::RootView;
use crate::common::{Avatar, AvatarSize, Button, ButtonSize, ButtonVariant};
use crate::components::icon::AppIcon;
use crate::screens::dashboard::formatters::DashboardLayoutTier;
use crate::state::{ActiveModal, Screen};
use crate::theme::SemanticTheme;

/// Visual variant for [`WalletStrip`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalletStripVariant {
    /// Family scope: custodian avatar + short name + recency, `{Wallet} · {CHANNEL}`, bold balance.
    FamilyCustody,
    /// Personal scope: uppercase `{CHANNEL}`, `{Wallet}`, bold balance + recency.
    PersonalWallets,
}

/// Pre-formatted wallet card item rendered by [`WalletStrip`].
#[derive(Debug, Clone)]
pub struct WalletStripItem {
    pub id: Uuid,
    pub name: String,
    pub channel_upper: String,
    pub balance_text: String,
    pub recency_label: String,
    pub custodian_name: String,
    pub custodian_short_name: String,
    pub custodian_avatar_url: Option<String>,
}

/// Responsive wallet strip: horizontal scroll strip on mobile, 2/3-col grid on Tablet/Desktop.
pub struct WalletStrip;

impl WalletStrip {
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        id: &'static str,
        wallets: &[WalletStripItem],
        variant: WalletStripVariant,
        tier: DashboardLayoutTier,
        can_create_wallet: bool,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let is_mobile = tier.is_mobile();
        let title = match variant {
            WalletStripVariant::FamilyCustody => t(locale, "dashboard.custody_breakdown_title"),
            WalletStripVariant::PersonalWallets => t(locale, "dashboard.my_wallets_title"),
        };

        let mut header = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_primary)
                    .child(title),
            );

        if matches!(variant, WalletStripVariant::PersonalWallets) {
            let channels_label = t(locale, "dashboard.private_channels_count")
                .replace("{count}", &wallets.len().to_string());
            header = header.child(
                div()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .child(channels_label),
            );
        }

        let body = if wallets.is_empty() {
            div()
                .w_full()
                .p(px(16.0))
                .rounded(theme.radius_xl())
                .bg(theme.bg_surface)
                .border_1()
                .border_color(theme.border_subtle)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(t(locale, "wallets.no_wallets")),
                )
                .children(can_create_wallet.then(|| {
                    Button::new(format!("{id}-add-wallet"))
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Xs)
                        .icon_start(AppIcon::Add)
                        .label(t(locale, "wallets.add_wallet"))
                        .theme(theme)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_modal(ActiveModal::AddWallet, window, cx);
                        }))
                }))
                .into_any_element()
        } else if is_mobile {
            div()
                .id(format!("{id}-scroll"))
                .w_full()
                .overflow_x_scroll()
                .flex()
                .flex_row()
                .gap(px(10.0))
                .children(wallets.iter().map(|item| {
                    render_wallet_tile(item, variant, true, theme, cx).into_any_element()
                }))
                .into_any_element()
        } else {
            let cols = match tier {
                DashboardLayoutTier::Wide => 3,
                _ => 2,
            };
            div()
                .w_full()
                .grid()
                .grid_cols(cols)
                .gap(px(12.0))
                .children(wallets.iter().map(|item| {
                    render_wallet_tile(item, variant, false, theme, cx).into_any_element()
                }))
                .into_any_element()
        };

        div()
            .id(id)
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(header)
            .child(body)
    }
}

fn render_wallet_tile(
    item: &WalletStripItem,
    variant: WalletStripVariant,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let mut card = div()
        .id(format!("dash-wallet-{}", item.id))
        .p(px(12.0))
        .rounded(theme.radius_xl())
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(6.0))
        .cursor_pointer()
        .hover(|s| s.border_color(theme.primary.opacity(0.65)))
        .on_click(cx.listener(|this, _, _, cx| {
            this.select_screen(Screen::Transactions, cx);
        }));

    if is_mobile {
        card = card.w(px(210.0)).flex_shrink_0();
    } else {
        card = card.w_full().min_w_0();
    }

    match variant {
        WalletStripVariant::FamilyCustody => card
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(Avatar::from_profile(
                                &item.custodian_name,
                                item.custodian_avatar_url.as_deref(),
                                AvatarSize::Sm,
                                theme,
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .truncate()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text_primary)
                                    .child(item.custodian_short_name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(10.5))
                            .text_color(theme.text_muted)
                            .child(item.recency_label.clone()),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .child(format!("{} · {}", item.name, item.channel_upper)),
            )
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_base()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_primary)
                    .child(item.balance_text.clone()),
            ),
        WalletStripVariant::PersonalWallets => card
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_muted)
                    .child(item.channel_upper.clone()),
            )
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_xs()
                    .text_color(theme.text_secondary)
                    .child(item.name.clone()),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_baseline()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child(item.balance_text.clone()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(10.5))
                            .text_color(theme.text_muted)
                            .child(item.recency_label.clone()),
                    ),
            ),
    }
}
