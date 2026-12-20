//! Managed GPUI input entities for Profile and Family Settings subpages.

use std::cell::Cell;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext, Context, Entity, Subscription, Window};
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::common::{
    TextareaState, phone_input_state, sanitize_phone_digits, set_phone_input_value,
};
use crate::state::AppState;

pub struct SettingsScreenInputs {
    pub profile_name: Entity<InputState>,
    pub profile_phone: Entity<InputState>,
    pub family_name: Entity<InputState>,
    pub family_desc: Entity<TextareaState>,
    pub family_invite_phone: Entity<InputState>,
    pub sms_sender_name: Entity<InputState>,
    pub sms_own_name: Entity<InputState>,
    last_locale: Cell<Locale>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsScreenInputs {
    pub fn new(locale: Locale, window: &mut Window, cx: &mut Context<RootView>) -> Self {
        let phone_ph = t(locale, "onboarding.phone_placeholder");
        let fam_desc_ph = t(locale, "settings.family_desc_placeholder");

        // `profile_name` and `family_name` are paired with `FloatingInput` whose
        // spring-animated label acts as the prompt without overlapping a placeholder.
        let profile_name = cx.new(|cx| InputState::new(window, cx));
        let profile_phone = cx.new(|cx| phone_input_state(&phone_ph, window, cx));
        let family_name = cx.new(|cx| InputState::new(window, cx));
        let family_desc = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 5)
                .placeholder(&fam_desc_ph)
        });
        let family_invite_phone = cx.new(|cx| phone_input_state(&phone_ph, window, cx));
        let sms_sender_ph = t(locale, "sms_capture.sender_name_placeholder");
        let sms_own_ph = t(locale, "sms_capture.own_name_placeholder");
        let sms_sender_name = cx.new(|cx| InputState::new(window, cx).placeholder(&sms_sender_ph));
        let sms_own_name = cx.new(|cx| InputState::new(window, cx).placeholder(&sms_own_ph));

        let subscriptions = vec![
            subscribe_draft(
                &profile_name,
                |s, v| s.settings_profile_name_draft = v,
                |this, cx| this.save_profile_settings(cx),
                cx,
            ),
            subscribe_draft(
                &profile_phone,
                |s, v| s.settings_profile_phone_draft = v,
                |this, cx| this.save_profile_settings(cx),
                cx,
            ),
            subscribe_draft(
                &family_name,
                |s, v| s.settings_family_name_draft = v,
                |this, cx| this.save_family_settings(cx),
                cx,
            ),
            cx.subscribe(
                &family_desc,
                |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.state.settings_family_desc_draft = input.read(cx).value().to_string();
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => {}
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
            subscribe_draft(
                &family_invite_phone,
                |s, v| s.settings_family_invite_phone = v,
                |this, cx| this.invite_family_leader(cx),
                cx,
            ),
        ];

        Self {
            profile_name,
            profile_phone,
            family_name,
            family_desc,
            family_invite_phone,
            sms_sender_name,
            sms_own_name,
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

        let phone_ph = t(locale, "onboarding.phone_placeholder");
        for entity in [&self.profile_phone, &self.family_invite_phone] {
            let ph = phone_ph.clone();
            entity.update(cx, |input, cx| input.set_placeholder(ph, window, cx));
        }

        let fam_desc_ph = t(locale, "settings.family_desc_placeholder");
        self.family_desc.update(cx, |input, cx| {
            input.set_placeholder(fam_desc_ph, window, cx)
        });
    }

    pub fn sync_from_state(
        &self,
        state: &AppState,
        window: &mut Window,
        cx: &mut Context<RootView>,
    ) {
        set_input_if_diff(
            &self.profile_name,
            &state.settings_profile_name_draft,
            window,
            cx,
        );
        let digits = sanitize_phone_digits(&state.settings_profile_phone_draft);
        if self.profile_phone.read(cx).value().as_ref() != digits {
            set_phone_input_value(&self.profile_phone, &digits, window, cx);
        }
        set_input_if_diff(
            &self.family_name,
            &state.settings_family_name_draft,
            window,
            cx,
        );
        if self.family_desc.read(cx).value().as_ref() != state.settings_family_desc_draft {
            let value = state.settings_family_desc_draft.clone();
            self.family_desc
                .update(cx, |input, cx| input.set_value(value, window, cx));
        }
        let invite_digits = sanitize_phone_digits(&state.settings_family_invite_phone);
        if self.family_invite_phone.read(cx).value().as_ref() != invite_digits {
            set_phone_input_value(&self.family_invite_phone, &invite_digits, window, cx);
        }
    }

    pub fn clear_all(&self, window: &mut Window, cx: &mut Context<RootView>) {
        for entity in [
            &self.profile_name,
            &self.profile_phone,
            &self.family_name,
            &self.family_invite_phone,
        ] {
            entity.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.family_desc
            .update(cx, |input, cx| input.set_value("", window, cx));
    }
}

fn set_input_if_diff(
    entity: &Entity<InputState>,
    next: &str,
    window: &mut Window,
    cx: &mut Context<RootView>,
) {
    if entity.read(cx).value().as_ref() != next {
        let value = next.to_string();
        entity.update(cx, |input, cx| input.set_value(value, window, cx));
    }
}

fn subscribe_draft(
    input: &Entity<InputState>,
    apply: fn(&mut AppState, String),
    on_enter: fn(&mut RootView, &mut Context<RootView>),
    cx: &mut Context<RootView>,
) -> Subscription {
    cx.subscribe(
        input,
        move |this, input, event: &InputEvent, cx| match event {
            InputEvent::Change => {
                let value = input.read(cx).value().to_string();
                apply(&mut this.state, value);
                cx.notify();
            }
            InputEvent::PressEnter { .. } => on_enter(this, cx),
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
        },
    )
}
