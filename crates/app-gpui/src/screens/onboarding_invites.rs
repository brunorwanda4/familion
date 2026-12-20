//! Pending family invitations (with gender-filtered kinship role selection)
//! and outgoing join requests displayed during Onboarding and Family Settings.

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ElementId, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, px,
};
use umuryango_core_domain::models::FamilyRelationship;
use umuryango_i18n::{Translator, terms};

use super::auth_views::{CONTROL_RADIUS_PX, field_bg_color, field_border_color};
use crate::RootView;
use crate::common::{
    Alert, AlertTitle, Badge, Button, ButtonSize, Item, ItemContent, ItemSize, Select, SelectItem,
};
use crate::components::icon::AppIcon;
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub(in crate::screens) fn render_pending_invites(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let locale = state.locale;
    let allowed_roles = FamilyRelationship::for_gender(&state.user_gender);
    let gender_scope_key = FamilyRelationship::gender_scope_key(&state.user_gender);

    Alert::new()
        .icon(AppIcon::FamilyLedger)
        .bg(theme.accent_primary.opacity(0.08))
        .border_color(theme.accent_primary.opacity(0.4))
        .theme(theme)
        .child(
            AlertTitle::new(Translator::t(
                locale,
                terms::PENDING_FAMILY_INVITES,
                None,
            ))
            .text_color(theme.accent_primary),
        )
        .child(
            div().flex().flex_col().gap(px(8.0)).mt(px(4.0)).children(
                state
                    .pending_invites
                    .iter()
                    .enumerate()
                    .map(|(idx, invite)| {
                        let invite_id = invite.id;
                        let family_name = invite.family_name.clone();
                        let invited_by = umuryango_i18n::t_args(
                            locale,
                            "onboarding.invited_by",
                            &[("name", &invite.invited_by_name)],
                        );
                        let selected_role = state
                            .onboarding_invite_roles
                            .get(&invite_id)
                            .copied()
                            .filter(|rel| allowed_roles.contains(rel));

                        let role_items: Vec<SelectItem> = allowed_roles
                            .iter()
                            .map(|rel| {
                                SelectItem::new(
                                    ElementId::Name(
                                        format!(
                                            "onboarding-invite-role-{invite_id}-{gender_scope_key}-{}",
                                            rel.slug()
                                        )
                                        .into(),
                                    ),
                                    rel.slug(),
                                    umuryango_i18n::t(locale, rel.i18n_key()),
                                )
                            })
                            .collect();

                        let role_select = Select::new(ElementId::Name(
                            format!(
                                "onboarding-invite-role-select-{invite_id}-{gender_scope_key}"
                            )
                            .into(),
                        ))
                        .flex_1()
                        .min_w_0()
                        .outlined(true)
                        .radius(px(CONTROL_RADIUS_PX))
                        .height_px(36.0)
                        .trigger_bg(field_bg_color(theme))
                        .border_color(field_border_color(theme, false))
                        .focus_border_color(theme.primary_hover)
                        .max_content_height(200.0)
                        .disabled(state.is_busy)
                        .placeholder(umuryango_i18n::t(
                            locale,
                            "onboarding.select_role_placeholder",
                        ))
                        .theme(theme)
                        .items(role_items)
                        .value(selected_role.map(FamilyRelationship::slug).unwrap_or(""))
                        .on_value_change(cx.listener(
                            move |this, val: &SharedString, _, cx| {
                                let current_allowed =
                                    FamilyRelationship::for_gender(&this.state.user_gender);
                                if let Some(rel) = FamilyRelationship::from_slug(val.as_ref())
                                    .filter(|r| current_allowed.contains(r))
                                {
                                    this.set_onboarding_invite_role(invite_id, rel, cx);
                                }
                            },
                        ));

                        div()
                            .id(format!("invite-{idx}"))
                            .w_full()
                            .p(px(10.0))
                            .rounded(theme.radius_md())
                            .bg(theme.bg_surface)
                            .border_1()
                            .border_color(theme.border_subtle)
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.text_primary)
                                            .child(umuryango_i18n::t_args(
                                                locale,
                                                "onboarding.you_were_added_to",
                                                &[("family_name", &family_name)],
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.text_muted)
                                            .child(invited_by),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(role_select)
                                    .child(
                                        Button::new(format!("accept-invite-btn-{idx}"))
                                            .size(ButtonSize::Sm)
                                            .label(Translator::t(locale, terms::JOIN_BTN, None))
                                            .bg(theme.income_color)
                                            .disabled(state.is_busy)
                                            .loading(state.is_busy)
                                            .theme(theme)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.handle_accept_invite(invite_id, cx);
                                            })),
                                    ),
                            )
                    }),
            ),
        )
}

pub(in crate::screens) fn render_my_join_requests(
    state: &AppState,
    theme: &SemanticTheme,
) -> impl IntoElement {
    let locale = state.locale;

    Alert::new()
        .icon(AppIcon::SyncPending)
        .bg(theme.bg_surface)
        .border_color(theme.border_subtle)
        .theme(theme)
        .child(
            AlertTitle::new(umuryango_i18n::t(
                locale,
                "onboarding.pending_requests_title",
            ))
            .text_color(theme.text_primary),
        )
        .child(div().flex().flex_col().gap(px(8.0)).mt(px(4.0)).children(
            state.my_join_requests.iter().enumerate().map(|(idx, req)| {
                let role_label = req
                    .relationship_role
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|raw| {
                        FamilyRelationship::from_slug(raw)
                            .map(|r| umuryango_i18n::t(locale, r.i18n_key()))
                            .unwrap_or_else(|| raw.to_string())
                    })
                    .unwrap_or_else(|| {
                        umuryango_i18n::t(locale, FamilyRelationship::Other.i18n_key())
                    });
                let status_text = umuryango_i18n::t_args(
                    locale,
                    "onboarding.waiting_approval_status",
                    &[("role", &role_label)],
                );

                Item::new()
                    .id(format!("my-join-req-{idx}"))
                    .outline()
                    .size(ItemSize::Xs)
                    .bg(theme.bg_canvas)
                    .theme(theme)
                    .child(
                        ItemContent::new()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_primary)
                                    .child(req.family_name.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(status_text),
                            ),
                    )
                    .child(
                        Badge::new(umuryango_i18n::t(locale, "members.pending_approval_badge"))
                            .secondary()
                            .theme(theme),
                    )
            }),
        ))
}
