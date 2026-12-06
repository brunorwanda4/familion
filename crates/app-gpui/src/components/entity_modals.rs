//! Shared modal overlay for creating/updating wallets, projects, loans,
//! future plans, recurring schedules, and family invitations.

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ElementId, Entity, IntoElement, ParentElement, SharedString, Styled, div, px,
};
use rust_decimal::prelude::ToPrimitive;
use umuryango_core_domain::models::{LoanDirection, RecurringFrequency, TransactionType};
use umuryango_i18n::{Locale, Translator, terms};
use uuid::Uuid;

use crate::RootView;
use crate::common::{
    Alert, AlertDescription, Button, ButtonGroup, ButtonSize, ButtonVariant, DialogContent,
    DialogFooter, DialogHeader, DialogOverlay, DialogPortal, DialogTitle, Field, FloatingInput,
    InputState, Label, MoneyInput, PhoneInput, RadioGroupContainer, RadioGroupItem, Textarea,
    TextareaState,
};
use crate::components::entity_modal_inputs::EntityModalInputs;
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::components::project_form::ProjectForm;
use crate::components::wallet_form::WalletForm;
use crate::screens::dashboard::formatters::format_grouped_i128;
use crate::state::{ActiveModal, AppState};
use crate::theme::{SemanticTheme, ThemeMode};

pub struct EntityModalDialog;

impl EntityModalDialog {
    pub fn render(
        id: impl Into<ElementId>,
        modal: &ActiveModal,
        state: &AppState,
        inputs: &EntityModalInputs,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let locale = state.locale;
        let (title, icon) = match modal {
            ActiveModal::AddWallet => (
                umuryango_i18n::t(locale, "wallets.add_wallet"),
                AppIcon::PersonalWallet,
            ),
            ActiveModal::AddProject => (
                umuryango_i18n::t(locale, "projects.new_project"),
                AppIcon::Projects,
            ),
            ActiveModal::AllocateProject { title, .. } => (
                umuryango_i18n::t(locale, "projects.allocate_modal_title")
                    .replace("{title}", title),
                AppIcon::Projects,
            ),
            ActiveModal::AddLoan => (
                umuryango_i18n::t(locale, "loans.record_loan_btn"),
                AppIcon::Loans,
            ),
            ActiveModal::RepayLoan { counterparty, .. } => (
                format!(
                    "{}: {}",
                    umuryango_i18n::t(locale, "loans.repay_btn"),
                    counterparty
                ),
                AppIcon::Loans,
            ),
            ActiveModal::AddPlan => (
                umuryango_i18n::t(locale, "future_plans.new_plan"),
                AppIcon::FuturePlans,
            ),
            ActiveModal::AllocatePlan { title, .. } => (
                format!(
                    "{}: {}",
                    umuryango_i18n::t(locale, "future_plans.allocate_funds"),
                    title
                ),
                AppIcon::FuturePlans,
            ),
            ActiveModal::InviteMember => (
                umuryango_i18n::t(locale, "members.invite_member"),
                AppIcon::Members,
            ),
            ActiveModal::AddRecurring => (
                umuryango_i18n::t(locale, "money_page.new_recurring_title"),
                AppIcon::SyncPending,
            ),
        };

        let view_for_close = cx.entity().clone();

        DialogPortal::new().priority(16).child(
            DialogOverlay::new("entity-modal-overlay")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.close_modal(cx);
                }))
                .child(
                    DialogContent::new(id)
                        .show_close_button(true)
                        .on_close(move |_window, cx| {
                            view_for_close.update(cx, |this, cx| {
                                this.close_modal(cx);
                            });
                        })
                        .w(px(460.0))
                        .max_h(px(620.0))
                        .gap(px(16.0))
                        .theme(theme)
                        // Header
                        .child(
                            DialogHeader::new().pr(px(40.0)).child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(app_icon(
                                        icon,
                                        IconSize::Md,
                                        IconTone::AccentPrimary,
                                        theme,
                                    ))
                                    .child(DialogTitle::new(title).text_base().theme(theme)),
                            ),
                        )
                        // Scrollable Body
                        .child(
                            div()
                                .id("entity-modal-body-scroll")
                                .w_full()
                                .flex_1()
                                .min_h(px(0.0))
                                .overflow_y_scroll()
                                .child(Self::render_body(modal, state, inputs, locale, theme, cx)),
                        )
                        // Footer buttons
                        .child(
                            DialogFooter::new()
                                .mt(px(4.0))
                                .theme(theme)
                                .child(
                                    Button::new("entity-modal-cancel-btn")
                                        .outline()
                                        .label(umuryango_i18n::t(locale, "common.cancel"))
                                        .flex_1()
                                        .theme(theme)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.close_modal(cx);
                                        })),
                                )
                                .child(
                                    Button::new("entity-modal-submit-btn")
                                        .icon_start(AppIcon::Check)
                                        .loading(state.is_busy)
                                        .label(if state.is_busy {
                                            umuryango_i18n::t(locale, "common.loading")
                                        } else {
                                            umuryango_i18n::t(locale, "common.save")
                                        })
                                        .flex_1()
                                        .theme(theme)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.submit_entity_modal(cx);
                                        })),
                                ),
                        ),
                ),
        )
    }

    fn render_body(
        modal: &ActiveModal,
        state: &AppState,
        inputs: &EntityModalInputs,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let mut container = div().w_full().flex().flex_col().gap(px(12.0));

        match modal {
            ActiveModal::AddWallet => {
                container =
                    container.child(WalletForm::render_fields(state, inputs, locale, theme, cx));
            }
            ActiveModal::AddProject => {
                container =
                    container.child(ProjectForm::render_fields(state, inputs, locale, theme, cx));
            }
            ActiveModal::AllocateProject {
                remaining,
                wallet_name,
                ..
            } => {
                let remaining_grouped =
                    format_grouped_i128(remaining.round().to_i128().unwrap_or(0));
                container = container
                    .child(
                        Alert::new().icon(AppIcon::Projects).theme(theme).child(
                            AlertDescription::new(
                                umuryango_i18n::t(locale, "projects.remaining_hint")
                                    .replace("{amount}", &remaining_grouped),
                            )
                            .theme(theme),
                        ),
                    )
                    .children(wallet_name.as_ref().map(|w| {
                        div().text_xs().text_color(theme.text_muted).child(
                            umuryango_i18n::t(locale, "projects.wallet_source_hint")
                                .replace("{wallet}", w),
                        )
                    }))
                    .child(Self::render_money_input(
                        "modal-project-allocate-amount",
                        umuryango_i18n::t(locale, "projects.allocate_amount_label"),
                        &inputs.amount,
                        theme,
                    ));
            }
            ActiveModal::AddLoan => {
                container = container
                    .child(Self::render_loan_direction_picker(
                        state.entity_form.loan_direction,
                        locale,
                        theme,
                        cx,
                    ))
                    .child(Self::render_floating_input(
                        "modal-loan-counterparty",
                        umuryango_i18n::t(locale, "loans.counterparty"),
                        &inputs.primary,
                        theme,
                    ))
                    .child(Self::render_money_input(
                        "modal-loan-amount",
                        umuryango_i18n::t(locale, "loans.principal"),
                        &inputs.amount,
                        theme,
                    ))
                    .child(Self::render_textarea_input(
                        format!(
                            "{} ({})",
                            umuryango_i18n::t(locale, "common.notes"),
                            umuryango_i18n::t(locale, "common.optional")
                        ),
                        &inputs.description,
                        theme,
                    ));
            }
            ActiveModal::RepayLoan { remaining, .. } => {
                container = container
                    .child(
                        Alert::new().icon(AppIcon::Loans).theme(theme).child(
                            AlertDescription::new(format!(
                                "{}: {} RWF",
                                umuryango_i18n::t(locale, "loans.remaining"),
                                remaining
                            ))
                            .theme(theme),
                        ),
                    )
                    .child(Self::render_money_input(
                        "modal-repay-amount",
                        umuryango_i18n::t(locale, "loans.repay_amount"),
                        &inputs.amount,
                        theme,
                    ));
            }
            ActiveModal::AddPlan => {
                container = container
                    .child(Self::render_floating_input(
                        "modal-plan-title",
                        umuryango_i18n::t(locale, "future_plans.plan_title"),
                        &inputs.primary,
                        theme,
                    ))
                    .child(Self::render_money_input(
                        "modal-plan-cost",
                        umuryango_i18n::t(locale, "future_plans.estimated_cost"),
                        &inputs.amount,
                        theme,
                    ))
                    .child(Self::render_textarea_input(
                        umuryango_i18n::t(locale, "projects.project_description"),
                        &inputs.description,
                        theme,
                    ));
            }
            ActiveModal::AllocatePlan { .. } => {
                container = container.child(Self::render_money_input(
                    "modal-plan-allocate-amount",
                    umuryango_i18n::t(locale, "future_plans.allocate_amount"),
                    &inputs.amount,
                    theme,
                ));
            }
            ActiveModal::InviteMember => {
                container = container
                    .child(
                        PhoneInput::new("modal-invite-phone", &inputs.invite_phone)
                            .label(Translator::t(locale, terms::PHONE_NUMBER, None))
                            .height(px(44.0))
                            .radius(px(10.0))
                            .disabled(state.is_busy)
                            .theme(theme),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(umuryango_i18n::t(locale, "settings.add_member_hint")),
                    );
            }
            ActiveModal::AddRecurring => {
                container = container
                    .child(Self::render_recurring_type_picker(
                        state.entity_form.recurring_tx_type,
                        locale,
                        theme,
                        cx,
                    ))
                    .child(Self::render_floating_input(
                        "modal-recurring-title",
                        umuryango_i18n::t(locale, "money_page.recurring_title_label"),
                        &inputs.primary,
                        theme,
                    ))
                    .child(Self::render_money_input(
                        "modal-recurring-amount",
                        umuryango_i18n::t(locale, "common.amount"),
                        &inputs.amount,
                        theme,
                    ))
                    .child(Self::render_recurring_frequency_picker(
                        state.entity_form.recurring_frequency,
                        locale,
                        theme,
                        cx,
                    ))
                    .child(Self::render_recurring_wallet_picker(
                        state,
                        state.entity_form.recurring_wallet_id,
                        locale,
                        theme,
                        cx,
                    ))
                    .child(Self::render_floating_input(
                        "modal-recurring-category",
                        format!(
                            "{} ({})",
                            umuryango_i18n::t(locale, "transactions.category"),
                            umuryango_i18n::t(locale, "common.optional")
                        ),
                        &inputs.secondary,
                        theme,
                    ));
            }
        }

        container
    }

    pub(crate) fn render_floating_input(
        id: &'static str,
        label: impl Into<SharedString>,
        input_state: &Entity<InputState>,
        theme: &SemanticTheme,
    ) -> impl IntoElement {
        let border_color = if theme.mode == ThemeMode::Dark {
            theme.text_primary.opacity(0.16)
        } else {
            theme.border_subtle
        };

        FloatingInput::new(id, label, input_state)
            .outlined()
            .radius(theme.radius_lg())
            .height_px(40.0)
            .horizontal_padding(12.0)
            .bg_color(theme.bg_canvas)
            .border_color(border_color)
            .focus_border_color(theme.primary_hover)
            .on_surface()
            .label_bg(theme.bg_surface)
            .ring(false)
            .theme(theme)
    }

    pub(crate) fn render_money_input(
        id: &'static str,
        label: impl Into<SharedString>,
        input_state: &Entity<InputState>,
        theme: &SemanticTheme,
    ) -> impl IntoElement {
        MoneyInput::new(id, input_state)
            .label(label)
            .radius(theme.radius_lg())
            .theme(theme)
    }

    pub(crate) fn render_textarea_input(
        label: impl Into<SharedString>,
        textarea_state: &Entity<TextareaState>,
        theme: &SemanticTheme,
    ) -> impl IntoElement {
        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(label).theme(theme))
            .child(Textarea::new(textarea_state).outlined(true).theme(theme))
    }

    fn render_loan_direction_picker(
        selected: LoanDirection,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let selected_idx = match selected {
            LoanDirection::Lent => Some(0usize),
            LoanDirection::Borrowed => Some(1usize),
        };
        let view = cx.entity().clone();

        Field::new()
            .gap(px(8.0))
            .theme(theme)
            .child(Label::new(umuryango_i18n::t(locale, "loans.direction")).theme(theme))
            .child(
                RadioGroupContainer::new("modal-loan-direction-radio")
                    .gap(px(10.0))
                    .selected_index(selected_idx)
                    .item(
                        RadioGroupItem::new("modal-loan-dir-lent")
                            .label(umuryango_i18n::t(locale, "loans.lent_out_title"))
                            .primary_accent(true),
                    )
                    .item(
                        RadioGroupItem::new("modal-loan-dir-borrowed")
                            .label(umuryango_i18n::t(locale, "loans.borrowed_title"))
                            .primary_accent(true),
                    )
                    .theme(theme)
                    .on_change(move |idx, _window, cx| {
                        let dir = if *idx == 1 {
                            LoanDirection::Borrowed
                        } else {
                            LoanDirection::Lent
                        };
                        view.update(cx, |this, cx| {
                            this.state.entity_form.loan_direction = dir;
                            cx.notify();
                        });
                    }),
            )
    }

    fn render_recurring_type_picker(
        selected: TransactionType,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let options = [
            (
                "income",
                TransactionType::Income,
                umuryango_i18n::t(locale, "money_page.legend_income"),
            ),
            (
                "expense",
                TransactionType::Expense,
                umuryango_i18n::t(locale, "money_page.legend_expenses"),
            ),
        ];

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(umuryango_i18n::t(locale, "money_page.col_type")).theme(theme))
            .child(
                ButtonGroup::horizontal()
                    .w_full()
                    .children(options.into_iter().map(|(slug, kind, label)| {
                        let is_sel = selected == kind;
                        Button::new(format!("modal-rec-type-{slug}"))
                            .variant(if is_sel {
                                ButtonVariant::Default
                            } else {
                                ButtonVariant::Outline
                            })
                            .size(ButtonSize::Sm)
                            .label(label)
                            .flex_1()
                            .theme(theme)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.entity_form.recurring_tx_type = kind;
                                cx.notify();
                            }))
                    })),
            )
    }

    fn render_recurring_frequency_picker(
        selected: RecurringFrequency,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let freqs = [
            (
                "weekly",
                RecurringFrequency::Weekly,
                umuryango_i18n::t(locale, "money_page.freq_weekly"),
            ),
            (
                "monthly",
                RecurringFrequency::Monthly,
                umuryango_i18n::t(locale, "money_page.freq_monthly"),
            ),
            (
                "quarterly",
                RecurringFrequency::Quarterly,
                umuryango_i18n::t(locale, "money_page.freq_quarterly"),
            ),
            (
                "yearly",
                RecurringFrequency::Yearly,
                umuryango_i18n::t(locale, "money_page.freq_yearly"),
            ),
        ];

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(umuryango_i18n::t(locale, "money_page.frequency_label")).theme(theme))
            .child(
                ButtonGroup::horizontal()
                    .w_full()
                    .children(freqs.into_iter().map(|(slug, freq, label)| {
                        let is_sel = selected == freq;
                        Button::new(format!("modal-rec-freq-{slug}"))
                            .variant(if is_sel {
                                ButtonVariant::Default
                            } else {
                                ButtonVariant::Outline
                            })
                            .size(ButtonSize::Xs)
                            .label(label)
                            .flex_1()
                            .theme(theme)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.entity_form.recurring_frequency = freq;
                                cx.notify();
                            }))
                    })),
            )
    }

    fn render_recurring_wallet_picker(
        state: &AppState,
        selected: Option<Uuid>,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let wallets = state.active_wallets();
        let active_id = selected.or_else(|| wallets.first().map(|w| w.id));

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(
                Label::new(umuryango_i18n::t(locale, "money_page.modal_wallet_label")).theme(theme),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(6.0))
                    .children(wallets.iter().map(|w| {
                        let wid = w.id;
                        let is_sel = active_id == Some(wid);
                        Button::new(format!("modal-rec-wallet-{wid}"))
                            .variant(if is_sel {
                                ButtonVariant::Default
                            } else {
                                ButtonVariant::Outline
                            })
                            .size(ButtonSize::Xs)
                            .label(w.name.clone())
                            .theme(theme)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.entity_form.recurring_wallet_id = Some(wid);
                                cx.notify();
                            }))
                    })),
            )
    }
}
