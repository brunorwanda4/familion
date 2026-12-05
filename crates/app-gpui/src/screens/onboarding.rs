//! Post-signup Onboarding flow (`FAMILY OR PERSONAL`, `CREATE FAMILY`,
//! `FAMILY CREATED`, `JOIN FAMILY`) with HUD geometric backdrop and responsive layout.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt as _, Context, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, Styled, Window, div, ease_out_quint, px,
};
use umuryango_core_domain::models::FamilyRelationship;
use umuryango_i18n::{Translator, terms};

use super::auth_footer::render_prefs_popover;
use super::auth_views::{
    CONTROL_HEIGHT_PX, CONTROL_RADIUS_PX, divider_stroke, field_bg_color, field_border_color,
    render_back_square_button, render_floating_text_input, render_primary_cta,
};
use super::onboarding_backdrop::OnboardingBackdrop;
use super::onboarding_inputs::OnboardingInputs;
use crate::RootView;
use crate::common::utils::StyleComposeExt as _;
use crate::common::{
    Alert, AlertTitle, Button, ButtonSize, InputOTP, Item, ItemActions, ItemContent, ItemSize,
    Select, SelectItem,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::hooks::use_mobile::{MOBILE_BREAKPOINT, viewport_height, viewport_width};
use crate::safe_area::SafeAreaInsets;
use crate::state::{AppState, OnboardingStep};
use crate::theme::{SemanticTheme, ThemeMode};

struct OnboardingLayout {
    center_vertically: bool,
    rail_width: f32,
    outer_px: f32,
    header_gap: f32,
    stack_gap: f32,
}

impl OnboardingLayout {
    fn compute(raw_vw: f32, raw_vh: f32, safe_area: SafeAreaInsets) -> Self {
        let (vw, vh) = if raw_vw > 0.0 && raw_vh > 0.0 {
            (raw_vw, raw_vh)
        } else if gpui_kit::is_mobile() {
            (375.0, 667.0)
        } else {
            (1280.0, 800.0)
        };
        let usable_w = (vw - safe_area.left - safe_area.right).max(260.0);
        let usable_h = (vh - safe_area.top - safe_area.total_bottom()).max(300.0);
        let is_mobile = vw < MOBILE_BREAKPOINT;
        let rail_width = (usable_w - 72.0).clamp(240.0, 360.0);
        let center_vertically = usable_h >= 500.0;
        let header_gap = if usable_h >= 720.0 {
            76.0
        } else if center_vertically {
            44.0
        } else {
            24.0
        };
        let stack_gap = if is_mobile && !center_vertically {
            10.0
        } else {
            14.0
        };

        Self {
            center_vertically,
            rail_width,
            outer_px: if is_mobile { 36.0 } else { 32.0 },
            header_gap,
            stack_gap,
        }
    }
}

pub struct OnboardingScreen;

impl OnboardingScreen {
    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        inputs: &OnboardingInputs,
        theme: &SemanticTheme,
        window: &Window,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let layout = OnboardingLayout::compute(
            viewport_width(window),
            viewport_height(window),
            state.safe_area,
        );

        let (step_key, title, step_body) = match state.onboarding_step {
            OnboardingStep::Choose => (
                "choose",
                umuryango_i18n::t(state.locale, "onboarding.choose_title").to_uppercase(),
                Self::render_choose_page(state, layout.stack_gap, theme, cx).into_any_element(),
            ),
            OnboardingStep::CreateFamily => (
                "create",
                Translator::t(state.locale, terms::CREATE_FAMILY, None).to_uppercase(),
                Self::render_create_family_page(state, inputs, layout.stack_gap, theme, cx)
                    .into_any_element(),
            ),
            OnboardingStep::FamilyCreated => (
                "created",
                umuryango_i18n::t(state.locale, "onboarding.family_created_title").to_uppercase(),
                Self::render_family_created_page(state, layout.stack_gap, theme, cx)
                    .into_any_element(),
            ),
            OnboardingStep::JoinFamily => (
                "join",
                Translator::t(state.locale, terms::JOIN_FAMILY, None).to_uppercase(),
                Self::render_join_family_page(state, inputs, layout.stack_gap, theme, cx)
                    .into_any_element(),
            ),
        };

        let animated_view = div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(layout.header_gap))
            .child(Self::render_title_header(title, theme))
            .child(step_body)
            .with_animation(
                ElementId::Name(format!("onboarding-step-anim-{step_key}").into()),
                Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
                move |el, delta| {
                    let shift = (1.0 - delta) * 18.0;
                    el.ml(px(shift)).mr(px(-shift)).opacity(delta)
                },
            );

        div()
            .id(id)
            .relative()
            .flex_1()
            .w_full()
            .h_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            // Architectural HUD SVG backdrop
            .child(OnboardingBackdrop::render(window, state.safe_area, theme))
            // Scrollable Main Body aligned inside the vertical dashed rails
            .child(
                div()
                    .id("onboarding-scroll-body")
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .items_center()
                    .cx_when(layout.center_vertically, |d| d.justify_center())
                    .cx_when(!layout.center_vertically, |d| d.justify_start())
                    .pt(px(if layout.center_vertically { 28.0 } else { 52.0 })
                        + state.safe_area.top_px())
                    .pb(if layout.center_vertically {
                        px(16.0)
                    } else {
                        px(24.0) + state.safe_area.total_bottom_px()
                    })
                    .pl(px(layout.outer_px) + state.safe_area.left_px())
                    .pr(px(layout.outer_px) + state.safe_area.right_px())
                    .child(
                        div()
                            .w_full()
                            .max_w(px(layout.rail_width))
                            .min_w_0()
                            .px(px(4.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(animated_view),
                    )
                    .children((!layout.center_vertically).then(|| {
                        div().w_full().mt(px(20.0)).flex().justify_center().child(
                            render_prefs_popover("onboarding-footer-prefs", state, theme, cx),
                        )
                    })),
            )
            // Subtle bottom Language & Theme popover above the bottom chamfer
            .children(layout.center_vertically.then(|| {
                div()
                    .w_full()
                    .flex_shrink_0()
                    .pt(px(4.0))
                    .pb(px(48.0) + state.safe_area.total_bottom_px())
                    .flex()
                    .justify_center()
                    .child(render_prefs_popover(
                        "onboarding-footer-prefs",
                        state,
                        theme,
                        cx,
                    ))
            }))
    }

    fn render_title_header(title: String, theme: &SemanticTheme) -> impl IntoElement {
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(14.0))
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_primary)
                    .child(title),
            )
            .child(
                div()
                    .w_full()
                    .h(px(3.0))
                    .rounded_full()
                    .bg(divider_stroke(theme)),
            )
    }

    fn render_choose_page(
        state: &AppState,
        stack_gap: f32,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let is_dark = theme.mode == ThemeMode::Dark;
        let locale = state.locale;

        let create_bg = theme.primary.opacity(if is_dark { 0.14 } else { 0.08 });
        let create_hover = theme.primary.opacity(if is_dark { 0.22 } else { 0.14 });
        let create_border = theme.primary.opacity(if is_dark { 0.55 } else { 0.42 });
        let create_badge_bg = theme.primary.opacity(if is_dark { 0.18 } else { 0.12 });
        let create_badge_border = theme.primary.opacity(if is_dark { 0.45 } else { 0.35 });

        let surface_bg = field_bg_color(theme);
        let surface_hover = if is_dark {
            theme.bg_surface
        } else {
            theme.bg_elevated.opacity(0.45)
        };
        let surface_border = field_border_color(theme, false);

        let mut create_card = div()
            .id("onboarding-choose-create-btn")
            .w_full()
            .rounded(px(14.0))
            .p(px(14.0))
            .border_1()
            .border_color(create_border)
            .bg(create_bg)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(14.0))
            .child(
                div()
                    .size(px(44.0))
                    .flex_shrink_0()
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(create_badge_border)
                    .bg(create_badge_bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(app_icon(
                        AppIcon::Add,
                        IconSize::Md,
                        IconTone::AccentPrimary,
                        theme,
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .child(Translator::t(locale, terms::CREATE_FAMILY, None)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(umuryango_i18n::t(locale, "onboarding.create_family_desc")),
                    ),
            );

        if state.is_busy {
            create_card = create_card.opacity(0.6);
        } else {
            create_card = create_card
                .cursor_pointer()
                .hover(move |s| s.bg(create_hover))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.set_onboarding_step(OnboardingStep::CreateFamily, window, cx);
                }));
        }

        let mut join_card = div()
            .id("onboarding-choose-join-btn")
            .w_full()
            .rounded(px(14.0))
            .p(px(14.0))
            .border_1()
            .border_color(surface_border)
            .bg(surface_bg)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(14.0))
            .child(
                div()
                    .size(px(44.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(app_icon(
                        AppIcon::Members,
                        IconSize::Lg,
                        IconTone::Muted,
                        theme,
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .child(Translator::t(locale, terms::JOIN_FAMILY, None)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(umuryango_i18n::t(locale, "onboarding.join_family_desc")),
                    ),
            );

        if state.is_busy {
            join_card = join_card.opacity(0.6);
        } else {
            join_card = join_card
                .cursor_pointer()
                .hover(move |s| s.bg(surface_hover))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.set_onboarding_step(OnboardingStep::JoinFamily, window, cx);
                }));
        }

        let mut personal_btn = div()
            .id("onboarding-skip-btn")
            .w_full()
            .h(px(CONTROL_HEIGHT_PX))
            .px(px(16.0))
            .rounded(px(CONTROL_RADIUS_PX))
            .border_1()
            .border_color(surface_border)
            .bg(surface_bg)
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.text_primary)
            .child(umuryango_i18n::t(locale, "onboarding.continue_personal"));

        if state.is_busy {
            personal_btn = personal_btn.opacity(0.6);
        } else {
            personal_btn = personal_btn
                .cursor_pointer()
                .hover(move |s| s.bg(surface_hover))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_skip_onboarding(cx);
                }));
        }

        div()
            .id("onboarding-choose-view")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(stack_gap))
            .children(
                (!state.pending_invites.is_empty())
                    .then(|| Self::render_pending_invites(state, theme, cx)),
            )
            .child(create_card)
            .child(join_card)
            .child(personal_btn)
    }

    fn render_pending_invites(
        state: &AppState,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        Alert::new()
            .icon(AppIcon::FamilyLedger)
            .bg(theme.accent_primary.opacity(0.08))
            .border_color(theme.accent_primary.opacity(0.4))
            .theme(theme)
            .child(
                AlertTitle::new(Translator::t(
                    state.locale,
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
                                state.locale,
                                "onboarding.invited_by",
                                &[("name", &invite.invited_by_name)],
                            );

                            Item::new()
                                .id(format!("invite-{idx}"))
                                .outline()
                                .size(ItemSize::Xs)
                                .bg(theme.bg_surface)
                                .theme(theme)
                                .child(
                                    ItemContent::new()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme.text_primary)
                                                .child(format!(
                                                    "{}: {family_name}",
                                                    Translator::t(
                                                        state.locale,
                                                        terms::YOU_WERE_ADDED_TO,
                                                        None
                                                    )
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
                                    ItemActions::new().child(
                                        Button::new(format!("accept-invite-btn-{idx}"))
                                            .size(ButtonSize::Xs)
                                            .label(Translator::t(
                                                state.locale,
                                                terms::JOIN_BTN,
                                                None,
                                            ))
                                            .bg(theme.income_color)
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

    fn render_create_family_page(
        state: &AppState,
        inputs: &OnboardingInputs,
        stack_gap: f32,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let locale = state.locale;
        let submit_label = if state.is_busy {
            umuryango_i18n::t(locale, "onboarding.creating_family")
        } else {
            umuryango_i18n::t(locale, "onboarding.create_btn")
        };

        let allowed_roles = FamilyRelationship::for_gender(&state.user_gender);
        let selected_role = state
            .onboarding_family_role
            .filter(|rel| allowed_roles.contains(rel));
        let gender_scope_key = FamilyRelationship::gender_scope_key(&state.user_gender);

        let role_items: Vec<SelectItem> = allowed_roles
            .iter()
            .map(|rel| {
                SelectItem::new(
                    ElementId::Name(
                        format!("onboarding-role-{gender_scope_key}-{}", rel.slug()).into(),
                    ),
                    rel.slug(),
                    umuryango_i18n::t(locale, rel.i18n_key()),
                )
            })
            .collect();

        let role_select = Select::new(ElementId::Name(
            format!("onboarding-role-select-{gender_scope_key}").into(),
        ))
        .w_full()
        .min_w_0()
        .outlined(true)
        .radius(px(CONTROL_RADIUS_PX))
        .height_px(CONTROL_HEIGHT_PX)
        .trigger_bg(field_bg_color(theme))
        .border_color(field_border_color(theme, false))
        .focus_border_color(theme.primary_hover)
        .max_content_height(220.0)
        .disabled(state.is_busy)
        .placeholder(umuryango_i18n::t(
            locale,
            "onboarding.select_role_placeholder",
        ))
        .theme(theme)
        .items(role_items)
        .value(selected_role.map(FamilyRelationship::slug).unwrap_or(""))
        .on_value_change(cx.listener(move |this, val: &SharedString, _, cx| {
            let current_allowed = FamilyRelationship::for_gender(&this.state.user_gender);
            this.state.onboarding_family_role =
                FamilyRelationship::from_slug(val.as_ref()).filter(|r| current_allowed.contains(r));
            cx.notify();
        }));

        div()
            .id("onboarding-create-view")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(stack_gap))
            .child(render_floating_text_input(
                "onboarding-family-name-input",
                Translator::t(locale, terms::FAMILY_NAME, None),
                &inputs.family_name,
                state.is_busy,
                theme,
            ))
            .child(role_select)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .pt(px(2.0))
                    .child(render_back_square_button(
                        "onboarding-create-back-btn",
                        state.is_busy,
                        theme,
                        cx.listener(|this, _, window, cx| {
                            this.set_onboarding_step(OnboardingStep::Choose, window, cx);
                        }),
                    ))
                    .child(div().flex_1().min_w_0().child(render_primary_cta(
                        "create-family-submit-btn",
                        submit_label,
                        state.is_busy,
                        theme,
                        cx.listener(|this, _, _, cx| this.handle_create_family_submit(cx)),
                    ))),
            )
    }

    fn render_family_created_page(
        state: &AppState,
        stack_gap: f32,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let is_dark = theme.mode == ThemeMode::Dark;
        let locale = state.locale;
        let raw_code = state
            .active_family_invite_code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("----");
        let chars: Vec<char> = raw_code
            .chars()
            .map(|c| c.to_ascii_uppercase())
            .chain(std::iter::repeat('-'))
            .take(4)
            .collect();

        let code_for_copy = raw_code.to_string();
        let copy_feedback = umuryango_i18n::t(locale, "members.code_copied");

        let card_border = theme.primary.opacity(if is_dark { 0.65 } else { 0.45 });
        let slot_bg = theme.primary.opacity(if is_dark { 0.14 } else { 0.08 });
        let slot_border = theme.primary.opacity(if is_dark { 0.45 } else { 0.35 });
        let copy_bg = theme.primary.opacity(if is_dark { 0.22 } else { 0.10 });
        let copy_hover = theme.primary.opacity(if is_dark { 0.32 } else { 0.18 });
        let copy_border = theme.primary.opacity(if is_dark { 0.65 } else { 0.45 });

        div()
            .id("onboarding-created-view")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(stack_gap + 6.0))
            .child(
                div()
                    .w_full()
                    .rounded(px(14.0))
                    .border_1()
                    .border_color(card_border)
                    .bg(field_bg_color(theme))
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_muted)
                            .child(
                                umuryango_i18n::t(locale, "onboarding.family_invite_code_label")
                                    .to_uppercase(),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .children(chars.into_iter().enumerate().map(|(idx, ch)| {
                                div()
                                    .id(ElementId::NamedInteger(
                                        "created-code-box".into(),
                                        idx as u64,
                                    ))
                                    .flex_1()
                                    .h(px(62.0))
                                    .rounded(px(12.0))
                                    .border_1()
                                    .border_color(slot_border)
                                    .bg(slot_bg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xl()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_primary)
                                    .child(ch.to_string())
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(umuryango_i18n::t(locale, "onboarding.share_code_hint")),
                    )
                    .child(
                        div()
                            .id("onboarding-copy-code-btn")
                            .w_full()
                            .h(px(46.0))
                            .px(px(16.0))
                            .rounded(px(CONTROL_RADIUS_PX))
                            .border_1()
                            .border_color(copy_border)
                            .bg(copy_bg)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(copy_hover))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .child(app_icon(
                                AppIcon::Copy,
                                IconSize::Sm,
                                IconTone::Default,
                                theme,
                            ))
                            .child(
                                umuryango_i18n::t(locale, "onboarding.copy_code_btn")
                                    .to_uppercase(),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_to_clipboard(
                                    code_for_copy.clone(),
                                    copy_feedback.clone(),
                                    cx,
                                );
                            })),
                    ),
            )
            .child(render_primary_cta(
                "onboarding-continue-to-family-btn",
                umuryango_i18n::t(locale, "onboarding.continue_to_family"),
                state.is_busy,
                theme,
                cx.listener(|this, _, window, cx| {
                    this.handle_continue_to_family(window, cx);
                }),
            ))
    }

    fn render_join_family_page(
        state: &AppState,
        inputs: &OnboardingInputs,
        stack_gap: f32,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let locale = state.locale;
        let submit_label = if state.is_busy {
            umuryango_i18n::t(locale, "onboarding.joining_family")
        } else {
            umuryango_i18n::t(locale, "onboarding.join_btn_short")
        };

        div()
            .id("onboarding-join-view")
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(stack_gap + 4.0))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .text_center()
                    .child(Translator::t(locale, terms::ENTER_4_CHAR_CODE, None)),
            )
            .child(
                InputOTP::new(&inputs.join_code)
                    .groups(1)
                    .boxed(true)
                    .uppercase_alphanumeric(true)
                    .disabled(state.is_busy)
                    .theme(theme)
                    .on_change(cx.listener(|this, code: &String, _, cx| {
                        this.state.onboarding_join_code = code.clone();
                        cx.notify();
                    }))
                    .on_submit(cx.listener(|this, code: &String, _, cx| {
                        this.state.onboarding_join_code = code.clone();
                        this.handle_join_family_submit(cx);
                    })),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .pt(px(4.0))
                    .child(render_back_square_button(
                        "onboarding-join-back-btn",
                        state.is_busy,
                        theme,
                        cx.listener(|this, _, window, cx| {
                            this.set_onboarding_step(OnboardingStep::Choose, window, cx);
                        }),
                    ))
                    .child(div().flex_1().min_w_0().child(render_primary_cta(
                        "join-family-submit-btn",
                        submit_label,
                        state.is_busy,
                        theme,
                        cx.listener(|this, _, _, cx| this.handle_join_family_submit(cx)),
                    ))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use umuryango_i18n::Locale;

    #[test]
    fn onboarding_bilingual_keys_exist_in_both_locales() {
        for key in [
            "onboarding.choose_title",
            "onboarding.create_family_desc",
            "onboarding.join_family_desc",
            "onboarding.continue_personal",
            "onboarding.select_role_placeholder",
            "onboarding.role_required",
            "onboarding.create_btn",
            "onboarding.family_created_title",
            "onboarding.family_invite_code_label",
            "onboarding.share_code_hint",
            "onboarding.copy_code_btn",
            "onboarding.continue_to_family",
            "onboarding.join_btn_short",
            "members.role_head",
            "members.role_custodian",
            "members.role_member",
            "members.code_copied",
        ] {
            let en = umuryango_i18n::t(Locale::En, key);
            let rw = umuryango_i18n::t(Locale::Rw, key);
            assert_ne!(en, key, "Missing English key {key}");
            assert_ne!(rw, key, "Missing Kinyarwanda key {key}");
        }

        for rel in FamilyRelationship::ALL_ROLES {
            let key = rel.i18n_key();
            let en = umuryango_i18n::t(Locale::En, key);
            let rw = umuryango_i18n::t(Locale::Rw, key);
            assert_ne!(en, key, "Missing English key {key}");
            assert_ne!(rw, key, "Missing Kinyarwanda key {key}");
        }
    }

    #[test]
    fn gender_filtered_roles_match_male_and_female_expectations() {
        let male = FamilyRelationship::for_gender("MALE");
        assert_eq!(male, FamilyRelationship::MALE_ROLES);
        assert!(male.contains(&FamilyRelationship::Father));
        assert!(male.contains(&FamilyRelationship::Uncle));
        assert!(male.contains(&FamilyRelationship::Son));
        assert!(male.contains(&FamilyRelationship::Grandfather));
        assert!(!male.contains(&FamilyRelationship::Mother));
        assert!(!male.contains(&FamilyRelationship::Aunt));
        assert!(!male.contains(&FamilyRelationship::Daughter));
        assert!(!male.contains(&FamilyRelationship::Grandmother));
        assert!(!male.contains(&FamilyRelationship::Sister));
        assert!(!male.contains(&FamilyRelationship::Wife));

        let female = FamilyRelationship::for_gender("FEMALE");
        assert_eq!(female, FamilyRelationship::FEMALE_ROLES);
        assert!(female.contains(&FamilyRelationship::Mother));
        assert!(female.contains(&FamilyRelationship::Aunt));
        assert!(female.contains(&FamilyRelationship::Daughter));
        assert!(female.contains(&FamilyRelationship::Grandmother));
        assert!(!female.contains(&FamilyRelationship::Father));

        let other = FamilyRelationship::for_gender("OTHER");
        assert_eq!(other, FamilyRelationship::ALL_ROLES);
    }
}
