//! Shared Expense recipient picker (Person + Recipient Wallet / external number)
//! for `RecurringForm` and `RecurringPayForm`.

use gpui_kit::{Context, ElementId, IntoElement, ParentElement, SharedString, Styled, div, px};
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::RootView;
use crate::common::{Field, Label, Select, SelectItem};
use crate::components::entity_modal_inputs::EntityModalInputs;
use crate::components::entity_modals::EntityModalDialog;
use crate::state::AppState;
use crate::theme::{SemanticTheme, ThemeMode};

const CUSTOM_OPTION: &str = "__custom__";

pub struct RecurringRecipientPicker;

impl RecurringRecipientPicker {
    pub fn render(
        state: &AppState,
        inputs: &EntityModalInputs,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let is_family = state.active_scope.is_family();
        let active_members: Vec<_> = state
            .family_members
            .iter()
            .filter(|m| m.is_active)
            .collect();

        let selected_member_id = state
            .entity_form
            .recurring_recipient_member_id
            .filter(|uid| active_members.iter().any(|m| m.user_id == *uid));

        let show_custom_person_input = !is_family || selected_member_id.is_none();

        let mut container = div().w_full().flex().flex_col().gap(px(12.0));

        if is_family && !active_members.is_empty() {
            let select_value = selected_member_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| CUSTOM_OPTION.to_string());
            let view = cx.entity().clone();
            let inputs_name_ent = inputs.recurring_recipient_name.clone();
            let inputs_wallet_ent = inputs.recurring_recipient_wallet.clone();

            let select = styled_outlined_select("modal-recurring-recipient-person-select", theme)
                .max_content_height(220.0)
                .placeholder(t(
                    locale,
                    "money_page.recurring_recipient_person_placeholder",
                ))
                .value(select_value)
                .items(
                    active_members
                        .iter()
                        .map(|m| {
                            let name = member_display_name(m);
                            SelectItem::new(
                                ElementId::Name(
                                    format!("modal-rec-recip-member-{}", m.user_id).into(),
                                ),
                                m.user_id.to_string(),
                                name,
                            )
                        })
                        .chain(std::iter::once(SelectItem::new(
                            ElementId::Name("modal-rec-recip-member-custom".into()),
                            CUSTOM_OPTION,
                            t(locale, "money_page.recurring_recipient_custom_option"),
                        ))),
                )
                .on_value_change(move |val: &SharedString, window, cx| {
                    let raw = val.as_ref();
                    if raw == CUSTOM_OPTION {
                        inputs_name_ent.update(cx, |input, cx| input.set_value("", window, cx));
                        inputs_wallet_ent.update(cx, |input, cx| input.set_value("", window, cx));
                        view.update(cx, |this, cx| {
                            this.state.entity_form.recurring_recipient_member_id = None;
                            this.state.entity_form.recurring_recipient_name.clear();
                            this.state.entity_form.recurring_recipient_wallet_id = None;
                            this.state
                                .entity_form
                                .recurring_recipient_wallet_name
                                .clear();
                            cx.notify();
                        });
                    } else if let Ok(uid) = Uuid::parse_str(raw) {
                        let (member_name, default_wallet) = view.update(cx, |this, cx| {
                            let name = this
                                .state
                                .family_members
                                .iter()
                                .find(|m| m.user_id == uid)
                                .map(member_display_name)
                                .unwrap_or_default();
                            let member_wallet = this
                                .state
                                .wallets
                                .iter()
                                .find(|w| w.is_active && w.custodian_id == Some(uid))
                                .map(|w| (w.id, w.name.clone()));

                            this.state.entity_form.recurring_recipient_member_id = Some(uid);
                            this.state.entity_form.recurring_recipient_name = name.clone();
                            if let Some((wid, wname)) = member_wallet.clone() {
                                this.state.entity_form.recurring_recipient_wallet_id = Some(wid);
                                this.state.entity_form.recurring_recipient_wallet_name = wname;
                            } else {
                                this.state.entity_form.recurring_recipient_wallet_id = None;
                                this.state
                                    .entity_form
                                    .recurring_recipient_wallet_name
                                    .clear();
                            }
                            cx.notify();
                            (name, member_wallet)
                        });
                        inputs_name_ent
                            .update(cx, |input, cx| input.set_value(&member_name, window, cx));
                        let wallet_text = default_wallet.map(|(_, n)| n).unwrap_or_default();
                        inputs_wallet_ent
                            .update(cx, |input, cx| input.set_value(&wallet_text, window, cx));
                    }
                });

            container = container.child(
                Field::new()
                    .gap(px(6.0))
                    .theme(theme)
                    .child(
                        Label::new(t(locale, "money_page.recurring_recipient_person_label"))
                            .theme(theme),
                    )
                    .child(select),
            );
        }

        if show_custom_person_input {
            container = container.child(EntityModalDialog::render_floating_input(
                "modal-recurring-recipient-name-input",
                t(locale, "money_page.recurring_recipient_name_label"),
                &inputs.recurring_recipient_name,
                theme,
            ));
        }

        // Recipient Wallet candidates: member's wallets when a member is selected, else active wallets in scope.
        let member_wallets: Vec<_> = if let Some(uid) = selected_member_id {
            state
                .wallets
                .iter()
                .filter(|w| w.is_active && w.custodian_id == Some(uid))
                .collect()
        } else {
            Vec::new()
        };
        let candidate_wallets: Vec<_> = if !member_wallets.is_empty() {
            member_wallets
        } else if selected_member_id.is_none() {
            state.active_wallets().iter().collect()
        } else {
            Vec::new()
        };

        let selected_wallet_id = state
            .entity_form
            .recurring_recipient_wallet_id
            .filter(|wid| candidate_wallets.iter().any(|w| w.id == *wid));
        let show_custom_wallet_input = candidate_wallets.is_empty() || selected_wallet_id.is_none();

        if !candidate_wallets.is_empty() {
            let wallet_select_value = selected_wallet_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| CUSTOM_OPTION.to_string());
            let view = cx.entity().clone();
            let inputs_name_ent = inputs.recurring_recipient_name.clone();
            let inputs_wallet_ent = inputs.recurring_recipient_wallet.clone();

            let select = styled_outlined_select("modal-recurring-recipient-wallet-select", theme)
                .max_content_height(200.0)
                .placeholder(t(
                    locale,
                    "money_page.recurring_recipient_wallet_placeholder",
                ))
                .value(wallet_select_value)
                .items(
                    candidate_wallets
                        .iter()
                        .map(|w| {
                            let label = match state.custodian_name_for_wallet(w) {
                                Some(cust) => format!("{} ({})", w.name, cust),
                                None => w.name.clone(),
                            };
                            SelectItem::new(
                                ElementId::Name(format!("modal-rec-recip-wallet-{}", w.id).into()),
                                w.id.to_string(),
                                label,
                            )
                        })
                        .chain(std::iter::once(SelectItem::new(
                            ElementId::Name("modal-rec-recip-wallet-custom".into()),
                            CUSTOM_OPTION,
                            t(
                                locale,
                                "money_page.recurring_recipient_wallet_custom_option",
                            ),
                        ))),
                )
                .on_value_change(move |val: &SharedString, window, cx| {
                    let raw = val.as_ref();
                    if raw == CUSTOM_OPTION {
                        inputs_wallet_ent.update(cx, |input, cx| input.set_value("", window, cx));
                        view.update(cx, |this, cx| {
                            this.state.entity_form.recurring_recipient_wallet_id = None;
                            this.state
                                .entity_form
                                .recurring_recipient_wallet_name
                                .clear();
                            cx.notify();
                        });
                    } else if let Ok(wid) = Uuid::parse_str(raw) {
                        let (wname, inferred_member) = view.update(cx, |this, cx| {
                            let found = this.state.wallets.iter().find(|w| w.id == wid).cloned();
                            let wname = found.as_ref().map(|w| w.name.clone()).unwrap_or_default();
                            let mut inferred_name: Option<String> = None;
                            this.state.entity_form.recurring_recipient_wallet_id = Some(wid);
                            this.state.entity_form.recurring_recipient_wallet_name = wname.clone();

                            if this
                                .state
                                .entity_form
                                .recurring_recipient_member_id
                                .is_none()
                                && this
                                    .state
                                    .entity_form
                                    .recurring_recipient_name
                                    .trim()
                                    .is_empty()
                                && let Some(cuid) = found.and_then(|w| w.custodian_id)
                                && let Some(name) = this.state.actor_name(cuid)
                            {
                                this.state.entity_form.recurring_recipient_member_id = Some(cuid);
                                this.state.entity_form.recurring_recipient_name = name.clone();
                                inferred_name = Some(name);
                            }
                            cx.notify();
                            (wname, inferred_name)
                        });
                        inputs_wallet_ent
                            .update(cx, |input, cx| input.set_value(&wname, window, cx));
                        if let Some(mname) = inferred_member {
                            inputs_name_ent
                                .update(cx, |input, cx| input.set_value(&mname, window, cx));
                        }
                    }
                });

            container = container.child(
                Field::new()
                    .gap(px(6.0))
                    .theme(theme)
                    .child(
                        Label::new(t(locale, "money_page.recurring_recipient_wallet_label"))
                            .theme(theme),
                    )
                    .child(select),
            );
        }

        if show_custom_wallet_input {
            container = container.child(EntityModalDialog::render_floating_input(
                "modal-recurring-recipient-wallet-input",
                t(locale, "money_page.recurring_recipient_wallet_name_label"),
                &inputs.recurring_recipient_wallet,
                theme,
            ));
        }

        container
    }
}

fn member_display_name(m: &umuryango_core_domain::models::FamilyMemberView) -> String {
    m.display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&m.full_name)
        .to_string()
}

fn control_border_color(theme: &SemanticTheme) -> gpui_kit::Hsla {
    if theme.mode == ThemeMode::Dark {
        theme.text_primary.opacity(0.16)
    } else {
        theme.border_subtle
    }
}

fn styled_outlined_select(id: &'static str, theme: &SemanticTheme) -> Select {
    Select::new(id)
        .w_full()
        .outlined(true)
        .radius(theme.radius_lg())
        .height_px(40.0)
        .trigger_bg(theme.bg_canvas)
        .border_color(control_border_color(theme))
        .focus_border_color(theme.primary_hover)
        .theme(theme)
}
