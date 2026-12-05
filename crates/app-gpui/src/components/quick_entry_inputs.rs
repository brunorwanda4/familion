//! Editable input entities for the Quick Entry Transaction dialog.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext, Context, Entity, SharedString, Subscription, Window};

use crate::RootView;
use crate::common::{handle_money_input_change, money_input_state, set_money_input_value};

pub struct QuickEntryInputs {
    pub amount: Entity<InputState>,
    pub description: Entity<InputState>,
    pub paid_to: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl QuickEntryInputs {
    pub fn new(window: &mut Window, cx: &mut Context<RootView>) -> Self {
        let amount = cx.new(|cx| money_input_state("45,000", window, cx));
        let description = cx.new(|cx| InputState::new(window, cx).placeholder("..."));
        let paid_to = cx.new(|cx| InputState::new(window, cx).placeholder("..."));

        let subscriptions = vec![
            cx.subscribe_in(
                &amount,
                window,
                |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        let formatted = input
                            .update(cx, |state, cx| handle_money_input_change(state, window, cx));
                        this.quick_entry_form.amount_input = formatted;
                    }
                    InputEvent::PressEnter { .. } => this.submit_quick_entry(cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
            cx.subscribe(
                &description,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.quick_entry_form.description = input.read(cx).value().to_string();
                    }
                    InputEvent::PressEnter { .. } => this.submit_quick_entry(cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
            cx.subscribe(
                &paid_to,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.quick_entry_form.paid_to = input.read(cx).value().to_string();
                    }
                    InputEvent::PressEnter { .. } => this.submit_quick_entry(cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
        ];

        Self {
            amount,
            description,
            paid_to,
            _subscriptions: subscriptions,
        }
    }

    pub fn set_amount(&self, val: &str, window: &mut Window, cx: &mut Context<RootView>) {
        set_money_input_value(&self.amount, val, window, cx);
    }

    pub fn set_description(&self, val: &str, window: &mut Window, cx: &mut Context<RootView>) {
        self.description
            .update(cx, |input, cx| input.set_value(val, window, cx));
    }

    pub fn set_paid_to(&self, val: &str, window: &mut Window, cx: &mut Context<RootView>) {
        self.paid_to
            .update(cx, |input, cx| input.set_value(val, window, cx));
    }

    pub fn set_description_placeholder(
        &self,
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<RootView>,
    ) {
        let ph: SharedString = placeholder.into();
        self.description.update(cx, |input, cx| {
            input.set_placeholder(ph, window, cx);
        });
    }

    pub fn reset(&self, window: &mut Window, cx: &mut Context<RootView>) {
        self.description.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.amount
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.paid_to
            .update(cx, |input, cx| input.set_value("", window, cx));
    }
}
