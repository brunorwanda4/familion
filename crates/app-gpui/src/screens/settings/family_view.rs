//! Family settings subpage: edit family metadata, invite members by phone,
//! review join requests, manage roles, and enforce creator protection.

use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, div, px};
use umuryango_core_domain::models::{FamilyRelationship, FamilyRole};
use umuryango_i18n::{t, t_args};

use super::inputs::SettingsScreenInputs;
use crate::RootView;
use crate::common::{
    Avatar, AvatarSize, Badge, Button, ButtonSize, Card, CardContent, CardHeader, CardSize,
    CardTitle, Input, Label, PhoneInput,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::state::{AppState, Screen};
use crate::theme::SemanticTheme;

pub(super) fn render(
    state: &AppState,
    inputs: &SettingsScreenInputs,
    theme: &SemanticTheme,
    mobile: bool,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let busy = state.is_busy;

    if state.families.is_empty() {
        return div()
            .id("settings-family-empty")
            .w_full()
            .child(
                Card::new()
                    .size(CardSize::Sm)
                    .py(px(24.0))
                    .border_1()
                    .border_color(theme.border_subtle)
                    .theme(theme)
                    .child(
                        CardContent::new()
                            .size(CardSize::Sm)
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(12.0))
                            .child(app_icon(
                                AppIcon::FamilyLedger,
                                IconSize::Lg,
                                IconTone::Muted,
                                theme,
                            ))
                            .child(
                                div()
                                    .text_sm()
                                    .text_center()
                                    .text_color(theme.text_muted)
                                    .child(t(loc, "members.no_family_selected")),
                            )
                            .child(
                                Button::new("settings-setup-family-btn")
                                    .label(t(loc, "members.setup_family_btn"))
                                    .theme(theme)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.select_screen(Screen::Onboarding, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element();
    }

    let selected_fam = state
        .settings_family_id
        .and_then(|id| state.families.iter().find(|f| f.id == id))
        .or_else(|| {
            state
                .active_family_id
                .and_then(|id| state.families.iter().find(|f| f.id == id))
        })
        .unwrap_or(&state.families[0]);

    let fam_id = selected_fam.id;
    let is_head = selected_fam.role == FamilyRole::Head;
    let creator_id = selected_fam.created_by;
    let invite_code = selected_fam.invite_code.clone();

    let family_switcher = (state.families.len() > 1).then(|| {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(8.0))
            .children(state.families.iter().map(|fam| {
                let id = fam.id;
                let active = id == fam_id;
                let mut btn = Button::new(format!("settings-fam-tab-{id}"))
                    .size(ButtonSize::Sm)
                    .label(fam.name.clone())
                    .theme(theme)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_settings_family(id, cx);
                    }));
                if !active {
                    btn = btn.outline();
                }
                btn
            }))
    });

    let admin_cards = if is_head {
        let code_banner = invite_code.map(|code| {
            let feedback = t(loc, "members.code_copied");
            let code_for_copy = code.clone();
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .p(px(12.0))
                .rounded(theme.radius_md())
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.border_subtle)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(t(loc, "members.invite_code_label")),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.accent_primary)
                                .child(code),
                        ),
                )
                .child(
                    Button::new("settings-copy-fam-code")
                        .outline()
                        .size(ButtonSize::Sm)
                        .icon_start(AppIcon::Copy)
                        .label(t(loc, "members.copy_code"))
                        .theme(theme)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_to_clipboard(code_for_copy.clone(), feedback.clone(), cx);
                        })),
                )
        });

        let add_member_row = if mobile {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    PhoneInput::new("settings-fam-invite-phone", &inputs.family_invite_phone)
                        .height(px(40.0))
                        .radius(theme.radius_md())
                        .disabled(busy)
                        .theme(theme),
                )
                .child(
                    Button::new("settings-add-member-btn")
                        .w_full()
                        .icon_start(AppIcon::UserPlus)
                        .label(t(loc, "settings.add_member_btn"))
                        .loading(busy)
                        .disabled(busy)
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.invite_family_leader(cx);
                        })),
                )
        } else {
            div()
                .flex()
                .flex_row()
                .items_end()
                .gap(px(10.0))
                .child(
                    div().flex_1().child(
                        PhoneInput::new("settings-fam-invite-phone", &inputs.family_invite_phone)
                            .height(px(40.0))
                            .radius(theme.radius_md())
                            .disabled(busy)
                            .theme(theme),
                    ),
                )
                .child(
                    Button::new("settings-add-member-btn")
                        .icon_start(AppIcon::UserPlus)
                        .label(t(loc, "settings.add_member_btn"))
                        .loading(busy)
                        .disabled(busy)
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.invite_family_leader(cx);
                        })),
                )
        };

        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    Card::new()
                        .size(CardSize::Sm)
                        .gap(px(12.0))
                        .py(px(16.0))
                        .border_1()
                        .border_color(theme.border_subtle)
                        .theme(theme)
                        .child(
                            CardHeader::new().size(CardSize::Sm).theme(theme).child(
                                CardTitle::new(t(loc, "settings.family_details"))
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
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(
                                            Label::new(t(loc, "onboarding.family_name"))
                                                .theme(theme),
                                        )
                                        .child(
                                            Input::new(&inputs.family_name)
                                                .id("settings-fam-name-input")
                                                .disabled(busy)
                                                .theme(theme),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(
                                            Label::new(t(loc, "common.description")).theme(theme),
                                        )
                                        .child(
                                            Input::new(&inputs.family_desc)
                                                .id("settings-fam-desc-input")
                                                .disabled(busy)
                                                .theme(theme),
                                        ),
                                )
                                .children(code_banner)
                                .child(
                                    Button::new("settings-save-family-btn")
                                        .w_full()
                                        .icon_start(AppIcon::Check)
                                        .label(t(loc, "settings.save_family"))
                                        .loading(busy)
                                        .disabled(busy)
                                        .theme(theme)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.save_family_settings(cx);
                                        })),
                                ),
                        ),
                )
                .child(
                    Card::new()
                        .size(CardSize::Sm)
                        .gap(px(10.0))
                        .py(px(16.0))
                        .border_1()
                        .border_color(theme.border_subtle)
                        .theme(theme)
                        .child(
                            CardHeader::new().size(CardSize::Sm).theme(theme).child(
                                CardTitle::new(t(loc, "settings.add_member_title"))
                                    .text_base()
                                    .theme(theme),
                            ),
                        )
                        .child(
                            CardContent::new()
                                .size(CardSize::Sm)
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_muted)
                                        .child(t(loc, "settings.add_member_hint")),
                                )
                                .child(add_member_row),
                        ),
                ),
        )
    } else {
        Some(
            div().child(
                Card::new()
                    .size(CardSize::Sm)
                    .py(px(16.0))
                    .border_1()
                    .border_color(theme.border_subtle)
                    .theme(theme)
                    .child(
                        CardContent::new()
                            .size(CardSize::Sm)
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_primary)
                                    .child(selected_fam.name.clone()),
                            )
                            .children(
                                selected_fam
                                    .description
                                    .clone()
                                    .map(|d| div().text_xs().text_color(theme.text_muted).child(d)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(t(loc, "settings.family_admin_only_hint")),
                            ),
                    ),
            ),
        )
    };

    let join_requests_card = (!state.settings_family_join_requests.is_empty()).then(|| {
        Card::new()
            .size(CardSize::Sm)
            .gap(px(12.0))
            .py(px(16.0))
            .border_1()
            .border_color(theme.primary.opacity(0.45))
            .theme(theme)
            .child(
                CardHeader::new().size(CardSize::Sm).theme(theme).child(
                    CardTitle::new(format!(
                        "{} ({})",
                        t(loc, "members.join_requests_title"),
                        state.settings_family_join_requests.len()
                    ))
                    .text_base()
                    .theme(theme),
                ),
            )
            .child(
                CardContent::new()
                    .size(CardSize::Sm)
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(state.settings_family_join_requests.iter().map(|req| {
                        let req_id = req.id;
                        let role_label = req
                            .relationship_role
                            .as_deref()
                            .filter(|s| !s.trim().is_empty())
                            .map(|raw| {
                                FamilyRelationship::from_slug(raw)
                                    .map(|r| t(loc, r.i18n_key()))
                                    .unwrap_or_else(|| raw.to_string())
                            })
                            .unwrap_or_else(|| t(loc, FamilyRelationship::Other.i18n_key()));

                        let actions = if is_head {
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .flex_shrink_0()
                                .child(
                                    Button::new(format!("settings-accept-req-{req_id}"))
                                        .size(ButtonSize::Xs)
                                        .icon_start(AppIcon::Check)
                                        .label(t(loc, "members.accept_request_btn"))
                                        .bg(theme.income_color)
                                        .disabled(busy)
                                        .theme(theme)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_accept_join_request(fam_id, req_id, cx);
                                        })),
                                )
                                .child(
                                    Button::new(format!("settings-decline-req-{req_id}"))
                                        .destructive()
                                        .size(ButtonSize::Xs)
                                        .icon_start(AppIcon::Close)
                                        .label(t(loc, "members.decline_request_btn"))
                                        .disabled(busy)
                                        .theme(theme)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.handle_decline_join_request(fam_id, req_id, cx);
                                        })),
                                )
                                .into_any_element()
                        } else {
                            Badge::new(t(loc, "members.pending_approval_badge"))
                                .secondary()
                                .theme(theme)
                                .into_any_element()
                        };

                        div()
                            .id(format!("settings-join-req-row-{req_id}"))
                            .w_full()
                            .p(px(12.0))
                            .rounded(theme.radius_lg())
                            .bg(theme.bg_canvas)
                            .border_1()
                            .border_color(theme.border_subtle.opacity(0.65))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(10.0))
                                            .min_w_0()
                                            .flex_1()
                                            .child(Avatar::from_profile(
                                                &req.full_name,
                                                req.avatar_url.as_deref(),
                                                AvatarSize::Default,
                                                theme,
                                            ))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .min_w_0()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme.text_primary)
                                                            .truncate()
                                                            .child(req.full_name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme.text_muted)
                                                            .truncate()
                                                            .child(req.phone.clone()),
                                                    ),
                                            ),
                                    )
                                    .child(Badge::new(role_label).secondary().theme(theme)),
                            )
                            .child(div().flex().justify_end().child(actions))
                    })),
            )
    });

    let members_count = state.settings_family_members.len();
    let members_card = Card::new()
        .size(CardSize::Sm)
        .gap(px(12.0))
        .py(px(16.0))
        .border_1()
        .border_color(theme.border_subtle)
        .theme(theme)
        .child(
            CardHeader::new().size(CardSize::Sm).theme(theme).child(
                CardTitle::new(t_args(
                    loc,
                    "dashboard.members_count_title",
                    &[("count", &members_count.to_string())],
                ))
                .text_base()
                .theme(theme),
            ),
        )
        .child(
            CardContent::new()
                .size(CardSize::Sm)
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(if state.settings_family_members.is_empty() {
                    vec![
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(t(loc, "members.no_members"))
                            .into_any_element(),
                    ]
                } else {
                    state
                        .settings_family_members
                        .iter()
                        .map(|member| {
                            let member_id = member.id;
                            let is_creator = creator_id == Some(member.user_id);
                            let role_short = match member.role {
                                FamilyRole::Head => t(loc, "members.role_head_short"),
                                FamilyRole::Custodian => t(loc, "members.role_custodian_short"),
                                FamilyRole::Member => t(loc, "members.role_member_short"),
                            };
                            let action_controls = if is_head && !is_creator {
                                let role_buttons = [
                                    (FamilyRole::Head, "members.role_head_short"),
                                    (FamilyRole::Custodian, "members.role_custodian_short"),
                                    (FamilyRole::Member, "members.role_member_short"),
                                ]
                                .into_iter()
                                .map(|(r, r_key)| {
                                    let selected = member.role == r;
                                    let mut btn = Button::new(format!(
                                        "settings-role-{member_id}-{}",
                                        r.as_str()
                                    ))
                                    .size(ButtonSize::Xs)
                                    .label(t(loc, r_key))
                                    .disabled(busy || selected)
                                    .theme(theme)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.update_settings_member_role(fam_id, member_id, r, cx);
                                    }));
                                    if !selected {
                                        btn = btn.outline();
                                    }
                                    btn
                                });
                                Some(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(6.0))
                                        .pt(px(4.0))
                                        .children(role_buttons)
                                        .child(
                                            Button::new(format!(
                                                "settings-remove-member-{member_id}"
                                            ))
                                            .destructive()
                                            .size(ButtonSize::Xs)
                                            .icon_start(AppIcon::UserRemove)
                                            .label(t(loc, "settings.remove_member"))
                                            .disabled(busy)
                                            .theme(theme)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.remove_settings_member(fam_id, member_id, cx);
                                            })),
                                        ),
                                )
                            } else {
                                None
                            };

                            div()
                                .id(format!("settings-member-row-{member_id}"))
                                .w_full()
                                .p(px(12.0))
                                .rounded(theme.radius_lg())
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_subtle.opacity(0.65))
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(10.0))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(10.0))
                                                .min_w_0()
                                                .flex_1()
                                                .child(Avatar::from_profile(
                                                    &member.full_name,
                                                    member.avatar_url.as_deref(),
                                                    AvatarSize::Default,
                                                    theme,
                                                ))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .min_w_0()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(theme.text_primary)
                                                                .truncate()
                                                                .child(member.full_name.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(theme.text_muted)
                                                                .truncate()
                                                                .child(member.phone.clone()),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(6.0))
                                                .flex_shrink_0()
                                                .children(is_creator.then(|| {
                                                    Badge::new(t(loc, "settings.creator_badge"))
                                                        .icon_start(AppIcon::Shield)
                                                        .theme(theme)
                                                }))
                                                .child(
                                                    Badge::new(role_short).secondary().theme(theme),
                                                ),
                                        ),
                                )
                                .children(action_controls)
                                .into_any_element()
                        })
                        .collect()
                }),
        );

    div()
        .id("settings-family-view")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .children(family_switcher)
        .children(admin_cards)
        .children(join_requests_card)
        .child(members_card)
        .into_any_element()
}
