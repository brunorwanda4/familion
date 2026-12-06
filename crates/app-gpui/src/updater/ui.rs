use gpui_kit::{
    Context, ElementId, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
};
use umuryango_i18n::{Locale, t, t_args};

use crate::RootView;
use crate::common::{
    Alert, AlertAction, AlertDescription, AlertTitle, AlertVariant, Badge, Button, ButtonSize,
    ButtonVariant, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader,
    DialogTitle, Progress, ProgressValue,
};
use crate::components::icon::AppIcon;
use crate::theme::SemanticTheme;

use super::UpdateStatus;

fn banner_cancel_button(
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> Button {
    Button::new("updater-banner-cancel-btn")
        .variant(ButtonVariant::Outline)
        .size(ButtonSize::Xs)
        .icon_start(AppIcon::Close)
        .label(t(locale, "common.cancel"))
        .theme(theme)
        .on_click(cx.listener(|this, _, _, cx| {
            this.cancel_update(cx);
        }))
}

pub struct UpdateBanner;

impl UpdateBanner {
    pub fn render(
        id: impl Into<ElementId>,
        status: &UpdateStatus,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> Option<impl IntoElement> {
        if status.is_mandatory() {
            return None;
        }

        match status {
            UpdateStatus::Idle | UpdateStatus::Checking | UpdateStatus::UpToDate { .. } => None,
            UpdateStatus::Available { version, .. } => {
                let title = t_args(
                    locale,
                    "updater.update_available",
                    &[("version", version.as_str())],
                );
                let install_lbl = t(locale, "updater.install_now");

                Some(
                    div().id(id).w_full().child(
                        Alert::new()
                            .variant(AlertVariant::Default)
                            .accent_bar(false)
                            .icon(AppIcon::UpdateAvailable)
                            .action(
                                AlertAction::new()
                                    .child(banner_cancel_button(locale, theme, cx))
                                    .child(
                                        Button::new("updater-banner-install-btn")
                                            .variant(ButtonVariant::Default)
                                            .size(ButtonSize::Xs)
                                            .icon_start(AppIcon::Download)
                                            .label(install_lbl)
                                            .theme(theme)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.start_binary_update(cx);
                                            })),
                                    ),
                            )
                            .theme(theme)
                            .child(AlertTitle::new(title)),
                    ),
                )
            }
            UpdateStatus::Downloading { progress, .. } => {
                let pct = (progress * 100.0).clamp(0.0, 100.0);
                let pct_text = format!("{:.0}", pct);
                let msg = t_args(
                    locale,
                    "updater.downloading_progress",
                    &[("progress", pct_text.as_str())],
                );

                Some(
                    div().id(id).w_full().child(
                        Alert::new()
                            .accent_bar(false)
                            .icon(AppIcon::SyncPending)
                            .action(AlertAction::new().child(banner_cancel_button(locale, theme, cx)))
                            .theme(theme)
                            .child(AlertTitle::new(msg))
                            .child(
                                Progress::new(pct)
                                    .theme(theme)
                                    .child(ProgressValue::new(format!("{pct_text}%")).theme(theme)),
                            ),
                    ),
                )
            }
            UpdateStatus::Verifying { .. } => Some(
                div().id(id).w_full().child(
                    Alert::new()
                        .accent_bar(false)
                        .icon(AppIcon::SyncPending)
                        .theme(theme)
                        .child(AlertTitle::new(t(locale, "updater.verifying_checksum"))),
                ),
            ),
            UpdateStatus::Installing { .. } => Some(
                div().id(id).w_full().child(
                    Alert::new()
                        .accent_bar(false)
                        .icon(AppIcon::SyncPending)
                        .theme(theme)
                        .child(AlertTitle::new(t(locale, "updater.installing_update"))),
                ),
            ),
            UpdateStatus::ReadyToRestart {
                version,
                is_android,
                ..
            } => {
                let msg = if *is_android {
                    t_args(
                        locale,
                        "updater.tap_to_install_android",
                        &[("version", version.as_str())],
                    )
                } else {
                    t_args(
                        locale,
                        "updater.restart_to_apply",
                        &[("version", version.as_str())],
                    )
                };

                let action = if *is_android {
                    AlertAction::new()
                        .child(banner_cancel_button(locale, theme, cx))
                        .child(
                            Button::new("updater-banner-android-install-btn")
                                .variant(ButtonVariant::Default)
                                .size(ButtonSize::Xs)
                                .icon_start(AppIcon::Download)
                                .label(t(locale, "updater.install_now"))
                                .theme(theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_binary_update(cx);
                                })),
                        )
                } else {
                    AlertAction::new().child(
                        Badge::new(t(locale, "updater.restart_now"))
                            .secondary()
                            .px(px(8.0))
                            .py(px(3.0))
                            .theme(theme),
                    )
                };

                Some(
                    div().id(id).w_full().child(
                        Alert::new()
                            .accent_bar(false)
                            .icon(AppIcon::Check)
                            .action(action)
                            .theme(theme)
                            .child(AlertTitle::new(msg)),
                    ),
                )
            }
            UpdateStatus::Failed { error, .. } => {
                let err_text = t_args(
                    locale,
                    "updater.update_failed_retry",
                    &[("error", error.as_str())],
                );
                Some(
                    div().id(id).w_full().child(
                        Alert::new()
                            .destructive()
                            .accent_bar(false)
                            .icon(AppIcon::Error)
                            .action(
                                AlertAction::new()
                                    .child(banner_cancel_button(locale, theme, cx))
                                    .child(
                                        Button::new("updater-banner-retry-btn")
                                            .variant(ButtonVariant::Outline)
                                            .size(ButtonSize::Xs)
                                            .label(t(locale, "updater.retry"))
                                            .theme(theme)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.check_for_updates(true, cx);
                                            })),
                                    ),
                            )
                            .theme(theme)
                            .child(
                                AlertDescription::new(err_text)
                                    .destructive(true)
                                    .theme(theme),
                            ),
                    ),
                )
            }
        }
    }
}

pub struct MandatoryUpdateDialog;

impl MandatoryUpdateDialog {
    pub fn render(
        id: impl Into<ElementId>,
        status: &UpdateStatus,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> Option<impl IntoElement> {
        if !status.is_mandatory() {
            return None;
        }

        let (desc_text, progress_pct, action_btn) = match status {
            UpdateStatus::Available {
                version,
                release_notes,
                ..
            } => {
                let base = t_args(
                    locale,
                    "updater.update_available",
                    &[("version", version.as_str())],
                );
                let body = if release_notes.trim().is_empty() {
                    format!("{base} — {}", t(locale, "updater.mandatory_desc"))
                } else {
                    format!("{base}\n{release_notes}")
                };
                let btn = Button::new("mandatory-update-install-btn")
                    .variant(ButtonVariant::Default)
                    .size(ButtonSize::Default)
                    .icon_start(AppIcon::Download)
                    .label(t(locale, "updater.install_now"))
                    .theme(theme)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.start_binary_update(cx);
                    }));
                (body, None, Some(btn))
            }
            UpdateStatus::Downloading { progress, .. } => {
                let pct = (progress * 100.0).clamp(0.0, 100.0);
                let pct_text = format!("{:.0}", pct);
                let msg = t_args(
                    locale,
                    "updater.downloading_progress",
                    &[("progress", pct_text.as_str())],
                );
                (msg, Some(pct), None)
            }
            UpdateStatus::Verifying { .. } => {
                (t(locale, "updater.verifying_checksum"), Some(100.0), None)
            }
            UpdateStatus::Installing { .. } => {
                (t(locale, "updater.installing_update"), Some(100.0), None)
            }
            UpdateStatus::ReadyToRestart {
                version,
                is_android,
                ..
            } => {
                let (msg, btn) = if *is_android {
                    let msg = t_args(
                        locale,
                        "updater.tap_to_install_android",
                        &[("version", version.as_str())],
                    );
                    let btn = Button::new("mandatory-update-android-install-btn")
                        .variant(ButtonVariant::Default)
                        .size(ButtonSize::Default)
                        .icon_start(AppIcon::Download)
                        .label(t(locale, "updater.install_now"))
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.start_binary_update(cx);
                        }));
                    (msg, Some(btn))
                } else {
                    let msg = t_args(
                        locale,
                        "updater.restart_to_apply",
                        &[("version", version.as_str())],
                    );
                    (msg, None)
                };
                (msg, Some(100.0), btn)
            }
            UpdateStatus::Failed { error, .. } => {
                let msg = t_args(
                    locale,
                    "updater.update_failed_retry",
                    &[("error", error.as_str())],
                );
                let btn = Button::new("mandatory-update-retry-btn")
                    .variant(ButtonVariant::Destructive)
                    .size(ButtonSize::Default)
                    .label(t(locale, "updater.retry"))
                    .theme(theme)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.start_binary_update(cx);
                    }));
                (msg, None, Some(btn))
            }
            _ => return None,
        };

        let mut content = DialogContent::new("mandatory-update-content")
            .show_close_button(false)
            .theme(theme)
            .child(
                DialogHeader::new()
                    .child(DialogTitle::new(t(locale, "updater.mandatory_title")).theme(theme))
                    .child(DialogDescription::new(desc_text).theme(theme)),
            );

        if let Some(pct) = progress_pct {
            content = content.child(
                Progress::new(pct)
                    .theme(theme)
                    .child(ProgressValue::new(format!("{:.0}%", pct)).theme(theme)),
            );
        }

        if let Some(btn) = action_btn {
            content = content.child(DialogFooter::new().theme(theme).child(btn));
        }

        Some(
            Dialog::new(id)
                .open(true)
                .dismiss_on_backdrop(false)
                .content(content),
        )
    }
}
