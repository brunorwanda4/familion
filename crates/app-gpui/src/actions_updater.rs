//! Self-Updater & Live OTA Check/Download Actions for `RootView`.

use chrono::Utc;
use gpui_kit::{Context, Window};
#[cfg(feature = "native")]
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::updater::UpdateStatus;
#[cfg(feature = "native")]
use crate::updater::is_newer_release;

#[cfg(feature = "native")]
use std::time::Duration;

#[cfg(feature = "native")]
#[derive(Debug, Clone, Copy)]
enum DownloadProgressEvent {
    Progress(f32),
    Verifying,
    Installing,
}

#[cfg(feature = "native")]
#[derive(Debug, Clone, Copy)]
enum BinaryInstallResult {
    Ready,
    #[cfg(target_os = "windows")]
    WindowsManualRequired,
    #[cfg(target_os = "android")]
    AndroidPermissionRequired,
}

#[cfg(feature = "native")]
enum BinaryUpdateOutcome {
    Completed(Result<BinaryInstallResult, String>),
    Cancelled,
}

impl RootView {
    /// Initializes background self-update cleanup, startup check, foreground return
    /// observer, and 5-minute background update polling.
    pub(crate) fn init_updater(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "windows")]
        crate::updater::windows::cleanup_old_executables();

        #[cfg(feature = "native")]
        {
            if let Some(ref db_arc) = self.db
                && let Ok(locked) = db_arc.lock()
            {
                let (cached_hash, cached_rules) =
                    crate::updater::checker::restore_cached_ota_from_db(&locked);
                self.state.updater.ota_bundle_hash = cached_hash;
                self.state.runtime_rules = cached_rules;
                self.state.updater.dismissed_release =
                    crate::updater::checker::restore_dismissed_release_from_db(&locked);
            }

            self.check_for_updates(false, cx);

            let activation_sub = cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.check_for_updates_if_stale(cx);
                }
            });
            self._updater_activation_sub = Some(activation_sub);

            let poll_task = cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_secs(300))
                        .await;
                    let keep_going = this
                        .update(cx, |this, cx| {
                            this.check_for_updates(false, cx);
                        })
                        .is_ok();
                    if !keep_going {
                        break;
                    }
                }
            });
            self._updater_poll_task = Some(poll_task);
        }

        #[cfg(not(feature = "native"))]
        let _ = (window, cx);
    }

    pub fn check_for_updates_if_stale(&mut self, cx: &mut Context<Self>) {
        let should_check = match self.state.updater.last_checked_at {
            None => true,
            Some(last) => (Utc::now() - last).num_seconds() >= 30,
        };
        if should_check {
            self.check_for_updates(false, cx);
        }
    }

    /// Cancels an active optional update download or dismisses the update banner.
    pub fn cancel_update(&mut self, cx: &mut Context<Self>) {
        if self.state.updater.status.is_mandatory() {
            return;
        }

        #[cfg(feature = "native")]
        {
            if let Some(tx) = self._updater_cancel_tx.take() {
                let _ = tx.send(());
            }
            self._updater_action_task = None;
            self._updater_progress_task = None;
        }

        self.state.updater.dismiss_current_update();
        #[cfg(feature = "native")]
        if let Some(ref db_arc) = self.db
            && let Ok(locked) = db_arc.lock()
        {
            crate::updater::checker::save_dismissed_release_to_db(
                &locked,
                self.state.updater.dismissed_release.as_ref(),
            );
        }
        cx.notify();
    }

    /// Queries `/api/v1/releases/latest` and GitHub Releases manifest, silently applies
    /// any hot-reloadable OTA bundle, and surfaces available Android/Windows binary updates.
    pub fn check_for_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
        #[cfg(not(feature = "native"))]
        {
            let _ = manual;
            self.state.updater.last_checked_at = Some(Utc::now());
            self.state.updater.status = UpdateStatus::UpToDate {
                checked_at: Utc::now(),
            };
            cx.notify();
        }

        #[cfg(feature = "native")]
        {
            if self.state.updater.status.is_busy() {
                return;
            }

            if manual {
                self.state.updater.dismissed_release = None;
                if let Some(ref db_arc) = self.db
                    && let Ok(locked) = db_arc.lock()
                {
                    crate::updater::checker::save_dismissed_release_to_db(&locked, None);
                }
            }

            self.state.updater.status = UpdateStatus::Checking;
            if manual {
                cx.notify();
            }

            let api_base = self.state.api_base_url.clone();
            let platform = self.state.updater.platform;
            let current_build = self.state.updater.current_build;
            let current_version = self.state.updater.current_version.clone();
            let current_ota_hash = self.state.updater.ota_bundle_hash.clone();
            let db_opt = self.db.clone();
            let api = self.api.clone();

            self._updater_action_task = Some(cx.spawn(async move |this, cx| {
                let res = api
                    .run(async move {
                        let outcome = crate::updater::checker::fetch_updates_combined(
                            &api_base,
                            platform,
                            current_build,
                            &current_version,
                            current_ota_hash.as_deref(),
                        )
                        .await?;

                        let ota_result = if outcome.release.has_ota_update {
                            let expected_hash = Some(outcome.release.ota_bundle_hash.as_str());
                            let res = match outcome.ota_bundle_url.as_deref() {
                                Some(bundle_url) => {
                                    crate::updater::checker::fetch_and_apply_ota_bundle_from_url(
                                        bundle_url,
                                        expected_hash,
                                        db_opt.as_ref(),
                                    )
                                    .await
                                }
                                None => {
                                    crate::updater::checker::fetch_and_apply_ota_bundle(
                                        &api_base,
                                        expected_hash,
                                        db_opt.as_ref(),
                                    )
                                    .await
                                }
                            };
                            Some(res)
                        } else {
                            None
                        };

                        Ok::<_, String>((outcome.release, ota_result))
                    })
                    .await;

                let _ = this.update(cx, |this, cx| {
                    let locale = this.state.locale;
                    match res {
                        Ok((latest, ota_result)) => {
                            this.state.updater.last_checked_at = Some(Utc::now());
                            let mut ota_applied = false;
                            if let Some(Ok((new_hash, new_rules))) = ota_result {
                                this.state.updater.ota_bundle_hash = Some(new_hash);
                                this.state.runtime_rules = new_rules;
                                ota_applied = true;
                            }

                            if latest.has_binary_update
                                && let Some(rel) = latest.latest_release
                                && is_newer_release(
                                    this.state.updater.current_build,
                                    &this.state.updater.current_version,
                                    rel.build_number,
                                    &rel.version_name,
                                )
                            {
                                let suppressed_by_dismiss = !manual
                                    && !rel.is_mandatory
                                    && this
                                        .state
                                        .updater
                                        .is_release_dismissed(&rel.version_name, rel.build_number);

                                this.state.updater.pending_release = Some(rel.clone());
                                if suppressed_by_dismiss {
                                    if matches!(this.state.updater.status, UpdateStatus::Checking) {
                                        this.state.updater.status = UpdateStatus::Idle;
                                    }
                                } else {
                                    if this.state.updater.dismissed_release.take().is_some()
                                        && let Some(ref db_arc) = this.db
                                        && let Ok(locked) = db_arc.lock()
                                    {
                                        crate::updater::checker::save_dismissed_release_to_db(
                                            &locked, None,
                                        );
                                    }
                                    let notes = if locale == Locale::Rw
                                        && !rel.release_notes_rw.is_empty()
                                    {
                                        rel.release_notes_rw.clone()
                                    } else {
                                        rel.release_notes_en.clone()
                                    };
                                    this.state.updater.status = UpdateStatus::Available {
                                        version: rel.version_name,
                                        build_number: rel.build_number,
                                        download_url: rel.download_url,
                                        sha256_checksum: rel.sha256,
                                        is_mandatory: rel.is_mandatory,
                                        release_notes: notes,
                                    };
                                }
                                if ota_applied {
                                    this.state
                                        .set_toast(t(locale, "updater.ota_applied"), false);
                                }
                            } else if ota_applied {
                                this.state.updater.status = UpdateStatus::UpToDate {
                                    checked_at: Utc::now(),
                                };
                                this.state
                                    .set_toast(t(locale, "updater.ota_applied"), false);
                            } else if manual {
                                this.state.updater.status = UpdateStatus::UpToDate {
                                    checked_at: Utc::now(),
                                };
                                this.state.set_toast(t(locale, "updater.up_to_date"), false);
                            } else if matches!(this.state.updater.status, UpdateStatus::Checking) {
                                this.state.updater.status = UpdateStatus::Idle;
                            }
                        }
                        Err(err) => {
                            if manual {
                                this.state.updater.status = UpdateStatus::Failed {
                                    error: err,
                                    is_mandatory: false,
                                };
                            } else if matches!(this.state.updater.status, UpdateStatus::Checking) {
                                this.state.updater.status = UpdateStatus::Idle;
                            }
                        }
                    }
                    cx.notify();
                });
            }));
        }
    }

    /// Downloads, SHA-256 verifies, and installs the pending platform binary update.
    pub fn start_binary_update(&mut self, cx: &mut Context<Self>) {
        #[cfg(not(feature = "native"))]
        {
            let _ = cx;
        }

        #[cfg(feature = "native")]
        {
            if matches!(
                self.state.updater.status,
                UpdateStatus::Downloading { .. }
                    | UpdateStatus::Verifying { .. }
                    | UpdateStatus::Installing { .. }
            ) {
                return;
            }

            let target = match &self.state.updater.status {
                UpdateStatus::Available {
                    version,
                    build_number,
                    download_url,
                    sha256_checksum,
                    is_mandatory,
                    release_notes,
                } if !download_url.trim().is_empty() => Some((
                    version.clone(),
                    *build_number,
                    download_url.clone(),
                    sha256_checksum.clone(),
                    *is_mandatory,
                    release_notes.clone(),
                )),
                _ => {
                    let locale = self.state.locale;
                    self.state.updater.pending_release.as_ref().map(|rel| {
                        let notes = if locale == Locale::Rw && !rel.release_notes_rw.is_empty() {
                            rel.release_notes_rw.clone()
                        } else {
                            rel.release_notes_en.clone()
                        };
                        (
                            rel.version_name.clone(),
                            rel.build_number,
                            rel.download_url.clone(),
                            rel.sha256.clone(),
                            rel.is_mandatory,
                            notes,
                        )
                    })
                }
            };

            let Some((version, build_number, url, sha256, is_mandatory, release_notes)) = target
            else {
                self.check_for_updates(true, cx);
                return;
            };

            if url.trim().is_empty() {
                self.check_for_updates(true, cx);
                return;
            }

            self.state.updater.status = UpdateStatus::Downloading {
                version: version.clone(),
                progress: 0.0,
                is_mandatory,
            };
            cx.notify();

            let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel::<()>();
            self._updater_cancel_tx = Some(cancel_tx);

            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<DownloadProgressEvent>();
            let version_for_ui = version.clone();
            self._updater_progress_task = Some(cx.spawn(async move |this, cx| {
                while let Some(ev) = rx.recv().await {
                    let ok = this
                        .update(cx, |this, cx| {
                            this.state.updater.status = match ev {
                                DownloadProgressEvent::Progress(p) => UpdateStatus::Downloading {
                                    version: version_for_ui.clone(),
                                    progress: p,
                                    is_mandatory,
                                },
                                DownloadProgressEvent::Verifying => UpdateStatus::Verifying {
                                    version: version_for_ui.clone(),
                                    is_mandatory,
                                },
                                DownloadProgressEvent::Installing => UpdateStatus::Installing {
                                    version: version_for_ui.clone(),
                                    is_mandatory,
                                },
                            };
                            cx.notify();
                        })
                        .is_ok();
                    if !ok {
                        break;
                    }
                }
            }));

            let api = self.api.clone();
            let download_url = url.clone();
            let checksum = sha256.clone();
            self._updater_action_task = Some(cx.spawn(async move |this, cx| {
                let outcome = api
                    .run(async move {
                        let download_fut = async move {
                            let tx_prog = tx.clone();
                            let on_progress = move |p: f32| {
                                let _ = tx_prog.send(DownloadProgressEvent::Progress(p));
                            };
                            let tx_ver = tx.clone();
                            let on_verifying = move || {
                                let _ = tx_ver.send(DownloadProgressEvent::Verifying);
                            };
                            let tx_inst = tx.clone();
                            let on_installing = move || {
                                let _ = tx_inst.send(DownloadProgressEvent::Installing);
                            };

                            #[cfg(target_os = "windows")]
                            {
                                match crate::updater::windows::download_and_apply_windows_update(
                                    &download_url,
                                    &checksum,
                                    &on_progress,
                                    &on_verifying,
                                    &on_installing,
                                )
                                .await?
                                {
                                    crate::updater::windows::WindowsInstallOutcome::Launched => {
                                        Ok(BinaryInstallResult::Ready)
                                    }
                                    crate::updater::windows::WindowsInstallOutcome::ManualRequired => {
                                        Ok(BinaryInstallResult::WindowsManualRequired)
                                    }
                                }
                            }

                            #[cfg(target_os = "android")]
                            {
                                use crate::updater::android::{
                                    AndroidInstallOutcome, download_and_install_apk,
                                    open_external_url,
                                };

                                match download_and_install_apk(
                                    &download_url,
                                    &checksum,
                                    &on_progress,
                                    &on_verifying,
                                    &on_installing,
                                )
                                .await?
                                {
                                    AndroidInstallOutcome::Launched => {
                                        Ok(BinaryInstallResult::Ready)
                                    }
                                    AndroidInstallOutcome::PermissionRequired => {
                                        Ok(BinaryInstallResult::AndroidPermissionRequired)
                                    }
                                    AndroidInstallOutcome::ManualRequired => {
                                        let _ = open_external_url(&download_url);
                                        Ok(BinaryInstallResult::Ready)
                                    }
                                }
                            }

                            #[cfg(not(any(target_os = "windows", target_os = "android")))]
                            {
                                let _ = (
                                    download_url,
                                    checksum,
                                    on_progress,
                                    on_verifying,
                                    on_installing,
                                );
                                Err("Automatic binary replacement is configured for Windows and Android targets.".to_string())
                            }
                        };

                        tokio::select! {
                            biased;
                            _ = cancel_rx => BinaryUpdateOutcome::Cancelled,
                            res = download_fut => BinaryUpdateOutcome::Completed(res),
                        }
                    })
                    .await;

                let _ = this.update(cx, |this, cx| {
                    this._updater_cancel_tx = None;
                    let locale = this.state.locale;
                    match outcome {
                        BinaryUpdateOutcome::Cancelled => {
                            let _ = (build_number, &url, &sha256, &release_notes, locale);
                        }
                        BinaryUpdateOutcome::Completed(Ok(BinaryInstallResult::Ready)) => {
                            this.state.updater.status = UpdateStatus::ReadyToRestart {
                                version: version.clone(),
                                is_mandatory,
                                is_android: cfg!(target_os = "android"),
                            };
                        }
                        #[cfg(target_os = "windows")]
                        BinaryUpdateOutcome::Completed(Ok(
                            BinaryInstallResult::WindowsManualRequired,
                        )) => {
                            cx.open_url(crate::updater::windows::MANUAL_DOWNLOAD_URL);
                            this.state.updater.status = UpdateStatus::Idle;
                        }
                        #[cfg(target_os = "android")]
                        BinaryUpdateOutcome::Completed(Ok(
                            BinaryInstallResult::AndroidPermissionRequired,
                        )) => {
                            this.state.updater.status = UpdateStatus::Available {
                                version: version.clone(),
                                build_number,
                                download_url: url.clone(),
                                sha256_checksum: sha256.clone(),
                                is_mandatory,
                                release_notes: release_notes.clone(),
                            };
                            this.state.set_toast(
                                t(locale, "updater.android_permission_required"),
                                true,
                            );
                        }
                        BinaryUpdateOutcome::Completed(Err(err)) => {
                            let _ = (build_number, &url, &sha256, &release_notes, locale);
                            this.state.updater.status = UpdateStatus::Failed {
                                error: err,
                                is_mandatory,
                            };
                        }
                    }
                    cx.notify();
                });
            }));
        }
    }
}
