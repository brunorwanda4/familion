use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use umuryango_core_domain::models::FamilyRole;
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::RootView;
use crate::common::{Avatar, AvatarSize, Button, ButtonSize, ButtonVariant, PresetRadius};
use crate::components::icon::AppIcon;
use crate::state::Screen;
use crate::theme::SemanticTheme;

/// Single active family member item rendered when Family scope is active.
#[derive(Debug, Clone)]
pub struct MemberNetworkItem {
    pub member_id: Uuid,
    pub name: String,
    pub phone: String,
    pub avatar_url: Option<String>,
    pub role: FamilyRole,
    pub role_short_label: String,
    pub relationship_label: Option<String>,
    pub next_role: FamilyRole,
    pub is_you: bool,
}

/// Pending invitation rendered inside Personal `Families` card.
#[derive(Debug, Clone)]
pub struct PendingInviteItem {
    pub invite_id: Uuid,
    pub family_name: String,
    pub subtitle: String,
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
    },
    Families {
        pending_invites: Vec<PendingInviteItem>,
        families: Vec<FamilyNetworkItem>,
    },
}

/// Bottom scope card: `{N} Members` on Family Dashboard, `Families` on Personal Dashboard.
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
            } => render_members_card(
                id,
                *total_active_count,
                *viewer_is_head,
                members,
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
}

#[allow(clippy::too_many_arguments)]
fn render_members_card(
    id: &'static str,
    total_active_count: usize,
    viewer_is_head: bool,
    members: &[MemberNetworkItem],
    locale: Locale,
    pad: f32,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let title = t(locale, "dashboard.members_count_title")
        .replace("{count}", &total_active_count.to_string());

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
        .gap(px(12.0))
        .child(
            div()
                .w_full()
                .truncate()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(theme.text_primary)
                .child(title),
        );

    if members.is_empty() {
        root = root.child(
            div()
                .w_full()
                .py(px(16.0))
                .text_xs()
                .text_color(theme.text_muted)
                .child(t(locale, "members.no_members")),
        );
    } else {
        root = root.child(div().w_full().flex().flex_col().gap(px(8.0)).children(
            members.iter().map(|m| {
                let role_color = match m.role {
                    FamilyRole::Head => theme.income_color,
                    FamilyRole::Custodian => theme.primary_hover,
                    FamilyRole::Member => theme.text_muted,
                };
                let can_cycle = viewer_is_head && !m.is_you;
                let member_id = m.member_id;
                let next_role = m.next_role;

                let mut role_pill = div()
                    .id(format!("dash-member-role-{member_id}"))
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(PresetRadius::MD)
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
                            this.handle_update_member_role(member_id, next_role, cx);
                        }));
                }

                let rel_badge = m.relationship_label.as_ref().map(|rel| {
                    div()
                        .px(px(9.0))
                        .py(px(4.0))
                        .rounded(PresetRadius::MD)
                        .bg(theme.primary_deep.opacity(0.55))
                        .border_1()
                        .border_color(theme.primary.opacity(0.45))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(rel.clone())
                });

                div()
                    .w_full()
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(PresetRadius::LG)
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
                                            .truncate()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.text_primary)
                                            .child(m.name.clone()),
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
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .children(rel_badge)
                            .child(role_pill),
                    )
            }),
        ));
    }

    root.child(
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
        .rounded(PresetRadius::XL)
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
                            this.select_screen(Screen::Onboarding, cx);
                        })),
                ),
        );
    }

    let join_label = t(locale, "dashboard.join_btn");
    let open_label = t(locale, "dashboard.open_btn");

    let mut rows = div().w_full().flex().flex_col().gap(px(8.0));

    for inv in pending_invites {
        let inv_id = inv.invite_id;
        rows = rows.child(
            div()
                .w_full()
                .px(px(14.0))
                .py(px(12.0))
                .rounded(PresetRadius::LG)
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.primary.opacity(0.45))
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
                        .id(format!("dash-join-inv-{inv_id}"))
                        .flex_shrink_0()
                        .px(px(16.0))
                        .py(px(7.0))
                        .rounded(PresetRadius::MD)
                        .bg(theme.primary)
                        .cursor_pointer()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(gpui_kit::white())
                        .hover(|s| s.bg(theme.primary_hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.handle_accept_invite(inv_id, cx);
                        }))
                        .child(join_label.clone()),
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
                .rounded(PresetRadius::LG)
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
                        .rounded(PresetRadius::MD)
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
