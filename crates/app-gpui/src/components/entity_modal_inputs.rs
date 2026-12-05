//! Reusable editable input entities for entity creation/update modals
//! (AddWallet, AddProject, AddLoan, RepayLoan, AddPlan, AllocatePlan, InviteMember).

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext, Context, Entity, Subscription, Window};
use umuryango_i18n::Locale;

use crate::RootView;
use crate::common::phone_input_state;

pub struct EntityModalInputs {
    pub primary: Entity<InputState>,
    pub secondary: Entity<InputState>,
    pub amount: Entity<InputState>,
    pub invite_phone: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl EntityModalInputs {
    pub fn new(locale: Locale, window: &mut Window, cx: &mut Context<RootView>) -> Self {
        let primary = cx.new(|cx| InputState::new(window, cx));
        let secondary = cx.new(|cx| InputState::new(window, cx));
        let amount = cx.new(|cx| InputState::new(window, cx).placeholder("0"));
        let phone_ph = umuryango_i18n::t(locale, "onboarding.phone_placeholder");
        let invite_phone = cx.new(|cx| phone_input_state(phone_ph, window, cx));

        let subscriptions = vec![
            cx.subscribe(
                &primary,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.state.entity_form.primary_text = input.read(cx).value().to_string();
                    }
                    InputEvent::PressEnter { .. } => this.submit_entity_modal(cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
            cx.subscribe(
                &secondary,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.state.entity_form.secondary_text = input.read(cx).value().to_string();
                    }
                    InputEvent::PressEnter { .. } => this.submit_entity_modal(cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
            cx.subscribe(&amount, |this, input, event: &InputEvent, cx| match event {
                InputEvent::Change => {
                    this.state.entity_form.amount_text = input.read(cx).value().to_string();
                }
                InputEvent::PressEnter { .. } => this.submit_entity_modal(cx),
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
            }),
            cx.subscribe(
                &invite_phone,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.state.entity_form.primary_text = input.read(cx).value().to_string();
                    }
                    InputEvent::PressEnter { .. } => this.submit_entity_modal(cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
        ];

        Self {
            primary,
            secondary,
            amount,
            invite_phone,
            _subscriptions: subscriptions,
        }
    }

    pub fn reset(&self, window: &mut Window, cx: &mut Context<RootView>) {
        self.primary
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.secondary
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.amount
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.invite_phone
            .update(cx, |input, cx| input.set_value("", window, cx));
    }
}
