use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use umuryango_core_domain::models::{
    FamilyJoinRequestView, FamilyMemberView, FamilyRelationship, FamilyRole,
};
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::RootView;
use crate::common::{
    Avatar, AvatarSize, Badge, Button, ButtonGroup, ButtonGroupText, ButtonSize, ButtonVariant,
    Select, SelectItem,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::state::Screen;
use crate::theme::SemanticTheme;

/// Canonical short label (`Head`, `Custodian`, `Member`) used in compact role pills.
pub fn short_role_label(locale: Locale, role: FamilyRole) -> String {
    match role {
        FamilyRole::Head => t(locale, "members.role_head_short"),
        FamilyRole::Custodian => t(locale, "members.role_custodian_short"),
        FamilyRole::Member => t(locale, "members.role_member_short"),
    }
}

/// Single active family member item rendered when Family scope is active.
#[derive(Debug, Clone)]
pub struct MemberNetworkItem {
    pub member_id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub phone: String,
    pub avatar_url: Option<String>,
    pub role: FamilyRole,
    pub role_short_label: String,
    pub relationship_label: Option<String>,
    pub next_role: FamilyRole,
    pub is_you: bool,
}

impl MemberNetworkItem {
    pub fn from_member(m: &FamilyMemberView, viewer_user_id: Uuid, locale: Locale) -> Self {
        let name = m
            .display_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&m.full_name)
            .to_string();
        let next_role = match m.role {
            FamilyRole::Member => FamilyRole::Custodian,
            FamilyRole::Custodian => FamilyRole::Head,
            FamilyRole::Head => FamilyRole::Member,
        };
        let relationship_label = m
            .relationship_role
            .as_deref()
            .and_then(FamilyRelationship::from_slug)
            .map(|rel| t(locale, rel.i18n_key()));

        Self {
            member_id: m.id,
            user_id: m.user_id,
            name,
            phone: m.phone.clone(),
            avatar_url: m.avatar_url.clone(),
            role: m.role,
            role_short_label: short_role_label(locale, m.role),
            relationship_label,
            next_role,
            is_you: m.user_id == viewer_user_id,
        }
    }
}

/// Pending code-based join request rendered inside Family `Members` card.
#[derive(Debug, Clone)]
pub struct JoinRequestNetworkItem {
    pub request_id: Uuid,
    pub family_id: Uuid,
    pub full_name: String,
    pub phone: String,
    pub avatar_url: Option<String>,
    pub relationship_label: String,
}

impl JoinRequestNetworkItem {
    pub fn from_request(r: &FamilyJoinRequestView, locale: Locale) -> Self {
        let relationship_label = r
            .relationship_role
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|raw| {
                FamilyRelationship::from_slug(raw)
                    .map(|rel| t(locale, rel.i18n_key()))
                    .unwrap_or_else(|| raw.to_string())
            })
            .unwrap_or_else(|| t(locale, FamilyRelationship::Other.i18n_key()));

        Self {
            request_id: r.id,
            family_id: r.family_id,
            full_name: r.full_name.clone(),
            phone: r.phone.clone(),
            avatar_url: r.avatar_url.clone(),
            relationship_label,
        }
    }
}

/// Pending invitation rendered inside Personal `Families` card.
#[derive(Debug, Clone)]
pub struct PendingInviteItem {
    pub invite_id: Uuid,
    pub family_name: String,
    pub subtitle: String,
    pub allowed_roles: Vec<(&'static str, String)>,
    pub gender_scope_key: &'static str,
    pub selected_role_slug: Option<String>,
}

/// Joined family rendered inside Personal `Families` card.
#[derive(Debug, Clone)]
pub struct FamilyNetworkItem {
    pub family_id: Uuid,
    pub family_name: String,
    pub role_subtitle: String,
}

/// Scope-switched payload for [`ScopeNetworkCard`].
#[derive(Debug, Clone)]
pub enum ScopeNetworkData {
    Members {
        total_active_count: usize,
        viewer_is_head: bool,
        members: Vec<MemberNetworkItem>,
        pending_requests: Vec<JoinRequestNetworkItem>,
    },
    Families {
        pending_invites: Vec<PendingInviteItem>,
        families: Vec<FamilyNetworkItem>,
    },
}

/// Bottom scope card: `{N} Members` on Family Dashboard, `Families` on Personal Dashboard,
/// and the shared full-directory card on `MembersScreen`.
pub struct ScopeNetworkCard;

impl ScopeNetworkCard {
    pub fn render(
        id: &'static str,
        data: &ScopeNetworkData,
        locale: Locale,
        is_mobile: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let pad = if is_mobile { 16.0 } else { 20.0 };

        match data {
            ScopeNetworkData::Members {
                total_active_count,
                viewer_is_head,
                members,
                pending_requests,
            } => render_members_card(
                id,
                *total_active_count,
                *viewer_is_head,
                members,
                pending_requests,
                None,
                true,
                true,
                false,
                locale,
                pad,
                theme,
                cx,
            )
            .into_any_element(),
            ScopeNetworkData::Families {
                pending_invites,
                families,
            } => render_families_card(id, pending_invites, families, locale, pad, theme, cx)
                .into_any_element(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_members_directory(
        id: &'static str,
        total_active_count: usize,
        viewer_is_head: bool,
        members: &[MemberNetworkItem],
        pending_requests: &[JoinRequestNetworkItem],
        invite_code: Option<&str>,
        is_busy: bool,
        locale: Locale,
        is_mobile: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let pad = if is_mobile { 14.0 } else { 20.0 };
        render_members_card(
            id,
            total_active_count,
            viewer_is_head,
            members,
            pending_requests,
            invite_code,
            false,
            false,
            is_busy,
            locale,
            pad,
            theme,
            cx,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn render_members_card(
    id: &'static str,
    total_active_count: usize,
    viewer_is_head: bool,
    members: &[MemberNetworkItem],
    pending_requests: &[JoinRequestNetworkItem],
    invite_code: Option<&str>,
    show_view_all: bool,
    fill_height: bool,
    is_busy: bool,
    locale: Locale,
    pad: f32,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let title = t(locale, "dashboard.members_count_title")
        .replace("{count}", &total_active_count.to_string());
    let copy_code_msg = t(locale, "members.code_copied");

    let mut header = div()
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
                .truncate()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(theme.text_primary)
                .child(title),
        );

    if let Some(code) = invite_code {
        let code_for_copy = code.to_string();
        header = header.child(
            ButtonGroup::horizontal()
                .child(
                    ButtonGroupText::new(format!("{}: {}", t(locale, "members.invite_code"), code))
                        .outlined(true)
                        .bg(theme.bg_canvas)
                        .text_color(theme.accent_primary)
                        .theme(theme),
                )
                .child(
                    Button::new(format!("{id}-copy-code-btn"))
                        .size(ButtonSize::Xs)
                        .icon_start(AppIcon::Copy)
                        .label(t(locale, "common.copy"))
                        .theme(theme)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_to_clipboard(
                                code_for_copy.clone(),
                                copy_code_msg.clone(),
                                cx,
                            );
                        })),
                ),
        );
    }

    let mut root = div()
        .id(id)
        .w_full()
        .when(fill_height, |d| d.h_full())
        .p(px(pad))
        .rounded(theme.radius_xl())
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(12.0))
        .child(header);

    if members.is_empty() && pending_requests.is_empty() {
        root = root.child(
            div()
                .w_full()
                .py(px(16.0))
                .text_xs()
                .text_color(theme.text_muted)
                .child(t(locale, "members.no_members")),
        );
    } else {
        let mut stack = div().w_full().flex().flex_col().gap(px(8.0));

        if !pending_requests.is_empty() {
            stack = stack.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.primary_hover)
                            .child(t(locale, "members.join_requests_title")),
                    )
                    .child(
                        Badge::new(pending_requests.len().to_string())
                            .outline()
                            .theme(theme),
                    ),
            );

            for req in pending_requests {
                stack = stack.child(render_join_request_item(
                    id,
                    req,
                    viewer_is_head,
                    is_busy,
                    locale,
                    theme,
                    cx,
                ));
            }
        }

        stack = stack.children(
            members
                .iter()
                .map(|m| render_member_item(id, m, viewer_is_head, is_busy, locale, theme, cx)),
        );

        root = root.child(stack);
    }

    root.when(show_view_all, |d| {
        d.child(
            div()
                .id(format!("{id}-view-all"))
                .w_full()
                .pt(px(8.0))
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
                .on_click(cx.listener(|this, _, _, cx| {
                    this.select_screen(Screen::Members, cx);
                }))
                .child(t(locale, "dashboard.view_all")),
        )
    })
}

fn render_join_request_item(
    parent_id: &str,
    req: &JoinRequestNetworkItem,
    viewer_is_head: bool,
    is_busy: bool,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let req_id = req.request_id;
    let fam_id = req.family_id;
    let actions = if viewer_is_head {
        div()
            .flex_shrink_0()
            .ml_auto()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .child(
                Button::new(format!("{parent_id}-accept-req-{req_id}"))
                    .size(ButtonSize::Xs)
                    .icon_start(AppIcon::Check)
                    .label(t(locale, "members.accept_request_btn"))
                    .bg(theme.income_color)
                    .disabled(is_busy)
                    .theme(theme)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_accept_join_request(fam_id, req_id, cx);
                    })),
            )
            .child(
                Button::new(format!("{parent_id}-decline-req-{req_id}"))
                    .destructive()
                    .size(ButtonSize::Xs)
                    .icon_start(AppIcon::Close)
                    .label(t(locale, "members.decline_request_btn"))
                    .disabled(is_busy)
                    .theme(theme)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_decline_join_request(fam_id, req_id, cx);
                    })),
            )
            .into_any_element()
    } else {
        div()
            .flex_shrink_0()
            .ml_auto()
            .child(
                Badge::new(t(locale, "members.pending_approval_badge"))
                    .secondary()
                    .theme(theme),
            )
            .into_any_element()
    };

    div()
        .id(format!("{parent_id}-join-req-row-{req_id}"))
        .w_full()
        .px(px(12.0))
        .py(px(10.0))
        .rounded(theme.radius_lg())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.primary.opacity(0.45))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex_1()
                .min_w(px(160.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(Avatar::from_profile(
                    &req.full_name,
                    req.avatar_url.as_deref(),
                    AvatarSize::Default,
                    theme,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .min_w_0()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .child(req.full_name.clone()),
                                )
                                .child(
                                    Badge::new(req.relationship_label.clone())
                                        .secondary()
                                        .theme(theme),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(theme.text_muted)
                                .child(req.phone.clone()),
                        ),
                ),
        )
        .child(actions)
}

fn render_member_item(
    parent_id: &str,
    m: &MemberNetworkItem,
    viewer_is_head: bool,
    is_busy: bool,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let role_color = match m.role {
        FamilyRole::Head => theme.income_color,
        FamilyRole::Custodian => theme.primary_hover,
        FamilyRole::Member => theme.text_muted,
    };
    let can_cycle = viewer_is_head && !m.is_you && !is_busy;
    let member_id = m.member_id;
    let user_id = m.user_id;
    let next_role = m.next_role;

    let mut role_pill = div()
        .id(format!("{parent_id}-member-role-{member_id}"))
        .px(px(10.0))
        .py(px(4.0))
        .rounded(theme.radius_md())
        .bg(role_color.opacity(0.16))
        .border_1()
        .border_color(role_color.opacity(0.45))
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(role_color)
        .child(m.role_short_label.clone());

    if can_cycle {
        role_pill = role_pill
            .cursor_pointer()
            .hover(|s| s.bg(role_color.opacity(0.28)))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.handle_update_member_role(member_id, next_role, cx);
            }));
    }

    let rel_badge = m.relationship_label.as_ref().map(|rel| {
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

    div()
        .id(format!("{parent_id}-member-row-{member_id}"))
        .w_full()
        .px(px(12.0))
        .py(px(10.0))
        .rounded(theme.radius_lg())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle.opacity(0.85))
        .cursor_pointer()
        .hover(|s| {
            s.bg(theme.bg_surface.opacity(0.92))
                .border_color(theme.primary.opacity(0.45))
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.open_member_detail(user_id, cx);
        }))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex_1()
                .min_w(px(160.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(Avatar::from_profile(
                    &m.name,
                    m.avatar_url.as_deref(),
                    AvatarSize::Lg,
                    theme,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .child(m.name.clone()),
                                )
                                .when(m.is_you, |d| {
                                    d.child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.text_muted)
                                            .child(t(locale, "common.you_badge")),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(theme.text_muted)
                                .child(m.phone.clone()),
                        ),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .ml_auto()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .children(rel_badge)
                .child(role_pill)
                .child(app_icon(
                    AppIcon::ChevronRight,
                    IconSize::Xs,
                    IconTone::Muted,
                    theme,
                )),
        )
}

fn render_families_card(
    id: &'static str,
    pending_invites: &[PendingInviteItem],
    families: &[FamilyNetworkItem],
    locale: Locale,
    pad: f32,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let mut root = div()
        .id(id)
        .w_full()
        .h_full()
        .p(px(pad))
        .rounded(theme.radius_xl())
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .w_full()
                .truncate()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(theme.text_primary)
                .child(t(locale, "dashboard.families_title")),
        );

    if pending_invites.is_empty() && families.is_empty() {
        return root.child(
            div()
                .w_full()
                .py(px(16.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(t(locale, "dashboard.no_families_yet")),
                )
                .child(
                    Button::new(format!("{id}-setup-family"))
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Xs)
                        .icon_start(AppIcon::Add)
                        .label(t(locale, "members.setup_family_btn"))
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_family_settings(cx);
                        })),
                ),
        );
    }

    let join_label = t(locale, "dashboard.join_btn");
    let open_label = t(locale, "dashboard.open_btn");
    let select_role_ph = t(locale, "onboarding.select_role_placeholder");

    let mut rows = div().w_full().flex().flex_col().gap(px(8.0));

    for inv in pending_invites {
        let inv_id = inv.invite_id;
        let gender_scope_key = inv.gender_scope_key;
        let role_items: Vec<SelectItem> = inv
            .allowed_roles
            .iter()
            .map(|(slug, label)| {
                SelectItem::new(
                    ElementId::Name(
                        format!("dash-invite-role-{inv_id}-{gender_scope_key}-{slug}").into(),
                    ),
                    *slug,
                    label.clone(),
                )
            })
            .collect();

        let role_select = Select::new(ElementId::Name(
            format!("dash-invite-role-select-{inv_id}-{gender_scope_key}").into(),
        ))
        .flex_1()
        .min_w_0()
        .outlined(true)
        .radius(theme.radius_md())
        .height_px(32.0)
        .trigger_bg(theme.bg_surface)
        .border_color(theme.border_subtle)
        .focus_border_color(theme.primary_hover)
        .max_content_height(200.0)
        .placeholder(select_role_ph.clone())
        .theme(theme)
        .items(role_items)
        .value(inv.selected_role_slug.as_deref().unwrap_or(""))
        .on_value_change(cx.listener(move |this, val: &SharedString, _, cx| {
            let current_allowed = FamilyRelationship::for_gender(&this.state.user_gender);
            if let Some(rel) =
                FamilyRelationship::from_slug(val.as_ref()).filter(|r| current_allowed.contains(r))
            {
                this.set_onboarding_invite_role(inv_id, rel, cx);
            }
        }));

        rows = rows.child(
            div()
                .w_full()
                .px(px(14.0))
                .py(px(12.0))
                .rounded(theme.radius_lg())
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.primary.opacity(0.45))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .child(inv.family_name.clone()),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(theme.text_muted)
                                .child(inv.subtitle.clone()),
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
                            Button::new(format!("dash-join-inv-{inv_id}"))
                                .size(ButtonSize::Sm)
                                .label(join_label.clone())
                                .theme(theme)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.handle_accept_invite(inv_id, cx);
                                })),
                        ),
                ),
        );
    }

    for fam in families {
        let fid = fam.family_id;
        rows = rows.child(
            div()
                .w_full()
                .px(px(14.0))
                .py(px(12.0))
                .rounded(theme.radius_lg())
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.border_subtle.opacity(0.85))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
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
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .child(fam.family_name.clone()),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(theme.text_muted)
                                .child(fam.role_subtitle.clone()),
                        ),
                )
                .child(
                    div()
                        .id(format!("dash-open-fam-{fid}"))
                        .flex_shrink_0()
                        .px(px(16.0))
                        .py(px(7.0))
                        .rounded(theme.radius_md())
                        .bg(theme.text_primary)
                        .cursor_pointer()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.bg_canvas)
                        .hover(|s| s.opacity(0.88))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.switch_to_family_by_id(fid, cx);
                        }))
                        .child(open_label.clone()),
                ),
        );
    }

    root = root.child(rows);
    root
}
