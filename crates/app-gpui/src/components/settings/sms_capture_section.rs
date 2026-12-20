//! Settings section for "MoMo & bank SMS" auto-capture configuration.

use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
};
use umuryango_core_domain::models::WalletChannel;
use umuryango_core_domain::sms::{SenderRule, SmsProvider};
use umuryango_i18n::t;

use crate::RootView;
use crate::common::{
    Badge, BadgeVariant, Button, ButtonSize, ButtonVariant, Card, CardContent, CardHeader,
    CardSize, CardTitle, Input, Switch, SwitchSize,
};
use crate::screens::settings::SettingsScreenInputs;
use crate::sms_capture::{
    SmsCaptureState, has_sms_permission, request_sms_permission, sync_sms_config_to_android,
};
use crate::state::AppState;
use crate::theme::SemanticTheme;

#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::SmsCaptureRepository;

pub struct SmsCaptureSection;

impl SmsCaptureSection {
    pub fn render(
        state: &AppState,
        sms: &SmsCaptureState,
        inputs: &SettingsScreenInputs,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let loc = state.locale;
        let cfg = &sms.config;

        let view_toggle = cx.entity().clone();
        let view_perm = cx.entity().clone();
        let view_disc_ok = cx.entity().clone();
        let view_disc_cancel = cx.entity().clone();
        let view_add_toggle = cx.entity().clone();
        let view_add_momo = cx.entity().clone();
        let view_add_bank = cx.entity().clone();
        let view_add_save = cx.entity().clone();
        let view_add_name = cx.entity().clone();

        Card::new()
            .size(CardSize::Sm)
            .gap(px(12.0))
            .py(px(16.0))
            .border_1()
            .border_color(theme.border_subtle)
            .theme(theme)
            .child(
                CardHeader::new().size(CardSize::Sm).theme(theme).child(
                    CardTitle::new(t(loc, "sms_capture.section_title"))
                        .text_base()
                        .theme(theme),
                ),
            )
            .child(
                CardContent::new()
                    .size(CardSize::Sm)
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(theme.bg_canvas)
                            .border_1()
                            .border_color(theme.border_subtle)
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text_primary)
                                            .child(t(loc, "sms_capture.toggle_label")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(theme.text_muted)
                                            .child(t(loc, "sms_capture.toggle_desc")),
                                    ),
                            )
                            .child(
                                Switch::new("settings-sms-master-toggle")
                                    .checked(cfg.enabled)
                                    .theme(theme)
                                    .on_change(move |checked, _, cx| {
                                        let next = *checked;
                                        view_toggle.update(cx, |this, cx| {
                                            this.toggle_sms_capture(next, cx);
                                        });
                                    }),
                            ),
                    )
                    .children(sms.show_disclosure.then(|| {
                        div()
                            .p(px(12.0))
                            .rounded(px(8.0))
                            .bg(theme.bg_canvas)
                            .border_1()
                            .border_color(theme.accent_primary)
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text_primary)
                                    .child(t(loc, "sms_capture.disclosure_title")),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_secondary)
                                    .child(t(loc, "sms_capture.disclosure_body")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        Button::new("sms-disclosure-continue")
                                            .variant(ButtonVariant::Default)
                                            .size(ButtonSize::Sm)
                                            .theme(theme)
                                            .label(t(loc, "sms_capture.disclosure_continue"))
                                            .on_click(move |_, _, cx| {
                                                view_disc_ok.update(cx, |this, cx| {
                                                    this.confirm_sms_disclosure(cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("sms-disclosure-cancel")
                                            .variant(ButtonVariant::Ghost)
                                            .size(ButtonSize::Sm)
                                            .theme(theme)
                                            .label(t(loc, "sms_capture.disclosure_cancel"))
                                            .on_click(move |_, _, cx| {
                                                view_disc_cancel.update(cx, |this, cx| {
                                                    this.sms_capture.show_disclosure = false;
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            )
                    }))
                    .children(
                        (cfg.enabled && !sms.has_permission && cfg!(target_os = "android")).then(
                            || {
                                div()
                                    .p(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(theme.bg_canvas)
                                    .border_1()
                                    .border_color(theme.accent_primary)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_size(px(12.0))
                                            .text_color(theme.text_secondary)
                                            .child(t(loc, "sms_capture.permission_required")),
                                    )
                                    .child(
                                        Button::new("sms-grant-perm-btn")
                                            .variant(ButtonVariant::Default)
                                            .size(ButtonSize::Xs)
                                            .theme(theme)
                                            .label(t(loc, "sms_capture.grant_permission"))
                                            .on_click(move |_, _, cx| {
                                                view_perm.update(cx, |this, cx| {
                                                    let _ = request_sms_permission();
                                                    this.sms_capture.has_permission =
                                                        has_sms_permission();
                                                    cx.notify();
                                                });
                                            }),
                                    )
                            },
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text_secondary)
                                            .child(t(loc, "sms_capture.senders_title")),
                                    )
                                    .child(
                                        Button::new("sms-add-sender-toggle")
                                            .variant(ButtonVariant::Outline)
                                            .size(ButtonSize::Xs)
                                            .theme(theme)
                                            .label(t(loc, "sms_capture.add_sender_btn"))
                                            .on_click(move |_, _, cx| {
                                                view_add_toggle.update(cx, |this, cx| {
                                                    this.sms_capture.add_sender_open =
                                                        !this.sms_capture.add_sender_open;
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            )
                            .children(cfg.rules.iter().enumerate().map(|(idx, rule)| {
                                render_sender_rule_row(idx, rule, loc, theme, cx)
                            })),
                    )
                    .children(sms.add_sender_open.then(|| {
                        let is_bank = sms.add_sender_channel == WalletChannel::Bank;
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(theme.bg_canvas)
                            .border_1()
                            .border_color(theme.border_subtle)
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text_secondary)
                                    .child(t(loc, "sms_capture.sender_name_label")),
                            )
                            .child(Input::new(&inputs.sms_sender_name).theme(theme))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        Button::new("sms-type-momo")
                                            .variant(if !is_bank {
                                                ButtonVariant::Default
                                            } else {
                                                ButtonVariant::Outline
                                            })
                                            .size(ButtonSize::Xs)
                                            .theme(theme)
                                            .label(t(loc, "sms_capture.type_mobile_money"))
                                            .on_click(move |_, _, cx| {
                                                view_add_momo.update(cx, |this, cx| {
                                                    this.sms_capture.add_sender_channel =
                                                        WalletChannel::MobileMoney;
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("sms-type-bank")
                                            .variant(if is_bank {
                                                ButtonVariant::Default
                                            } else {
                                                ButtonVariant::Outline
                                            })
                                            .size(ButtonSize::Xs)
                                            .theme(theme)
                                            .label(t(loc, "sms_capture.type_bank"))
                                            .on_click(move |_, _, cx| {
                                                view_add_bank.update(cx, |this, cx| {
                                                    this.sms_capture.add_sender_channel =
                                                        WalletChannel::Bank;
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("sms-save-sender-btn")
                                            .variant(ButtonVariant::Default)
                                            .size(ButtonSize::Xs)
                                            .theme(theme)
                                            .label(t(loc, "sms_capture.save_sender"))
                                            .on_click(move |_, window, cx| {
                                                view_add_save.update(cx, |this, cx| {
                                                    this.add_custom_sms_sender(window, cx);
                                                });
                                            }),
                                    ),
                            )
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .pt(px(4.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text_secondary)
                                    .child(t(loc, "sms_capture.own_names_title")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme.text_muted)
                                    .child(t(loc, "sms_capture.own_names_desc")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .children(cfg.own_names.iter().enumerate().map(|(i, name)| {
                                        let nm = name.clone();
                                        let view_rm = cx.entity().clone();
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(4.0))
                                            .child(
                                                Badge::new(name.clone())
                                                    .variant(BadgeVariant::Secondary)
                                                    .theme(theme),
                                            )
                                            .child(
                                                Button::new(("sms-rm-own-name", i))
                                                    .variant(ButtonVariant::Ghost)
                                                    .size(ButtonSize::Xs)
                                                    .theme(theme)
                                                    .label("x")
                                                    .on_click(move |_, _, cx| {
                                                        let target = nm.clone();
                                                        view_rm.update(cx, |this, cx| {
                                                            this.remove_sms_own_name(&target, cx);
                                                        });
                                                    }),
                                            )
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .child(Input::new(&inputs.sms_own_name).theme(theme)),
                                    )
                                    .child(
                                        Button::new("sms-add-own-name-btn")
                                            .variant(ButtonVariant::Outline)
                                            .size(ButtonSize::Sm)
                                            .theme(theme)
                                            .label(t(loc, "sms_capture.add_name"))
                                            .on_click(move |_, window, cx| {
                                                view_add_name.update(cx, |this, cx| {
                                                    this.add_sms_own_name(window, cx);
                                                });
                                            }),
                                    ),
                            ),
                    ),
            )
    }
}

fn render_sender_rule_row(
    idx: usize,
    rule: &SenderRule,
    loc: umuryango_i18n::Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let id_toggle = rule.id.clone();
    let id_remove = rule.id.clone();
    let view_t = cx.entity().clone();
    let view_r = cx.entity().clone();
    let is_custom = rule.provider == SmsProvider::Custom;
    let type_label = match rule.channel {
        WalletChannel::Bank => t(loc, "sms_capture.type_bank"),
        _ => t(loc, "sms_capture.type_mobile_money"),
    };

    div()
        .id(("sms-rule-row", idx))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(6.0))
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text_primary)
                        .child(rule.sender_match.clone()),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child(type_label),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .children(is_custom.then(|| {
                    Button::new(("sms-remove-rule", idx))
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Xs)
                        .theme(theme)
                        .label(t(loc, "sms_capture.remove_sender"))
                        .on_click(move |_, _, cx| {
                            let target = id_remove.clone();
                            view_r.update(cx, |this, cx| {
                                this.remove_sms_sender_rule(&target, cx);
                            });
                        })
                }))
                .child(
                    Switch::new(("sms-rule-switch", idx))
                        .size(SwitchSize::Sm)
                        .checked(rule.enabled)
                        .theme(theme)
                        .on_change(move |checked, _, cx| {
                            let target = id_toggle.clone();
                            let next = *checked;
                            view_t.update(cx, |this, cx| {
                                this.toggle_sms_sender_rule(&target, next, cx);
                            });
                        }),
                ),
        )
}

impl RootView {
    pub fn persist_sms_config(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(ref db_arc) = self.db
            && let Ok(db) = db_arc.lock()
        {
            let repo = SmsCaptureRepository::new(&db);
            let _ = repo.save_config(&self.sms_capture.config);
        }
        sync_sms_config_to_android(&self.sms_capture.config);
    }

    pub fn toggle_sms_capture(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if enabled && !has_sms_permission() && cfg!(target_os = "android") {
            self.sms_capture.show_disclosure = true;
            cx.notify();
            return;
        }
        self.sms_capture.config.enabled = enabled;
        self.persist_sms_config();
        cx.notify();
    }

    pub fn confirm_sms_disclosure(&mut self, cx: &mut Context<Self>) {
        self.sms_capture.show_disclosure = false;
        self.sms_capture.config.enabled = true;
        self.persist_sms_config();
        let _ = request_sms_permission();
        self.sms_capture.has_permission = has_sms_permission();
        cx.notify();
    }

    pub fn toggle_sms_sender_rule(&mut self, rule_id: &str, enabled: bool, cx: &mut Context<Self>) {
        if let Some(rule) = self
            .sms_capture
            .config
            .rules
            .iter_mut()
            .find(|r| r.id == rule_id)
        {
            rule.enabled = enabled;
            self.persist_sms_config();
            cx.notify();
        }
    }

    pub fn add_custom_sms_sender(&mut self, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        let name = self
            .settings_inputs
            .sms_sender_name
            .read(cx)
            .value()
            .trim()
            .to_string();
        if name.is_empty() {
            return;
        }
        let id = format!("custom-{}", name.to_ascii_lowercase().replace(' ', "-"));
        self.sms_capture.config.rules.push(SenderRule {
            id,
            sender_match: name,
            provider: SmsProvider::Custom,
            channel: self.sms_capture.add_sender_channel,
            enabled: true,
            default_wallet_id: None,
        });
        self.settings_inputs
            .sms_sender_name
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.sms_capture.add_sender_open = false;
        self.persist_sms_config();
        cx.notify();
    }

    pub fn remove_sms_sender_rule(&mut self, rule_id: &str, cx: &mut Context<Self>) {
        self.sms_capture
            .config
            .rules
            .retain(|r| r.id != rule_id || r.provider != SmsProvider::Custom);
        self.persist_sms_config();
        cx.notify();
    }

    pub fn add_sms_own_name(&mut self, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        let name = self
            .settings_inputs
            .sms_own_name
            .read(cx)
            .value()
            .trim()
            .to_string();
        if name.is_empty() {
            return;
        }
        if !self
            .sms_capture
            .config
            .own_names
            .iter()
            .any(|n| n.eq_ignore_ascii_case(&name))
        {
            self.sms_capture.config.own_names.push(name);
            self.persist_sms_config();
        }
        self.settings_inputs
            .sms_own_name
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn remove_sms_own_name(&mut self, target: &str, cx: &mut Context<Self>) {
        self.sms_capture
            .config
            .own_names
            .retain(|n| !n.eq_ignore_ascii_case(target));
        self.persist_sms_config();
        cx.notify();
    }
}
