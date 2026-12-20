pub mod actions;
pub mod detail_metrics;
mod detail_sections;
pub mod detail_view;

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ElementId, FontWeight, IntoElement, ParentElement, Styled, Window, div, px,
};
use umuryango_core_domain::models::FamilyRole;
use umuryango_i18n::{Translator, t, terms};

use self::detail_view::MemberDetailView;
use crate::RootView;
use crate::common::{
    Button, ButtonGroup, ButtonGroupText, ButtonSize, Empty, EmptyContent, EmptyDescription,
    EmptyHeader, EmptyMedia,
};
use crate::components::dashboard::{JoinRequestNetworkItem, MemberNetworkItem, ScopeNetworkCard};
use crate::components::icon::AppIcon;
use crate::hooks::use_mobile::is_mobile;
use crate::state::{ActiveModal, AppState};
use crate::theme::SemanticTheme;

pub struct MembersScreen;

impl MembersScreen {
    pub const fn show_page_header(mobile: bool) -> bool {
        !mobile
    }

    pub fn build_directory_items(
        state: &AppState,
    ) -> (Vec<MemberNetworkItem>, Vec<JoinRequestNetworkItem>) {
        let members = state
            .family_members
            .iter()
            .filter(|m| m.is_active)
            .map(|m| MemberNetworkItem::from_member(m, state.user_id, state.locale))
            .collect();
        let requests = state
            .family_join_requests
            .iter()
            .map(|req| JoinRequestNetworkItem::from_request(req, state.locale))
            .collect();
        (members, requests)
    }

    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        theme: &SemanticTheme,
        window: &Window,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        if let Some(member_uid) = state.selected_member_id {
            return MemberDetailView::render(
                "screen-member-detail",
                state,
                member_uid,
                theme,
                window,
                cx,
            )
            .into_any_element();
        }

        let mobile = is_mobile(window);
        let pad = if mobile { 14.0 } else { 24.0 };
        let loc = state.locale;
        let title = Translator::t(loc, terms::NAV_MEMBERS, None);
        let copy_code_msg = t(loc, "members.code_copied");
        let is_family_scope = state.active_scope.is_family();
        let is_head = state.active_role == FamilyRole::Head;
        let invite_code = state.active_family_invite_code.as_deref();
        let (members, pending_requests) = Self::build_directory_items(state);

        let mut content = div()
            .w_full()
            .max_w(px(960.0))
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(14.0));

        if Self::show_page_header(mobile) {
            content = content.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .truncate()
                                    .text_xl()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_primary)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(t(loc, "members.subtitle")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.0))
                            .children(invite_code.map(|code| {
                                let code_for_copy = code.to_string();
                                ButtonGroup::horizontal()
                                    .child(
                                        ButtonGroupText::new(format!(
                                            "{}: {}",
                                            t(loc, "members.invite_code"),
                                            code
                                        ))
                                        .outlined(true)
                                        .bg(theme.bg_surface)
                                        .text_color(theme.accent_primary)
                                        .theme(theme),
                                    )
                                    .child(
                                        Button::new("members-copy-code-btn")
                                            .size(ButtonSize::Sm)
                                            .icon_start(AppIcon::Copy)
                                            .label(t(loc, "common.copy"))
                                            .theme(theme)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.copy_to_clipboard(
                                                    code_for_copy.clone(),
                                                    copy_code_msg.clone(),
                                                    cx,
                                                );
                                            })),
                                    )
                            }))
                            .when(is_family_scope && is_head, |d| {
                                d.child(
                                    Button::new("members-invite-btn")
                                        .size(ButtonSize::Sm)
                                        .icon_start(AppIcon::Add)
                                        .label(t(loc, "members.invite_member"))
                                        .theme(theme)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_modal(ActiveModal::InviteMember, window, cx);
                                        })),
                                )
                            }),
                    ),
            );
        }

        let body = if !is_family_scope {
            Empty::new()
                .bordered(true)
                .p(px(if mobile { 20.0 } else { 32.0 }))
                .rounded(theme.radius_xl())
                .bg(theme.bg_surface)
                .theme(theme)
                .child(
                    EmptyHeader::new()
                        .child(EmptyMedia::from_icon(AppIcon::FamilyLedger).theme(theme))
                        .child(
                            EmptyDescription::new(t(loc, "members.no_family_selected"))
                                .theme(theme),
                        ),
                )
                .child(
                    EmptyContent::new().child(
                        Button::new("members-setup-family-btn")
                            .size(ButtonSize::Sm)
                            .label(t(loc, "members.setup_family_btn"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_family_settings(cx);
                            })),
                    ),
                )
                .into_any_element()
        } else if members.is_empty() && pending_requests.is_empty() {
            Empty::new()
                .bordered(true)
                .p(px(if mobile { 20.0 } else { 32.0 }))
                .rounded(theme.radius_xl())
                .bg(theme.bg_surface)
                .theme(theme)
                .child(
                    EmptyHeader::new()
                        .child(EmptyMedia::from_icon(AppIcon::Members).theme(theme))
                        .child(EmptyDescription::new(t(loc, "members.no_members")).theme(theme)),
                )
                .into_any_element()
        } else {
            ScopeNetworkCard::render_members_directory(
                "members-directory",
                members.len(),
                is_head,
                &members,
                &pending_requests,
                mobile.then_some(invite_code).flatten(),
                state.is_busy,
                loc,
                mobile,
                theme,
                cx,
            )
            .into_any_element()
        };

        div()
            .id(id)
            .flex_1()
            .h_full()
            .pt(px(pad))
            .pb(px(24.0) + state.safe_area.total_bottom_px())
            .pl(px(pad) + state.safe_area.left_px())
            .pr(px(pad) + state.safe_area.right_px())
            .overflow_y_scroll()
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            .child(content.child(body))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use umuryango_core_domain::models::{FamilyJoinRequestView, FamilyMemberView, FamilyRole};
    use umuryango_core_domain::scope::LedgerScope;
    use umuryango_i18n::Locale;
    use uuid::Uuid;

    use super::MembersScreen;
    use crate::state::AppState;

    #[test]
    fn members_page_header_renders_only_on_non_mobile() {
        assert!(MembersScreen::show_page_header(false));
        assert!(!MembersScreen::show_page_header(true));
    }

    #[test]
    fn build_directory_items_filters_inactive_members_and_maps_bilingual_roles() {
        let now = Utc::now();
        let you_id = Uuid::new_v4();
        let family_id = Uuid::new_v4();
        let state = AppState {
            user_id: you_id,
            active_scope: LedgerScope::Family { family_id },
            locale: Locale::En,
            family_members: vec![
                FamilyMemberView {
                    id: Uuid::new_v4(),
                    family_id,
                    user_id: you_id,
                    full_name: "Papa Bosco".to_string(),
                    display_name: None,
                    phone: "+250788100001".to_string(),
                    avatar_url: None,
                    birth_date: None,
                    role: FamilyRole::Head,
                    relationship_role: Some("father".to_string()),
                    is_active: true,
                    joined_at: now,
                },
                FamilyMemberView {
                    id: Uuid::new_v4(),
                    family_id,
                    user_id: Uuid::new_v4(),
                    full_name: "Inactive User".to_string(),
                    display_name: None,
                    phone: "+250788100099".to_string(),
                    avatar_url: None,
                    birth_date: None,
                    role: FamilyRole::Member,
                    relationship_role: Some("sister".to_string()),
                    is_active: false,
                    joined_at: now,
                },
            ],
            family_join_requests: vec![FamilyJoinRequestView {
                id: Uuid::new_v4(),
                family_id,
                family_name: "Abahire Family".to_string(),
                user_id: Uuid::new_v4(),
                full_name: "Patrick Mugisha".to_string(),
                phone: "+250788100006".to_string(),
                avatar_url: None,
                gender: "male".to_string(),
                relationship_role: Some("brother".to_string()),
                status: "pending".to_string(),
                created_at: now,
            }],
            ..Default::default()
        };

        let (members, requests) = MembersScreen::build_directory_items(&state);
        assert_eq!(members.len(), 1);
        assert!(members[0].is_you);
        assert_eq!(members[0].role_short_label, "Head");
        assert_eq!(members[0].relationship_label.as_deref(), Some("Father"));
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].relationship_label, "Brother");
    }

    #[test]
    fn member_detail_state_roundtrips_filter_and_resets_on_navigation_scope_and_logout() {
        use crate::state::{MemberTxFilter, Screen};

        assert_eq!(MemberTxFilter::All.to_index(), 0);
        assert_eq!(MemberTxFilter::Income.to_index(), 1);
        assert_eq!(MemberTxFilter::Expense.to_index(), 2);
        assert_eq!(MemberTxFilter::Handover.to_index(), 3);
        assert_eq!(MemberTxFilter::from_index(1), MemberTxFilter::Income);
        assert_eq!(MemberTxFilter::from_index(2), MemberTxFilter::Expense);
        assert_eq!(MemberTxFilter::from_index(3), MemberTxFilter::Handover);
        assert_eq!(MemberTxFilter::from_index(99), MemberTxFilter::All);

        let uid = Uuid::new_v4();
        let target = Uuid::new_v4();
        let mut state = AppState {
            user_id: uid,
            is_authenticated: true,
            selected_member_id: Some(target),
            member_detail_return_screen: Some(Screen::Dashboard),
            member_detail_tx_filter: MemberTxFilter::Expense,
            ..Default::default()
        };

        state.select_screen(Screen::Members);
        assert!(state.selected_member_id.is_none());
        assert!(state.member_detail_return_screen.is_none());
        assert_eq!(state.member_detail_tx_filter, MemberTxFilter::All);

        state.selected_member_id = Some(target);
        state.member_detail_return_screen = Some(Screen::Members);
        state.member_detail_tx_filter = MemberTxFilter::Handover;
        state.switch_scope(
            LedgerScope::Personal { user_id: uid },
            None,
            None,
            FamilyRole::Member,
            None,
        );
        assert!(state.selected_member_id.is_none());
        assert!(state.member_detail_return_screen.is_none());
        assert_eq!(state.member_detail_tx_filter, MemberTxFilter::All);

        state.selected_member_id = Some(target);
        state.member_detail_return_screen = Some(Screen::Members);
        state.member_detail_tx_filter = MemberTxFilter::Income;
        state.reset_session();
        assert!(state.selected_member_id.is_none());
        assert!(state.member_detail_return_screen.is_none());
        assert_eq!(state.member_detail_tx_filter, MemberTxFilter::All);
    }
}
