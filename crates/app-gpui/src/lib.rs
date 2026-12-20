mod actions_auth;
mod actions_auth_oauth;
mod actions_family_requests;
mod actions_ledger;
mod actions_modals;
#[cfg(not(target_arch = "wasm32"))]
mod actions_modals_offline;
mod actions_money;
mod actions_projects;
mod actions_realtime;
mod actions_recurring;
mod actions_report;
mod actions_settings;
mod actions_settings_extra;
mod actions_updater;
pub mod api_bridge;
pub mod assets;
pub mod auth_android;
pub mod common;
pub mod components;
pub mod db_facade;
pub mod hooks;
#[cfg(feature = "native")]
pub mod http_client;
#[cfg(not(target_arch = "wasm32"))]
pub mod image_prefetch;
pub mod mobile;
mod navigation_persistence;
pub mod notifications_native;
pub mod offline_sync;
pub mod safe_area;
pub mod screens;
pub mod sms_capture;
pub mod state;
pub mod state_persistence;
pub mod state_types;
pub mod theme;
pub mod updater;
pub mod web;
#[cfg(target_arch = "wasm32")]
pub mod web_platform;
pub mod window_state;
pub use web::{mount_gpui_app, run};

use std::sync::{Arc, Mutex};
#[cfg(feature = "native")]
use std::time::Duration;

use api_bridge::ApiBridge;
use common::{
    DialogPortal, TOAST_DURATION, Toast, ToastClose, ToastContent, ToastIcon, ToastPortal,
    ToastTitle, ToastType, ToastViewport,
};
use components::entity_modal_inputs::EntityModalInputs;
use components::entity_modals::EntityModalDialog;
use components::money::MoneyCategoryInputs;
use components::navbar::NavbarInputs;
use components::quick_entry::{QuickEntryDialog, QuickEntryForm};
use components::quick_entry_inputs::QuickEntryInputs;
use gpui_kit::{
    AnyElement, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, Render, StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};
pub use safe_area::SafeAreaInsets;
use screens::auth_inputs::AuthInputs;
use screens::onboarding_inputs::OnboardingInputs;
use screens::settings::SettingsScreenInputs;
use screens::transactions::inputs::MoneyScreenInputs;
use state::{AppState, AuthViewMode, OnboardingStep, Screen};
#[cfg(not(target_arch = "wasm32"))]
use theme::ThemeMode;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::{RealtimeClient, RealtimeHandle};
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::realtime::RealtimeEvent;

pub const APP_ICON_256_PNG: &[u8] = include_bytes!("../assets/icons/icon-256.png");
pub const APP_LOGO_256_PNG: &[u8] = include_bytes!("../assets/icons/logo-256.png");

fn update_banner_max_width(screen: Screen) -> f32 {
    match screen {
        Screen::Auth | Screen::Onboarding => 520.0,
        Screen::Settings => 720.0,
        Screen::Terms | Screen::Notifications => 760.0,
        _ => 1440.0,
    }
}

pub struct RootView {
    pub state: AppState,
    pub db: Option<Arc<Mutex<crate::db_facade::LocalDatabase>>>,
    pub api: ApiBridge,
    pub quick_entry_form: QuickEntryForm,
    pub sms_capture: sms_capture::SmsCaptureState,
    pub auth_inputs: AuthInputs,
    pub onboarding_inputs: OnboardingInputs,
    pub navbar_inputs: NavbarInputs,
    pub quick_entry_inputs: QuickEntryInputs,
    pub entity_modal_inputs: EntityModalInputs,
    pub money_category_inputs: MoneyCategoryInputs,
    pub money_inputs: MoneyScreenInputs,
    pub settings_inputs: SettingsScreenInputs,
    root_focus: FocusHandle,
    is_mobile_viewport: bool,
    last_viewport_width: f32,
    #[cfg(not(target_arch = "wasm32"))]
    _realtime_handle: Option<RealtimeHandle>,
    #[cfg(not(target_arch = "wasm32"))]
    _realtime_task: Option<Task<()>>,
    #[cfg(not(target_arch = "wasm32"))]
    _offline_sync_task: Option<Task<()>>,
    #[cfg(feature = "native")]
    shared_window_state: Option<Arc<Mutex<window_state::SavedWindowState>>>,
    #[cfg(feature = "native")]
    _window_state_save_task: Option<Task<()>>,
    toast_scheduled_id: u64,
    _toast_timer_task: Option<Task<()>>,
    _viewport_sub: Subscription,
    _appearance_sub: Subscription,
    _updater_activation_sub: Option<Subscription>,
    _updater_poll_task: Option<Task<()>>,
    _updater_action_task: Option<Task<()>>,
    _updater_progress_task: Option<Task<()>>,
    #[cfg(feature = "native")]
    _updater_cancel_tx: Option<tokio::sync::oneshot::Sender<()>>,
    #[cfg(all(target_os = "android", feature = "native"))]
    _android_ui_task: Option<Task<()>>,
}

impl RootView {
    pub fn new(
        state: AppState,
        db: Option<Arc<Mutex<crate::db_facade::LocalDatabase>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_with_db(state, db, None, window, cx)
    }

    #[cfg(feature = "native")]
    pub fn new_with_window_state(
        state: AppState,
        db: Option<Arc<Mutex<crate::db_facade::LocalDatabase>>>,
        shared_window_state: Option<Arc<Mutex<window_state::SavedWindowState>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_with_db(state, db, shared_window_state, window, cx)
    }

    #[cfg(target_arch = "wasm32")]
    pub fn new_wasm(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_with_db(state, None, None, window, cx)
    }

    fn new_with_db(
        mut state: AppState,
        db: Option<Arc<Mutex<crate::db_facade::LocalDatabase>>>,
        #[allow(unused_variables)] shared_window_state: Option<
            Arc<Mutex<window_state::SavedWindowState>>,
        >,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let restored_token = db.as_ref().and_then(|d| d.lock().ok()).and_then(|locked| {
            let token = state.restore_session_from_db(&locked);
            state.restore_navigation_from_db(&locked);
            token
        });
        let api = ApiBridge::new(state.locale);
        state.api_base_url = api.base_url();
        state.theme.apply_to_kit(cx);

        let form = QuickEntryForm {
            source_wallet_id: state.active_wallets().first().map(|w| w.id),
            destination_wallet_id: state.active_wallets().get(1).map(|w| w.id),
            ..Default::default()
        };

        let locale = state.locale;
        let auth_inputs = AuthInputs::new(locale, window, cx);
        let onboarding_inputs = OnboardingInputs::new(locale, window, cx);
        let navbar_inputs = NavbarInputs::new(locale, window, cx);
        let quick_entry_inputs = QuickEntryInputs::new(window, cx);
        let entity_modal_inputs = EntityModalInputs::new(locale, window, cx);
        let money_category_inputs = MoneyCategoryInputs::new(locale, window, cx);
        let money_inputs = MoneyScreenInputs::new(locale, window, cx);
        let settings_inputs = SettingsScreenInputs::new(locale, window, cx);
        let root_focus = cx.focus_handle();
        root_focus.focus(window, cx);

        let initial_width = hooks::use_mobile::viewport_width(window);
        let initial_mobile = hooks::use_mobile::is_mobile(window);
        if initial_mobile
            || (initial_width > 0.0 && !window_state::should_auto_expand_sidebar(initial_width))
        {
            state.sidebar_open = false;
        }
        let mut last_auto_expand = if initial_width > 0.0 {
            window_state::should_auto_expand_sidebar(initial_width)
        } else {
            true
        };
        let mut last_bucket = (
            (initial_width as i32) / 16,
            (hooks::use_mobile::viewport_height(window) as i32) / 16,
        );
        let mut last_mobile = initial_mobile;
        let viewport_sub = hooks::use_mobile::observe_viewport(
            window,
            cx,
            move |this, metrics, #[allow(unused_variables)] window, cx| {
                let next_width = f32::from(metrics.size.width);
                let next_bucket = (
                    (next_width as i32) / 16,
                    (f32::from(metrics.size.height) as i32) / 16,
                );
                let now_mobile = metrics.is_mobile();
                let mut changed = false;
                this.last_viewport_width = next_width;

                if this.state.safe_area != metrics.safe_area {
                    this.state.update_safe_area(metrics.safe_area);
                    changed = true;
                }
                if now_mobile != last_mobile {
                    last_mobile = now_mobile;
                    this.is_mobile_viewport = now_mobile;
                    if now_mobile && this.state.sidebar_open {
                        this.state.sidebar_open = false;
                    } else if !now_mobile && !this.state.sidebar_pinned && next_width > 0.0 {
                        let auto_expand = window_state::should_auto_expand_sidebar(next_width);
                        last_auto_expand = auto_expand;
                        this.state.sidebar_open = auto_expand;
                    }
                    changed = true;
                } else if !now_mobile && !this.state.sidebar_pinned && next_width > 0.0 {
                    let auto_expand = window_state::should_auto_expand_sidebar(next_width);
                    if auto_expand != last_auto_expand {
                        last_auto_expand = auto_expand;
                        if this.state.sidebar_open != auto_expand {
                            this.state.sidebar_open = auto_expand;
                            changed = true;
                        }
                    }
                }
                if next_bucket != last_bucket {
                    last_bucket = next_bucket;
                    changed = true;
                }

                #[cfg(feature = "native")]
                if this.record_window_bounds(window, cx) {
                    changed = true;
                }

                if changed {
                    cx.notify();
                }
            },
        );

        let appearance_sub = cx.observe_window_appearance(window, |this, window, cx| {
            if this.sync_system_appearance(window, cx) {
                cx.notify();
            }
        });

        #[allow(unused_mut)]
        let mut view = Self {
            state,
            db,
            api,
            quick_entry_form: form,
            sms_capture: sms_capture::SmsCaptureState::default(),
            auth_inputs,
            onboarding_inputs,
            navbar_inputs,
            quick_entry_inputs,
            entity_modal_inputs,
            money_category_inputs,
            money_inputs,
            settings_inputs,
            root_focus,
            is_mobile_viewport: initial_mobile,
            last_viewport_width: initial_width,
            #[cfg(not(target_arch = "wasm32"))]
            _realtime_handle: None,
            #[cfg(not(target_arch = "wasm32"))]
            _realtime_task: None,
            #[cfg(not(target_arch = "wasm32"))]
            _offline_sync_task: None,
            #[cfg(feature = "native")]
            shared_window_state,
            #[cfg(feature = "native")]
            _window_state_save_task: None,
            toast_scheduled_id: 0,
            _toast_timer_task: None,
            _viewport_sub: viewport_sub,
            _appearance_sub: appearance_sub,
            _updater_activation_sub: None,
            _updater_poll_task: None,
            _updater_action_task: None,
            _updater_progress_task: None,
            #[cfg(feature = "native")]
            _updater_cancel_tx: None,
            #[cfg(all(target_os = "android", feature = "native"))]
            _android_ui_task: None,
        };

        #[cfg(feature = "native")]
        {
            let _ = view.record_window_bounds(window, cx);
        }

        let _ = view.sync_system_appearance(window, cx);
        #[cfg(not(target_arch = "wasm32"))]
        {
            crate::safe_area::platform::set_system_bars_contrast(
                view.state.theme_mode != ThemeMode::Dark,
            );
            if let Some(token) = restored_token {
                view.verify_restored_session(token, cx);
            }
            view.apply_pending_notification_deep_link(cx);
            view.load_sms_capture_from_db();
            view.apply_pending_sms_launch_action(window, cx);
        }
        view.init_updater(window, cx);
        #[cfg(all(target_os = "android", feature = "native"))]
        {
            view._android_ui_task = Some(view.spawn_android_ui_listener(cx));
        }
        view
    }

    #[cfg(feature = "native")]
    fn record_window_bounds(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        if cfg!(target_os = "android") {
            return false;
        }
        let Some(ref shared) = self.shared_window_state else {
            return false;
        };
        let bounds = window.bounds();
        let is_maximized = window.is_maximized();
        let is_fullscreen = window.is_fullscreen();

        let changed = shared
            .lock()
            .map(|mut locked| locked.update_from_bounds(bounds, is_maximized, is_fullscreen))
            .unwrap_or(false);

        if changed {
            let state_arc = Arc::clone(shared);
            self._window_state_save_task = Some(cx.spawn(async move |_, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(
                        window_state::WINDOW_STATE_SAVE_DEBOUNCE_MS,
                    ))
                    .await;
                if let Ok(snapshot) = state_arc.lock().map(|s| s.clone()) {
                    let _ = window_state::save_window_state(&snapshot);
                }
            }));
        }

        changed
    }

    pub fn select_screen(&mut self, screen: Screen, cx: &mut Context<Self>) {
        let should_mark_notifications_read = self.state.current_screen == Screen::Notifications
            && screen != Screen::Notifications
            && self.state.has_unread_notifications();
        self.state.select_screen(screen);
        if should_mark_notifications_read {
            self.mark_all_notifications_read_backend(cx);
        }
        if self.is_mobile_viewport {
            self.state.sidebar_open = false;
        }
        if screen != Screen::Terms {
            self.persist_navigation();
        }
        cx.notify();
    }

    pub fn open_terms_screen(&mut self, cx: &mut Context<Self>) {
        self.state.open_terms_screen();
        self.select_screen(Screen::Terms, cx);
    }

    pub fn close_terms_screen(&mut self, cx: &mut Context<Self>) {
        let screen = self.state.close_terms_screen();
        self.select_screen(screen, cx);
    }

    pub fn toggle_auth_mode(&mut self, cx: &mut Context<Self>) {
        let next = if self.state.auth_view_mode == AuthViewMode::Register {
            AuthViewMode::Login
        } else {
            AuthViewMode::Register
        };
        self.set_auth_view_mode(next, cx);
    }

    pub fn set_onboarding_step(
        &mut self,
        step: OnboardingStep,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.is_busy {
            return;
        }
        self.state.onboarding_step = step;
        self.persist_navigation();
        if step == OnboardingStep::JoinFamily {
            self.onboarding_inputs.focus_join_code(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn persist_navigation(&self) {
        if self.state.current_screen == Screen::Terms {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(ref db) = self.db
            && let Ok(locked) = db.lock()
        {
            self.state.save_navigation_to_db(&locked);
        }
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.state.sidebar_open = !self.state.sidebar_open;
        if !self.is_mobile_viewport && self.last_viewport_width > 0.0 {
            let expected = window_state::should_auto_expand_sidebar(self.last_viewport_width);
            self.state.sidebar_pinned = self.state.sidebar_open != expected;
        }
        cx.notify();
    }

    pub fn set_families_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.state.families_menu_open != open {
            self.state.families_menu_open = open;
            if open {
                self.state.user_menu_open = false;
            }
            cx.notify();
        }
    }

    pub fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.command_query.clear();
        self.state.show_command_palette = true;
        self.state.families_menu_open = false;
        self.state.user_menu_open = false;
        self.navbar_inputs
            .reset_and_focus(self.state.locale, window, cx);
        cx.notify();
    }

    pub fn set_command_palette_open(
        &mut self,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if open {
            self.open_command_palette(window, cx);
        } else if self.state.show_command_palette {
            self.state.show_command_palette = false;
            cx.notify();
        }
    }

    pub fn toggle_notifications(&mut self, cx: &mut Context<Self>) {
        let target = if self.state.current_screen == Screen::Notifications {
            self.state.close_notifications_screen()
        } else {
            Screen::Notifications
        };
        self.select_screen(target, cx);
    }

    pub fn toggle_money_group(&mut self, cx: &mut Context<Self>) {
        self.state.money_expanded = !self.state.money_expanded;
        cx.notify();
    }

    pub fn set_user_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.state.user_menu_open != open {
            self.state.user_menu_open = open;
            if open {
                self.state.families_menu_open = false;
            }
            cx.notify();
        }
    }

    pub fn mark_all_notifications_read(&mut self, cx: &mut Context<Self>) {
        self.state.mark_all_notifications_as_read();
        self.mark_all_notifications_read_backend(cx);
        cx.notify();
    }

    pub fn dismiss_toast(&mut self, cx: &mut Context<Self>) {
        self.state.clear_toast();
        self._toast_timer_task = None;
        cx.notify();
    }

    fn sync_toast_timer(&mut self, cx: &mut Context<Self>) {
        if self.state.toast_message.is_none() {
            self._toast_timer_task = None;
            return;
        }
        let target_id = self.state.toast_id;
        if self.toast_scheduled_id == target_id {
            return;
        }
        self.toast_scheduled_id = target_id;
        self._toast_timer_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TOAST_DURATION).await;
            let _ = this.update(cx, |this, cx| {
                if this.state.toast_id == target_id && this.state.toast_message.is_some() {
                    this.state.clear_toast();
                    cx.notify();
                }
            });
        }));
    }

    pub fn copy_to_clipboard(&mut self, text: String, feedback: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
        self.state.set_toast(feedback, false);
        cx.notify();
    }

    fn handle_root_key_down(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mods = &ev.keystroke.modifiers;
        let is_f11 = ev.keystroke.key.eq_ignore_ascii_case("f11")
            && !mods.control
            && !mods.platform
            && !mods.alt;
        let is_alt_enter = mods.alt
            && ev.keystroke.key.eq_ignore_ascii_case("enter")
            && !mods.control
            && !mods.platform;
        if is_f11 || is_alt_enter {
            window.toggle_fullscreen();
            cx.notify();
            return;
        }

        let is_protected = !matches!(
            self.state.current_screen,
            Screen::Auth | Screen::Onboarding | Screen::Terms
        );
        if is_protected && (mods.platform || mods.control) {
            if ev.keystroke.key.eq_ignore_ascii_case("k") {
                let next = !self.state.show_command_palette;
                self.set_command_palette_open(next, window, cx);
            } else if ev.keystroke.key.eq_ignore_ascii_case("b") {
                self.toggle_sidebar(cx);
            }
        }
    }

    fn render_active_screen(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let theme = &self.state.theme;
        match self.state.current_screen {
            Screen::Auth => screens::AuthScreen::render(
                "screen-auth",
                &self.state,
                &self.auth_inputs,
                theme,
                window,
                cx,
            )
            .into_any_element(),
            Screen::Onboarding => screens::OnboardingScreen::render(
                "screen-onboarding",
                &self.state,
                &self.onboarding_inputs,
                theme,
                window,
                cx,
            )
            .into_any_element(),
            Screen::Dashboard => screens::DashboardScreen::render(
                "screen-dashboard",
                &self.state,
                self.sms_capture.pending.len(),
                theme,
                window,
                cx,
            )
            .into_any_element(),
            Screen::Transactions => screens::TransactionsScreen::render(
                "screen-txs",
                &self.state,
                &self.money_inputs,
                &self.money_category_inputs,
                theme,
                window,
                cx,
            )
            .into_any_element(),
            Screen::Reports => {
                screens::ReportViewScreen::render("screen-reports", &self.state, theme, window, cx)
                    .into_any_element()
            }
            Screen::Projects => {
                screens::ProjectsScreen::render("screen-projects", &self.state, theme, window, cx)
                    .into_any_element()
            }
            Screen::Loans => screens::LoansScreen::render("screen-loans", &self.state, theme, cx)
                .into_any_element(),
            Screen::Plans => {
                screens::FuturePlansScreen::render("screen-plans", &self.state, theme, cx)
                    .into_any_element()
            }
            Screen::Notifications => screens::NotificationsScreen::render(
                "screen-notifications",
                &self.state,
                theme,
                window,
                cx,
            )
            .into_any_element(),
            Screen::Members => {
                screens::MembersScreen::render("screen-members", &self.state, theme, window, cx)
                    .into_any_element()
            }
            Screen::Settings => screens::SettingsScreen::render(
                "screen-settings",
                &self.state,
                &self.sms_capture,
                &self.settings_inputs,
                &self.onboarding_inputs,
                theme,
                window,
                cx,
            )
            .into_any_element(),
            Screen::Terms => screens::TermsScreen::render("screen-terms", &self.state, theme, cx)
                .into_any_element(),
        }
    }

    fn render_mobile_sidebar_drawer(
        &self,
        theme: &theme::SemanticTheme,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        DialogPortal::new().priority(15).child(
            div()
                .id("mobile-sidebar-backdrop")
                .occlude()
                .absolute()
                .inset_0()
                .bg(gpui_kit::black().opacity(0.55))
                .flex()
                .flex_row()
                .pt(self.state.safe_area.top_px())
                .pb(self.state.safe_area.total_bottom_px())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.sidebar_open = false;
                    cx.notify();
                }))
                .child(
                    div()
                        .h_full()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .child(components::Sidebar::render(
                            "app-mobile-sidebar",
                            &self.state,
                            theme,
                            cx,
                        )),
                ),
        )
    }

    fn render_toast(
        &self,
        theme: &theme::SemanticTheme,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        let (msg, is_error) = self.state.toast_message.as_ref()?;
        let border = if *is_error {
            theme.expense_color
        } else {
            theme.income_color
        };

        Some(
            ToastPortal::new().priority(25).child(
                ToastViewport::new().safe_area(self.state.safe_area).child(
                    Toast::new("app-toast-container")
                        .border_color(border)
                        .theme(theme)
                        .child(
                            ToastContent::new()
                                .p(px(12.0))
                                .child(
                                    ToastIcon::new(if *is_error {
                                        ToastType::Error
                                    } else {
                                        ToastType::Success
                                    })
                                    .theme(theme),
                                )
                                .child(
                                    ToastTitle::new(msg.clone())
                                        .min_w_0()
                                        .flex_1()
                                        .text_xs()
                                        .theme(theme),
                                )
                                .child(ToastClose::new("app-toast-dismiss").theme(theme).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.dismiss_toast(cx);
                                    }),
                                )),
                        ),
                ),
            ),
        )
    }
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(target_os = "android")]
        self.state
            .update_safe_area(crate::safe_area::platform::query_system_window_insets());
        crate::safe_area::platform::set_android_back_available(self.has_android_back_target());
        self.sync_toast_timer(cx);
        self.money_inputs
            .sync_locale_if_needed(self.state.locale, window, cx);
        self.settings_inputs
            .sync_locale_if_needed(self.state.locale, window, cx);
        if self.state.settings_inputs_dirty {
            self.state.settings_inputs_dirty = false;
            self.sync_settings_drafts_and_inputs(window, cx);
        }
        if self.state.pending_auth_clear_passwords {
            self.state.pending_auth_clear_passwords = false;
            self.auth_inputs.clear_passwords(window, cx);
            self.state.auth_password.clear();
            self.state.auth_confirm_password.clear();
        }
        if self.state.pending_onboarding_inputs_clear {
            self.state.pending_onboarding_inputs_clear = false;
            self.onboarding_inputs.clear_all(window, cx);
        }
        if let Some(prefill_name) = self.state.pending_auth_full_name_prefill.take() {
            self.auth_inputs
                .full_name
                .update(cx, |input, cx| input.set_value(&prefill_name, window, cx));
            self.state.auth_full_name = prefill_name;
        }
        if let Some(focus_field) = self.state.pending_auth_focus.take() {
            self.auth_inputs.focus_field(focus_field, window, cx);
        }
        let is_mobile = hooks::use_mobile::is_mobile(window);
        self.is_mobile_viewport = is_mobile;

        let theme = self.state.theme.clone();
        let show_titlebar =
            components::titlebar::is_desktop_titlebar_enabled() && !window.is_fullscreen();
        let is_maximized = window.is_maximized();

        let screen_element = self.render_active_screen(window, cx);
        let banner_max_w = update_banner_max_width(self.state.current_screen);
        let show_public_shell =
            matches!(self.state.current_screen, Screen::Auth | Screen::Onboarding)
                || (self.state.current_screen == Screen::Terms
                    && self.state.terms_return_screen == Some(Screen::Auth));
        let body_element =
            if show_public_shell {
                div()
                    .id("public-app-shell")
                    .flex()
                    .flex_col()
                    .w_full()
                    .h_full()
                    .bg(theme.bg_canvas)
                    .font_family(theme.font_family)
                    .relative()
                    .children(updater::ui::UpdateBanner::render(
                        "public-update-banner",
                        &self.state.updater.status,
                        self.state.locale,
                        &theme,
                        updater::ui::UpdateBannerPlacement::new(
                            self.state.safe_area,
                            true,
                            banner_max_w,
                        ),
                        window,
                        cx,
                    ))
                    .child(screen_element)
                    .children(self.render_toast(&theme, cx))
                    .into_any_element()
            } else {
                let hide_navbar = is_mobile && self.state.current_screen == Screen::Settings;
                div()
                    .id("protected-app-shell")
                    .flex()
                    .flex_row()
                    .w_full()
                    .h_full()
                    .bg(theme.bg_canvas)
                    .font_family(theme.font_family)
                    .relative()
                    .children((!is_mobile && self.state.sidebar_open).then(|| {
                        components::Sidebar::render("app-sidebar", &self.state, &theme, cx)
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .relative()
                            .children((!hide_navbar).then(|| {
                                components::Navbar::render(
                                    "app-navbar",
                                    &self.state,
                                    is_mobile,
                                    &theme,
                                    cx,
                                )
                            }))
                            .children(
                                (!hide_navbar)
                                    .then(|| {
                                        updater::ui::UpdateBanner::render(
                                            "app-update-banner",
                                            &self.state.updater.status,
                                            self.state.locale,
                                            &theme,
                                            updater::ui::UpdateBannerPlacement::new(
                                                self.state.safe_area,
                                                false,
                                                banner_max_w,
                                            ),
                                            window,
                                            cx,
                                        )
                                    })
                                    .flatten(),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .w_full()
                                    .min_h_0()
                                    .overflow_hidden()
                                    .child(screen_element),
                            )
                            .children((is_mobile && self.state.safe_area.ime_height <= 20.0).then(
                                || {
                                    components::AppFooter::render(
                                        "app-mobile-footer",
                                        &self.state,
                                        &theme,
                                        cx,
                                    )
                                },
                            )),
                    )
                    .children(
                        (is_mobile && self.state.sidebar_open)
                            .then(|| self.render_mobile_sidebar_drawer(&theme, cx)),
                    )
                    .child(components::Navbar::render_command_dialog(
                        "app-command-dialog",
                        &self.state,
                        &self.navbar_inputs,
                        &theme,
                        cx,
                    ))
                    .children(if self.sms_capture.show_inbox_sheet {
                        Some(components::money::SmsInboxSheet::render(
                            "app-sms-inbox-sheet",
                            &self.sms_capture.pending,
                            !self.state.families.is_empty(),
                            self.state.locale,
                            &theme,
                            window,
                            cx,
                        ))
                    } else {
                        None
                    })
                    .children(if self.state.show_quick_entry {
                        let wallets = self.state.active_wallets();
                        let is_family = self.state.active_scope.is_family();
                        Some(QuickEntryDialog::render(
                            "app-quick-entry-dialog",
                            &self.state,
                            &self.quick_entry_form,
                            &self.quick_entry_inputs,
                            &self.money_category_inputs,
                            wallets,
                            is_family,
                            self.state.is_busy,
                            self.state.locale,
                            &theme,
                            cx,
                        ))
                    } else {
                        None
                    })
                    .children(self.state.active_modal.as_ref().map(|modal| {
                        EntityModalDialog::render(
                            "app-entity-modal-dialog",
                            modal,
                            &self.state,
                            &self.entity_modal_inputs,
                            &theme,
                            cx,
                        )
                    }))
                    .children(self.render_toast(&theme, cx))
                    .into_any_element()
            };

        div()
            .id("app-root-shell")
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(Self::handle_root_key_down))
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            .rounded_none()
            .children(show_titlebar.then(|| {
                components::TitleBar::render(
                    "app-desktop-titlebar",
                    &self.state,
                    &theme,
                    is_maximized,
                )
            }))
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .overflow_hidden()
                    .child(body_element),
            )
            .children(updater::ui::MandatoryUpdateDialog::render(
                "app-mandatory-update-dialog",
                &self.state.updater.status,
                self.state.locale,
                &theme,
                cx,
            ))
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_realtime_listener(
    ws_url: String,
    token: String,
) -> (
    RealtimeHandle,
    tokio::sync::mpsc::UnboundedReceiver<RealtimeEvent>,
) {
    RealtimeClient::connect(ws_url, token)
}
