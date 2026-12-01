//! Editable input entities for the Welcome / Login / 3-Step Register forms.
//!
//! Every keystroke is mirrored into `AppState` (`auth_*` fields) so the submit
//! handlers keep reading plain strings, and Enter in any field dispatches the
//! active step/form action.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext, Context, Entity, Subscription, Window};
use umuryango_i18n::Locale;

use crate::RootView;
use crate::common::phone_input_state;
use crate::state::{AppState, AuthViewMode};

pub struct AuthInputs {
    pub full_name: Entity<InputState>,
    pub phone: Entity<InputState>,
    pub password: Entity<InputState>,
    pub confirm_password: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl AuthInputs {
    pub fn new(locale: Locale, window: &mut Window, cx: &mut Context<RootView>) -> Self {
        let name_ph = umuryango_i18n::t(locale, "auth.full_name");
        let phone_ph = umuryango_i18n::t(locale, "auth.phone_number");
        let pass_ph = umuryango_i18n::t(locale, "auth.password");
        let confirm_ph = umuryango_i18n::t(locale, "auth.confirm_password");

        let full_name = cx.new(|cx| InputState::new(window, cx).placeholder(name_ph));
        let phone = cx.new(|cx| phone_input_state(phone_ph, window, cx));
        let password = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(pass_ph)
        });
        let confirm_password = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(confirm_ph)
        });

        let subscriptions = vec![
            bind(&full_name, |s, v| s.auth_full_name = v, cx),
            bind(&phone, |s, v| s.auth_phone = v, cx),
            bind(&password, |s, v| s.auth_password = v, cx),
            bind(&confirm_password, |s, v| s.auth_confirm_password = v, cx),
        ];

        Self {
            full_name,
            phone,
            password,
            confirm_password,
            _subscriptions: subscriptions,
        }
    }

    pub fn clear_passwords(&self, window: &mut Window, cx: &mut Context<RootView>) {
        self.password
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.confirm_password
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    pub fn clear_all(&self, window: &mut Window, cx: &mut Context<RootView>) {
        self.full_name
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.phone
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.clear_passwords(window, cx);
    }
}

/// Mirrors an input's value into `AppState`, refreshes focus borders, and dispatches Enter.
fn bind(
    input: &Entity<InputState>,
    apply: fn(&mut AppState, String),
    cx: &mut Context<RootView>,
) -> Subscription {
    cx.subscribe(
        input,
        move |this, input, event: &InputEvent, cx| match event {
            InputEvent::Change => {
                let value = input.read(cx).value().to_string();
                apply(&mut this.state, value);
            }
            InputEvent::PressEnter { .. } => match this.state.auth_view_mode {
                AuthViewMode::Welcome => this.handle_welcome_continue(cx),
                AuthViewMode::Login => this.handle_login_submit(cx),
                AuthViewMode::Register => {
                    if this.state.auth_register_step < 3 {
                        this.handle_register_next_step(cx);
                    } else {
                        this.handle_register_submit(cx);
                    }
                }
            },
            InputEvent::Focus | InputEvent::Blur => {
                cx.notify();
            }
        },
    )
}
