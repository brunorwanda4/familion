//! Managed search input entities for Money tabs (Cash Flow, Loans, Handovers, Recurring).

use std::cell::Cell;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext, Context, Entity, Subscription, Window};
use umuryango_i18n::{Locale, t};

use crate::RootView;

pub struct MoneyScreenInputs {
    pub cashflow_search: Entity<InputState>,
    pub loans_search: Entity<InputState>,
    pub handovers_search: Entity<InputState>,
    pub recurring_search: Entity<InputState>,
    last_locale: Cell<Locale>,
    _subscriptions: Vec<Subscription>,
}

impl MoneyScreenInputs {
    pub fn new(locale: Locale, window: &mut Window, cx: &mut Context<RootView>) -> Self {
        let placeholder = t(locale, "money_page.search_placeholder");
        let cashflow_search = cx.new(|cx| InputState::new(window, cx).placeholder(&placeholder));
        let loans_search = cx.new(|cx| InputState::new(window, cx).placeholder(&placeholder));
        let handovers_search = cx.new(|cx| InputState::new(window, cx).placeholder(&placeholder));
        let recurring_search = cx.new(|cx| InputState::new(window, cx).placeholder(&placeholder));

        let subscriptions = vec![
            cx.subscribe(
                &cashflow_search,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.state.money_cashflow_search = input.read(cx).value().to_string();
                        cx.notify();
                    }
                    InputEvent::Focus | InputEvent::Blur | InputEvent::PressEnter { .. } => {
                        cx.notify();
                    }
                },
            ),
            cx.subscribe(
                &loans_search,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.state.money_loans_search = input.read(cx).value().to_string();
                        cx.notify();
                    }
                    InputEvent::Focus | InputEvent::Blur | InputEvent::PressEnter { .. } => {
                        cx.notify();
                    }
                },
            ),
            cx.subscribe(
                &handovers_search,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.state.money_handovers_search = input.read(cx).value().to_string();
                        cx.notify();
                    }
                    InputEvent::Focus | InputEvent::Blur | InputEvent::PressEnter { .. } => {
                        cx.notify();
                    }
                },
            ),
            cx.subscribe(
                &recurring_search,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.state.money_recurring_search = input.read(cx).value().to_string();
                        cx.notify();
                    }
                    InputEvent::Focus | InputEvent::Blur | InputEvent::PressEnter { .. } => {
                        cx.notify();
                    }
                },
            ),
        ];

        Self {
            cashflow_search,
            loans_search,
            handovers_search,
            recurring_search,
            last_locale: Cell::new(locale),
            _subscriptions: subscriptions,
        }
    }

    pub fn sync_locale_if_needed(
        &self,
        locale: Locale,
        window: &mut Window,
        cx: &mut Context<RootView>,
    ) {
        if self.last_locale.get() == locale {
            return;
        }
        self.last_locale.set(locale);
        let placeholder = t(locale, "money_page.search_placeholder");
        for entity in [
            &self.cashflow_search,
            &self.loans_search,
            &self.handovers_search,
            &self.recurring_search,
        ] {
            let ph = placeholder.clone();
            entity.update(cx, |input, cx| {
                input.set_placeholder(ph, window, cx);
            });
        }
    }
}
