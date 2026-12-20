//! Reusable editable input entities for entity creation/update modals
//! (AddWallet, AddProject, AllocateProject, AddLoan, RepayLoan, AddPlan, AllocatePlan,
//! InviteMember, AddRecurring, EditRecurring, PayRecurring).

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext, Context, Entity, Subscription, Window};
use umuryango_core_domain::models::{is_valid_hour_input, is_valid_minute_input};
use umuryango_i18n::Locale;

use crate::RootView;
use crate::common::{
    TextareaState, handle_money_input_change, money_input_state, phone_input_state,
};

fn two_digit_ascii_state(
    placeholder: String,
    window: &mut Window,
    cx: &mut Context<InputState>,
) -> InputState {
    InputState::new(window, cx)
        .placeholder(placeholder)
        .validate(|text, _| text.len() <= 2 && text.bytes().all(|b| b.is_ascii_digit()))
}

fn minute_ascii_state(
    placeholder: String,
    window: &mut Window,
    cx: &mut Context<InputState>,
) -> InputState {
    InputState::new(window, cx)
        .placeholder(placeholder)
        .validate(|text, _| is_valid_minute_input(text))
}

pub struct EntityModalInputs {
    pub primary: Entity<InputState>,
    pub secondary: Entity<InputState>,
    pub description: Entity<TextareaState>,
    pub amount: Entity<InputState>,
    pub task_hour: Entity<InputState>,
    pub task_minute: Entity<InputState>,
    pub invite_phone: Entity<InputState>,
    pub recurring_recipient_name: Entity<InputState>,
    pub recurring_recipient_wallet: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl EntityModalInputs {
    pub fn new(locale: Locale, window: &mut Window, cx: &mut Context<RootView>) -> Self {
        // Omit static placeholders on FloatingInput-paired inputs; FloatingInput renders the label.
        let primary = cx.new(|cx| InputState::new(window, cx));
        let secondary = cx.new(|cx| InputState::new(window, cx));
        let description = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 5));
        let amount = cx.new(|cx| money_input_state("0", window, cx));
        let hour_ph = umuryango_i18n::t(locale, "projects.hour_placeholder");
        let minute_ph = umuryango_i18n::t(locale, "projects.minute_placeholder");
        let task_hour = cx.new(|cx| two_digit_ascii_state(hour_ph, window, cx));
        let task_minute = cx.new(|cx| minute_ascii_state(minute_ph, window, cx));
        let phone_ph = umuryango_i18n::t(locale, "onboarding.phone_placeholder");
        let invite_phone = cx.new(|cx| phone_input_state(phone_ph, window, cx));
        let recurring_recipient_name = cx.new(|cx| InputState::new(window, cx));
        let recurring_recipient_wallet = cx.new(|cx| InputState::new(window, cx));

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
            cx.subscribe(
                &description,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.state.entity_form.secondary_text = input.read(cx).value().to_string();
                    }
                    InputEvent::PressEnter { .. } => {}
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
            cx.subscribe_in(
                &amount,
                window,
                |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        let formatted = input
                            .update(cx, |state, cx| handle_money_input_change(state, window, cx));
                        this.state.entity_form.amount_text = formatted;
                    }
                    InputEvent::PressEnter { .. } => this.submit_entity_modal(cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
            cx.subscribe_in(
                &task_hour,
                window,
                |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        let val = input.read(cx).value().to_string();
                        if is_valid_hour_input(&val, this.state.entity_form.task_time_use_12h) {
                            this.state.entity_form.task_hour_text = val;
                        } else {
                            let prev = this.state.entity_form.task_hour_text.clone();
                            input.update(cx, |state, cx| state.set_value(prev, window, cx));
                        }
                    }
                    InputEvent::PressEnter { .. } => this.submit_entity_modal(cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
            cx.subscribe_in(
                &task_minute,
                window,
                |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        let val = input.read(cx).value().to_string();
                        if is_valid_minute_input(&val) {
                            this.state.entity_form.task_minute_text = val;
                        } else {
                            let prev = this.state.entity_form.task_minute_text.clone();
                            input.update(cx, |state, cx| state.set_value(prev, window, cx));
                        }
                    }
                    InputEvent::PressEnter { .. } => this.submit_entity_modal(cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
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
            cx.subscribe(
                &recurring_recipient_name,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.state.entity_form.recurring_recipient_name =
                            input.read(cx).value().to_string();
                    }
                    InputEvent::PressEnter { .. } => this.submit_entity_modal(cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
            cx.subscribe(
                &recurring_recipient_wallet,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.state.entity_form.recurring_recipient_wallet_name =
                            input.read(cx).value().to_string();
                    }
                    InputEvent::PressEnter { .. } => this.submit_entity_modal(cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
        ];

        Self {
            primary,
            secondary,
            description,
            amount,
            task_hour,
            task_minute,
            invite_phone,
            recurring_recipient_name,
            recurring_recipient_wallet,
            _subscriptions: subscriptions,
        }
    }

    pub fn reset(&self, window: &mut Window, cx: &mut Context<RootView>) {
        self.primary
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.secondary
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.description
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.amount
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.task_hour
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.task_minute
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.invite_phone
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.recurring_recipient_name
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.recurring_recipient_wallet
            .update(cx, |input, cx| input.set_value("", window, cx));
    }
}
