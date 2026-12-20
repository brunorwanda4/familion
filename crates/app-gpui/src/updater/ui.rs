use gpui_kit::{
    Context, ElementId, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px,
};
use umuryango_i18n::{Locale, t, t_args};

use crate::RootView;
use crate::common::{
    Alert, AlertAction, AlertDescription, AlertTitle, AlertVariant, Badge, Button, ButtonSize,
    ButtonVariant, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader,
    DialogTitle, Progress, ProgressValue,
};
use crate::components::icon::AppIcon;
use crate::hooks::use_mobile::{MOBILE_BREAKPOINT, viewport_width};
use crate::safe_area::SafeAreaInsets;
use crate::theme::SemanticTheme;

use super::UpdateStatus;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpdateBannerPlacement {
    pub safe_area: SafeAreaInsets,
    pub include_top_safe_area: bool,
    pub max_width_px: f32,
}

impl UpdateBannerPlacement {
    pub const fn new(
        safe_area: SafeAreaInsets,
        include_top_safe_area: bool,
        max_width_px: f32,
    ) -> Self {
        Self {
            safe_area,
            include_top_safe_area,
            max_width_px,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpdateBannerLayout {
    pub is_mobile: bool,
    pub pad_top: f32,
    pub pad_bottom: f32,
    pub pad_left: f32,
    pub pad_right: f32,
    pub max_width: f32,
}

impl UpdateBannerLayout {
    pub fn compute(raw_vw: f32, placement: UpdateBannerPlacement) -> Self {
        let is_mobile = if raw_vw > 0.0 {
            raw_vw < MOBILE_BREAKPOINT
        } else {
            gpui_kit::is_mobile()
        };
        let h_pad = if is_mobile { 12.0 } else { 24.0 };
        let top_safe = if placement.include_top_safe_area {
            placement.safe_area.top
        } else {
            0.0
        };
        let v_top = if is_mobile { 10.0 } else { 12.0 };
        let v_bottom = if placement.include_top_safe_area {
            8.0
        } else {
            4.0
        };
        Self {
            is_mobile,
            pad_top: top_safe + v_top,
            pad_bottom: v_bottom,
            pad_left: h_pad + placement.safe_area.left,
            pad_right: h_pad + placement.safe_area.right,
            max_width: placement.max_width_px,
        }
    }
}

fn banner_cancel_button(locale: Locale, theme: &SemanticTheme, cx: &Context<RootView>) -> Button {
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
    pub fn is_visible(status: &UpdateStatus) -> bool {
        !status.is_mandatory()
            && !matches!(
                status,
                UpdateStatus::Idle | UpdateStatus::Checking | UpdateStatus::UpToDate { .. }
            )
    }

    pub fn render(
        id: impl Into<ElementId>,
        status: &UpdateStatus,
        locale: Locale,
        theme: &SemanticTheme,
        placement: UpdateBannerPlacement,
        window: &Window,
        cx: &Context<RootView>,
    ) -> Option<impl IntoElement> {
        if !Self::is_visible(status) {
            return None;
        }

        let layout = UpdateBannerLayout::compute(viewport_width(window), placement);

        let alert = match status {
            UpdateStatus::Idle | UpdateStatus::Checking | UpdateStatus::UpToDate { .. } => {
                return None;
            }
            UpdateStatus::Available { version, .. } => {
                let title = t_args(
                    locale,
                    "updater.update_available",
                    &[("version", version.as_str())],
                );
                let install_lbl = t(locale, "updater.install_now");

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
                    .child(AlertTitle::new(title))
            }
            UpdateStatus::Downloading { progress, .. } => {
                let pct = (progress * 100.0).clamp(0.0, 100.0);
                let pct_text = format!("{:.0}", pct);
                let msg = t_args(
                    locale,
                    "updater.downloading_progress",
                    &[("progress", pct_text.as_str())],
                );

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
                    )
            }
            UpdateStatus::Verifying { .. } => Alert::new()
                .accent_bar(false)
                .icon(AppIcon::SyncPending)
                .theme(theme)
                .child(AlertTitle::new(t(locale, "updater.verifying_checksum"))),
            UpdateStatus::Installing { .. } => Alert::new()
                .accent_bar(false)
                .icon(AppIcon::SyncPending)
                .theme(theme)
                .child(AlertTitle::new(t(locale, "updater.installing_update"))),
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

                Alert::new()
                    .accent_bar(false)
                    .icon(AppIcon::Check)
                    .action(action)
                    .theme(theme)
                    .child(AlertTitle::new(msg))
            }
            UpdateStatus::Failed { error, .. } => {
                let err_text = t_args(
                    locale,
                    "updater.update_failed_retry",
                    &[("error", error.as_str())],
                );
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
                    )
            }
        };

        Some(
            div()
                .id(id)
                .w_full()
                .flex_shrink_0()
                .pt(px(layout.pad_top))
                .pb(px(layout.pad_bottom))
                .pl(px(layout.pad_left))
                .pr(px(layout.pad_right))
                .child(
                    div()
                        .w_full()
                        .max_w(px(layout.max_width))
                        .mx_auto()
                        .child(alert),
                ),
        )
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

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::{UpdateBanner, UpdateBannerLayout, UpdateBannerPlacement};
    use crate::safe_area::SafeAreaInsets;
    use crate::updater::UpdateStatus;

    fn sample_available(is_mandatory: bool) -> UpdateStatus {
        UpdateStatus::Available {
            version: "0.1.2".to_string(),
            build_number: 2,
            download_url: "https://example.com/app.apk".to_string(),
            sha256_checksum: "abc".to_string(),
            is_mandatory,
            release_notes: String::new(),
        }
    }

    #[test]
    fn banner_visibility_respects_status_and_mandatory_flag() {
        assert!(!UpdateBanner::is_visible(&UpdateStatus::Idle));
        assert!(!UpdateBanner::is_visible(&UpdateStatus::Checking));
        assert!(!UpdateBanner::is_visible(&UpdateStatus::UpToDate {
            checked_at: Utc::now(),
        }));
        assert!(UpdateBanner::is_visible(&sample_available(false)));
        assert!(!UpdateBanner::is_visible(&sample_available(true)));
    }

    #[test]
    fn banner_layout_clears_mobile_status_bar_when_topmost() {
        let insets = SafeAreaInsets::new(32.0, 24.0, 8.0, 8.0);
        let top_banner =
            UpdateBannerLayout::compute(390.0, UpdateBannerPlacement::new(insets, true, 520.0));
        assert!(top_banner.is_mobile);
        assert_eq!(top_banner.pad_top, 42.0);
        assert_eq!(top_banner.pad_bottom, 8.0);
        assert_eq!(top_banner.pad_left, 20.0);
        assert_eq!(top_banner.pad_right, 20.0);
        assert_eq!(top_banner.max_width, 520.0);

        let below_header =
            UpdateBannerLayout::compute(390.0, UpdateBannerPlacement::new(insets, false, 720.0));
        assert!(below_header.is_mobile);
        assert_eq!(below_header.pad_top, 10.0);
        assert_eq!(below_header.pad_bottom, 4.0);
        assert_eq!(below_header.pad_left, 20.0);
        assert_eq!(below_header.pad_right, 20.0);
    }

    #[test]
    fn banner_layout_applies_desktop_page_margins() {
        let desktop = UpdateBannerLayout::compute(
            1280.0,
            UpdateBannerPlacement::new(SafeAreaInsets::zero(), false, 1440.0),
        );
        assert!(!desktop.is_mobile);
        assert_eq!(desktop.pad_top, 12.0);
        assert_eq!(desktop.pad_bottom, 4.0);
        assert_eq!(desktop.pad_left, 24.0);
        assert_eq!(desktop.pad_right, 24.0);
        assert_eq!(desktop.max_width, 1440.0);
    }
}
