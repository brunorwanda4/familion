//! Managed GPUI input entities for Profile and Family Settings subpages.

use std::cell::Cell;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext, Context, Entity, Subscription, Window};
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::state::AppState;

pub struct SettingsScreenInputs {
    pub profile_name: Entity<InputState>,
    pub profile_age: Entity<InputState>,
    pub profile_phone: Entity<InputState>,
    pub family_name: Entity<InputState>,
    pub family_desc: Entity<InputState>,
    pub family_invite_phone: Entity<InputState>,
    last_locale: Cell<Locale>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsScreenInputs {
    pub fn new(locale: Locale, window: &mut Window, cx: &mut Context<RootView>) -> Self {
        let name_ph = t(locale, "auth.full_name");
        let age_ph = t(locale, "settings.age_placeholder");
        let phone_ph = t(locale, "onboarding.phone_placeholder");
        let fam_name_ph = t(locale, "onboarding.family_placeholder");
        let fam_desc_ph = t(locale, "settings.family_desc_placeholder");
        let leader_ph = t(locale, "settings.invite_leader_placeholder");

        let profile_name = cx.new(|cx| InputState::new(window, cx).placeholder(&name_ph));
        let profile_age = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(&age_ph)
                .validate(|text, _| text.len() <= 3 && text.bytes().all(|b| b.is_ascii_digit()))
        });
        let profile_phone = cx.new(|cx| InputState::new(window, cx).placeholder(&phone_ph));
        let family_name = cx.new(|cx| InputState::new(window, cx).placeholder(&fam_name_ph));
        let family_desc = cx.new(|cx| InputState::new(window, cx).placeholder(&fam_desc_ph));
        let family_invite_phone = cx.new(|cx| InputState::new(window, cx).placeholder(&leader_ph));

        let subscriptions = vec![
            subscribe_draft(
                &profile_name,
                |s, v| s.settings_profile_name_draft = v,
                |this, cx| this.save_profile_settings(cx),
                cx,
            ),
            subscribe_draft(
                &profile_age,
                |s, v| s.settings_profile_age_draft = v,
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
            subscribe_draft(
                &family_desc,
                |s, v| s.settings_family_desc_draft = v,
                |this, cx| this.save_family_settings(cx),
                cx,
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
            profile_age,
            profile_phone,
            family_name,
            family_desc,
            family_invite_phone,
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

        let pairs = [
            (&self.profile_name, t(locale, "auth.full_name")),
            (&self.profile_age, t(locale, "settings.age_placeholder")),
            (
                &self.profile_phone,
                t(locale, "onboarding.phone_placeholder"),
            ),
            (
                &self.family_name,
                t(locale, "onboarding.family_placeholder"),
            ),
            (
                &self.family_desc,
                t(locale, "settings.family_desc_placeholder"),
            ),
            (
                &self.family_invite_phone,
                t(locale, "settings.invite_leader_placeholder"),
            ),
        ];
        for (entity, ph) in pairs {
            entity.update(cx, |input, cx| input.set_placeholder(ph, window, cx));
        }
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
        set_input_if_diff(
            &self.profile_age,
            &state.settings_profile_age_draft,
            window,
            cx,
        );
        set_input_if_diff(
            &self.profile_phone,
            &state.settings_profile_phone_draft,
            window,
            cx,
        );
        set_input_if_diff(
            &self.family_name,
            &state.settings_family_name_draft,
            window,
            cx,
        );
        set_input_if_diff(
            &self.family_desc,
            &state.settings_family_desc_draft,
            window,
            cx,
        );
        set_input_if_diff(
            &self.family_invite_phone,
            &state.settings_family_invite_phone,
            window,
            cx,
        );
    }

    pub fn clear_all(&self, window: &mut Window, cx: &mut Context<RootView>) {
        for entity in [
            &self.profile_name,
            &self.profile_age,
            &self.profile_phone,
            &self.family_name,
            &self.family_desc,
            &self.family_invite_phone,
        ] {
            entity.update(cx, |input, cx| input.set_value("", window, cx));
        }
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
