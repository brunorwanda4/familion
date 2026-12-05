//! Dedicated Wallet creation form component (`Name`, `Type`, and `Family Member` custodian).

use gpui_kit::{Context, IntoElement, ParentElement, Styled, div, px};
use umuryango_core_domain::models::WalletChannel;
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::RootView;
use crate::common::{Field, Label, NativeSelect, NativeSelectOption, text_field};
use crate::components::entity_modal_inputs::EntityModalInputs;
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub struct WalletForm;

impl WalletForm {
    pub fn render_fields(
        state: &AppState,
        inputs: &EntityModalInputs,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let selected_channel_key = match state.entity_form.wallet_channel {
            WalletChannel::CashInHand => "cash",
            WalletChannel::Bank => "bank",
            WalletChannel::MobileMoney => "momo",
        };

        let view_for_type = cx.entity().clone();
        let type_select = NativeSelect::new("modal-wallet-channel-select")
            .boxed(true)
            .value(selected_channel_key)
            .options([
                NativeSelectOption::new("cash", t(locale, "wallets.channel_cash_short")),
                NativeSelectOption::new("bank", t(locale, "wallets.channel_bank")),
                NativeSelectOption::new("momo", t(locale, "wallets.channel_phone_momo")),
            ])
            .theme(theme)
            .on_change(move |val, _window, cx| {
                let channel = match val.as_ref() {
                    "cash" => WalletChannel::CashInHand,
                    "bank" => WalletChannel::Bank,
                    _ => WalletChannel::MobileMoney,
                };
                view_for_type.update(cx, |this, cx| {
                    this.state.entity_form.wallet_channel = channel;
                    cx.notify();
                });
            });

        let type_field = Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "wallets.channel")).theme(theme))
            .child(type_select);

        let is_family = state.active_scope.is_family();

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(text_field(
                "modal-wallet-name",
                t(locale, "wallets.wallet_name"),
                &inputs.primary,
                theme,
            ))
            .child(type_field)
            .children(is_family.then(|| Self::render_custodian_field(state, locale, theme, cx)))
    }

    fn render_custodian_field(
        state: &AppState,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let mut members: Vec<(Uuid, String)> = state
            .family_members
            .iter()
            .map(|m| {
                let name = m
                    .display_name
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| m.full_name.clone());
                (m.user_id, name)
            })
            .collect();

        if !state.user_id.is_nil() && !members.iter().any(|(id, _)| *id == state.user_id) {
            let fallback = if state.user_name.trim().is_empty() {
                t(locale, "money_page.self_actor")
            } else {
                state.user_name.clone()
            };
            members.insert(0, (state.user_id, fallback));
        }

        let selected_custodian = state
            .entity_form
            .wallet_custodian_id
            .or_else(|| members.first().map(|(id, _)| *id))
            .unwrap_or(state.user_id);

        let view_for_custodian = cx.entity().clone();
        let member_select = NativeSelect::new("modal-wallet-custodian-select")
            .boxed(true)
            .value(selected_custodian.to_string())
            .options(
                members
                    .into_iter()
                    .map(|(uid, name)| NativeSelectOption::new(uid.to_string(), name)),
            )
            .theme(theme)
            .on_change(move |val, _window, cx| {
                if let Ok(parsed) = Uuid::parse_str(val.as_ref()) {
                    view_for_custodian.update(cx, |this, cx| {
                        this.state.entity_form.wallet_custodian_id = Some(parsed);
                        cx.notify();
                    });
                }
            });

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "wallets.custodian_member_label")).theme(theme))
            .child(member_select)
    }
}
