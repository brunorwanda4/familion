//! On-device MoMo & bank SMS capture bridge, wallet matching, and QuickEntry pre-fill.
//!
//! Desktop and WebAssembly targets compile to zero-cost no-op bridge stubs while
//! preserving pure wallet matching, transfer linking, and pre-fill logic for unit tests.

#[cfg(feature = "native")]
use std::sync::{Arc, Mutex, OnceLock};

use chrono::{DateTime, Utc};
use gpui_kit::{Context, Window};
use rust_decimal::Decimal;
use serde::Deserialize;
use umuryango_core_domain::models::{CategoryKind, Wallet, WalletChannel};
use umuryango_core_domain::sms::{
    CategoryHint, PendingSms, ProcessAction, SmsCaptureConfig, SmsKind, SmsProvider, process_sms,
};
use uuid::Uuid;

use crate::RootView;
use crate::common::format_money_with_commas;
use crate::components::quick_entry::{QuickEntryDialog, QuickEntryMode};
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::SmsCaptureRepository;

#[cfg_attr(not(all(target_os = "android", feature = "native")), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AndroidSmsSignal {
    PermissionResult(bool),
    OpenAction { fingerprint: String, scope: String },
}

#[cfg_attr(not(all(target_os = "android", feature = "native")), allow(dead_code))]
pub trait AndroidSmsBridge: Send + Sync {
    fn has_permission(&self) -> bool;
    fn request_permission(&self) -> Result<(), String>;
    fn sync_config_json(&self, config_json: &str) -> Result<(), String>;
    fn take_pending_json(&self) -> Option<String>;
    fn remove_pending(&self, fingerprint: &str) -> Result<(), String>;
    fn consume_launch_sms_action(&self) -> Option<(String, String)>;
}

#[cfg(feature = "native")]
static ANDROID_SMS_BRIDGE: OnceLock<Arc<dyn AndroidSmsBridge>> = OnceLock::new();

#[cfg(feature = "native")]
static ANDROID_SMS_SIGNAL_TX: OnceLock<
    Mutex<Option<tokio::sync::mpsc::UnboundedSender<AndroidSmsSignal>>>,
> = OnceLock::new();

#[cfg(feature = "native")]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn register_android_sms_bridge(bridge: Arc<dyn AndroidSmsBridge>) -> bool {
    ANDROID_SMS_BRIDGE.set(bridge).is_ok()
}

#[cfg(feature = "native")]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn install_android_sms_channel() -> tokio::sync::mpsc::UnboundedReceiver<AndroidSmsSignal> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let cell = ANDROID_SMS_SIGNAL_TX.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        *guard = Some(tx);
    }
    rx
}

#[cfg(feature = "native")]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn send_sms_signal(signal: AndroidSmsSignal) {
    if let Some(cell) = ANDROID_SMS_SIGNAL_TX.get()
        && let Ok(guard) = cell.lock()
        && let Some(ref tx) = *guard
    {
        let _ = tx.send(signal);
    }
}

#[cfg(feature = "native")]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn notify_android_sms_permission_result(granted: bool) {
    send_sms_signal(AndroidSmsSignal::PermissionResult(granted));
}

#[cfg(feature = "native")]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn notify_android_sms_action(fingerprint: String, scope: String) {
    let fp = fingerprint.trim().to_string();
    let sc = scope.trim().to_string();
    if !fp.is_empty() {
        send_sms_signal(AndroidSmsSignal::OpenAction {
            fingerprint: fp,
            scope: if sc.is_empty() { "personal".into() } else { sc },
        });
    }
}

pub fn has_sms_permission() -> bool {
    #[cfg(all(target_os = "android", feature = "native"))]
    if let Some(bridge) = ANDROID_SMS_BRIDGE.get() {
        return bridge.has_permission();
    }
    false
}

pub fn request_sms_permission() -> Result<(), String> {
    #[cfg(all(target_os = "android", feature = "native"))]
    if let Some(bridge) = ANDROID_SMS_BRIDGE.get() {
        return bridge.request_permission();
    }
    Ok(())
}

pub fn sync_sms_config_to_android(cfg: &SmsCaptureConfig) {
    #[cfg(all(target_os = "android", feature = "native"))]
    if let Some(bridge) = ANDROID_SMS_BRIDGE.get()
        && let Ok(json) = serde_json::to_string(cfg)
    {
        let _ = bridge.sync_config_json(&json);
    }
    #[cfg(not(all(target_os = "android", feature = "native")))]
    let _ = cfg;
}

pub fn take_pending_sms_json() -> Option<String> {
    #[cfg(all(target_os = "android", feature = "native"))]
    if let Some(bridge) = ANDROID_SMS_BRIDGE.get() {
        return bridge.take_pending_json();
    }
    None
}

pub fn remove_pending_sms_from_android(fingerprint: &str) {
    #[cfg(all(target_os = "android", feature = "native"))]
    if let Some(bridge) = ANDROID_SMS_BRIDGE.get() {
        let _ = bridge.remove_pending(fingerprint);
    }
    #[cfg(not(all(target_os = "android", feature = "native")))]
    let _ = fingerprint;
}

pub fn consume_launch_sms_action() -> Option<(String, String)> {
    #[cfg(all(target_os = "android", feature = "native"))]
    if let Some(bridge) = ANDROID_SMS_BRIDGE.get() {
        return bridge.consume_launch_sms_action();
    }
    None
}

#[derive(Debug, Clone)]
pub struct SmsCaptureState {
    pub config: SmsCaptureConfig,
    pub pending: Vec<PendingSms>,
    pub show_inbox_sheet: bool,
    pub show_disclosure: bool,
    pub add_sender_open: bool,
    pub add_sender_channel: WalletChannel,
    pub has_permission: bool,
    pub pending_launch_action: Option<(String, String)>,
}

impl Default for SmsCaptureState {
    fn default() -> Self {
        Self {
            config: SmsCaptureConfig::default(),
            pending: Vec::new(),
            show_inbox_sheet: false,
            show_disclosure: false,
            add_sender_open: false,
            add_sender_channel: WalletChannel::MobileMoney,
            has_permission: false,
            pending_launch_action: None,
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawFallbackSms {
    sender: String,
    body: String,
    received_at: Option<String>,
}

/// Effective transaction amount: `amount + fee` so wallet balances match the bank/MoMo balance.
pub fn effective_amount(item: &PendingSms) -> Decimal {
    item.amount + item.fee.unwrap_or(Decimal::ZERO)
}

/// Human-readable description with provider, reference, merchant code, and fee.
pub fn build_sms_description(item: &PendingSms) -> String {
    let mut parts = vec![item.provider.display_name().to_string()];
    if let Some(ref r) = item.reference
        && !r.is_empty()
    {
        parts.push(format!("Ref {r}"));
    }
    if let Some(ref code) = item.counterparty_code
        && !code.is_empty()
    {
        parts.push(format!("Code {code}"));
    }
    if let Some(fee) = item.fee {
        parts.push(format!("Fee {} RWF", fee.normalize()));
    }
    parts.join(" · ")
}

/// Match a single wallet in the active scope using the 4-tier spec rules:
/// 1. Sender rule's `default_wallet_id`
/// 2. Matching channel + name/account contains provider keywords or `account_hint`
/// 3. Only active wallet of that channel
/// 4. `None`
pub fn match_wallet_for_provider(
    provider: SmsProvider,
    account_hint: Option<&str>,
    wallets: &[Wallet],
    cfg: &SmsCaptureConfig,
) -> Option<Uuid> {
    if let Some(rule) = cfg
        .rules
        .iter()
        .find(|r| r.enabled && r.provider == provider)
        && let Some(default_id) = rule.default_wallet_id
        && wallets.iter().any(|w| w.is_active && w.id == default_id)
    {
        return Some(default_id);
    }

    let channel = provider.default_channel();
    let channel_wallets: Vec<&Wallet> = wallets
        .iter()
        .filter(|w| w.is_active && w.channel == channel)
        .collect();

    if channel_wallets.is_empty() {
        return None;
    }

    let keywords = provider_keywords(provider);
    if let Some(matched) = channel_wallets.iter().find(|w| {
        let name_l = w.name.to_ascii_lowercase();
        let acct_l = w
            .account_number
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();
        let hint_match = account_hint.filter(|h| !h.is_empty()).is_some_and(|h| {
            acct_l.contains(&h.to_ascii_lowercase()) || name_l.contains(&h.to_ascii_lowercase())
        });
        let kw_match = keywords
            .iter()
            .any(|kw| name_l.contains(kw) || acct_l.contains(kw));
        hint_match || kw_match
    }) {
        return Some(matched.id);
    }

    if channel_wallets.len() == 1 {
        return Some(channel_wallets[0].id);
    }

    None
}

pub fn match_wallet(item: &PendingSms, wallets: &[Wallet], cfg: &SmsCaptureConfig) -> Option<Uuid> {
    match_wallet_for_provider(item.provider, item.account_hint.as_deref(), wallets, cfg)
}

pub fn match_transfer_wallets(
    from: SmsProvider,
    to: SmsProvider,
    account_hint: Option<&str>,
    wallets: &[Wallet],
    cfg: &SmsCaptureConfig,
) -> (Option<Uuid>, Option<Uuid>) {
    let src = match_wallet_for_provider(from, account_hint, wallets, cfg);
    let dst = match_wallet_for_provider(to, account_hint, wallets, cfg);
    (src, dst)
}

fn provider_keywords(provider: SmsProvider) -> &'static [&'static str] {
    match provider {
        SmsProvider::MtnMomo => &["mtn", "momo", "m-money", "mobile money"],
        SmsProvider::AirtelMoney => &["airtel"],
        SmsProvider::BankOfKigali => &["bk", "kigali"],
        SmsProvider::Equity => &["equity"],
        SmsProvider::ImBank => &["i&m", "im bank"],
        SmsProvider::Zigama => &["zigama"],
        SmsProvider::Custom => &[],
    }
}

pub fn match_category_hint(hint: Option<CategoryHint>, available: &[String]) -> Option<String> {
    match hint? {
        CategoryHint::Airtime => available
            .iter()
            .find(|c| {
                let l = c.to_ascii_lowercase();
                l.contains("airtime")
                    || l.contains("communication")
                    || l.contains("utilities")
                    || l.contains("phone")
            })
            .cloned(),
    }
}

impl RootView {
    pub fn load_sms_capture_from_db(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(ref db_arc) = self.db
            && let Ok(db) = db_arc.lock()
        {
            let repo = SmsCaptureRepository::new(&db);
            if let Ok(mut cfg) = repo.load_config() {
                if !self.state.user_name.trim().is_empty()
                    && !cfg
                        .own_names
                        .iter()
                        .any(|n| n.eq_ignore_ascii_case(self.state.user_name.trim()))
                {
                    cfg.own_names.push(self.state.user_name.trim().to_string());
                    let _ = repo.save_config(&cfg);
                }
                self.sms_capture.config = cfg;
            }
            let _ = repo.prune_older_than(30);
            if let Ok(items) = repo.list_pending() {
                self.sms_capture.pending = items;
            }
        }
        self.sms_capture.has_permission = has_sms_permission();
        sync_sms_config_to_android(&self.sms_capture.config);
    }

    pub fn import_pending_sms(&mut self, cx: &mut Context<Self>) {
        let Some(raw_json) = take_pending_sms_json() else {
            return;
        };
        let Ok(values) = serde_json::from_str::<Vec<serde_json::Value>>(&raw_json) else {
            return;
        };

        let mut cfg_changed = false;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(ref db_arc) = self.db
            && let Ok(db) = db_arc.lock()
        {
            let repo = SmsCaptureRepository::new(&db);
            for val in values {
                let maybe_item = if val.get("raw").and_then(|v| v.as_bool()) == Some(true) {
                    serde_json::from_value::<RawFallbackSms>(val)
                        .ok()
                        .and_then(|raw| {
                            let ts = raw
                                .received_at
                                .as_deref()
                                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                                .map(|dt| dt.with_timezone(&Utc))
                                .unwrap_or_else(Utc::now);
                            match process_sms(
                                &raw.sender,
                                &raw.body,
                                ts,
                                &self.sms_capture.config,
                                &self.sms_capture.pending,
                            ) {
                                ProcessAction::New { item } => Some(item),
                                ProcessAction::MergeInto { merged, .. } => Some(merged),
                                ProcessAction::Skip => None,
                            }
                        })
                } else {
                    serde_json::from_value::<PendingSms>(val).ok()
                };

                if let Some(item) = maybe_item {
                    if let Some(ref own) = item.learned_own_name
                        && !own.trim().is_empty()
                        && !self
                            .sms_capture
                            .config
                            .own_names
                            .iter()
                            .any(|n| n.eq_ignore_ascii_case(own.trim()))
                    {
                        self.sms_capture
                            .config
                            .own_names
                            .push(own.trim().to_string());
                        cfg_changed = true;
                    }
                    let _ = repo.upsert_pending(&item);
                }
            }
            if cfg_changed {
                let _ = repo.save_config(&self.sms_capture.config);
                sync_sms_config_to_android(&self.sms_capture.config);
            }
            if let Ok(items) = repo.list_pending() {
                self.sms_capture.pending = items;
            }
        }
        cx.notify();
    }

    pub fn open_quick_entry_from_sms(
        &mut self,
        fingerprint: &str,
        scope_str: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self
            .sms_capture
            .pending
            .iter()
            .find(|p| p.fingerprint == fingerprint)
            .cloned()
        else {
            return;
        };

        if scope_str.eq_ignore_ascii_case("family") {
            if let Some(fam) = self.state.families.first().cloned() {
                self.switch_to_family_by_id(fam.id, cx);
            }
        } else {
            self.switch_to_personal_scope(cx);
        }

        let mode = match item.kind {
            SmsKind::Income => QuickEntryMode::Income,
            SmsKind::Expense => QuickEntryMode::Expense,
            SmsKind::Transfer { .. } => QuickEntryMode::Handover,
        };
        self.sms_capture.show_inbox_sheet = false;
        self.open_money_entry(mode, window, cx);
        self.quick_entry_form.sms_fingerprint = Some(item.fingerprint.clone());

        let wallets = self.state.active_wallets();
        match item.kind {
            SmsKind::Transfer { from, to } => {
                let (src, dst) = match_transfer_wallets(
                    from,
                    to,
                    item.account_hint.as_deref(),
                    &wallets,
                    &self.sms_capture.config,
                );
                if src.is_some() {
                    self.quick_entry_form.source_wallet_id = src;
                }
                if dst.is_some() {
                    self.quick_entry_form.destination_wallet_id = dst;
                }
            }
            _ => {
                if let Some(wid) = match_wallet(&item, &wallets, &self.sms_capture.config) {
                    self.quick_entry_form.source_wallet_id = Some(wid);
                }
            }
        }

        let amt = effective_amount(&item);
        let amt_str = format_money_with_commas(&amt.normalize().to_string());
        let desc_str = build_sms_description(&item);
        let paid_str = item.counterparty.clone().unwrap_or_default();

        self.quick_entry_form.amount_input = amt_str.clone();
        self.quick_entry_form.description = desc_str.clone();
        self.quick_entry_form.paid_to = paid_str.clone();

        if let Some(hint) = item.category_hint {
            let cat_kind = match mode {
                QuickEntryMode::Income => CategoryKind::Income,
                _ => CategoryKind::Expense,
            };
            let cats = QuickEntryDialog::categories_for_kind(&self.state, cat_kind);
            if let Some(matched) = match_category_hint(Some(hint), &cats) {
                self.quick_entry_form.category = matched;
            }
        }

        self.quick_entry_inputs.set_amount(&amt_str, window, cx);
        self.quick_entry_inputs
            .set_description(&desc_str, window, cx);
        self.quick_entry_inputs.set_paid_to(&paid_str, window, cx);
        cx.notify();
    }

    pub fn ignore_pending_sms(&mut self, fingerprint: &str, cx: &mut Context<Self>) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(ref db_arc) = self.db
            && let Ok(db) = db_arc.lock()
        {
            let repo = SmsCaptureRepository::new(&db);
            let _ = repo.mark_ignored(fingerprint);
        }
        remove_pending_sms_from_android(fingerprint);
        self.sms_capture
            .pending
            .retain(|p| p.fingerprint != fingerprint);
        cx.notify();
    }

    pub fn complete_sms_capture_after_save(&mut self, tx_id: Uuid, cx: &mut Context<Self>) {
        let Some(fp) = self.quick_entry_form.sms_fingerprint.take() else {
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(ref db_arc) = self.db
            && let Ok(db) = db_arc.lock()
        {
            let repo = SmsCaptureRepository::new(&db);
            let _ = repo.mark_recorded(&fp, &tx_id.to_string());
        }
        remove_pending_sms_from_android(&fp);
        self.sms_capture.pending.retain(|p| p.fingerprint != fp);
        cx.notify();
    }

    pub fn apply_pending_sms_launch_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sms_capture.pending_launch_action.is_none() {
            self.sms_capture.pending_launch_action = consume_launch_sms_action();
        }
        if !self.state.is_authenticated {
            return;
        }
        self.import_pending_sms(cx);
        if let Some((fp, scope)) = self.sms_capture.pending_launch_action.take() {
            self.open_quick_entry_from_sms(&fp, &scope, window, cx);
        }
    }

    #[cfg_attr(not(all(target_os = "android", feature = "native")), allow(dead_code))]
    pub fn handle_android_sms_signal(&mut self, signal: AndroidSmsSignal, cx: &mut Context<Self>) {
        match signal {
            AndroidSmsSignal::PermissionResult(granted) => {
                self.sms_capture.has_permission = granted;
                let key = if granted {
                    "sms_capture.permission_granted_toast"
                } else {
                    "sms_capture.permission_denied_toast"
                };
                self.state
                    .set_toast(umuryango_i18n::t(self.state.locale, key), !granted);
                cx.notify();
            }
            AndroidSmsSignal::OpenAction { fingerprint, scope } => {
                self.import_pending_sms(cx);
                self.sms_capture.pending_launch_action = Some((fingerprint, scope));
                self.sms_capture.show_inbox_sheet = true;
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use umuryango_core_domain::scope::LedgerScope;

    fn mk_wallet(name: &str, channel: WalletChannel, acct: Option<&str>) -> Wallet {
        let now = Utc::now();
        Wallet {
            id: Uuid::new_v4(),
            scope: LedgerScope::Personal {
                user_id: Uuid::new_v4(),
            },
            channel,
            name: name.to_string(),
            account_number: acct.map(str::to_string),
            currency: "RWF".to_string(),
            balance: Decimal::ZERO,
            custodian_id: None,
            is_active: true,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn sms_capture_wallet_matching_and_transfer_wallets() {
        let cfg = SmsCaptureConfig::default();
        let momo = mk_wallet(
            "My MTN MoMo",
            WalletChannel::MobileMoney,
            Some("0788123456"),
        );
        let zigama = mk_wallet("Zigama Savings", WalletChannel::Bank, Some("XXXX653"));
        let cash = mk_wallet("Pocket Cash", WalletChannel::CashInHand, None);
        let wallets = vec![momo.clone(), zigama.clone(), cash];

        let (src, dst) = match_transfer_wallets(
            SmsProvider::MtnMomo,
            SmsProvider::Zigama,
            Some("653"),
            &wallets,
            &cfg,
        );
        assert_eq!(src, Some(momo.id));
        assert_eq!(dst, Some(zigama.id));
    }

    #[test]
    fn sms_capture_effective_amount_adds_fee_and_builds_description() {
        let item = PendingSms {
            fingerprint: "fp-1".into(),
            sender: "Zigama CSS".into(),
            provider: SmsProvider::Zigama,
            kind: SmsKind::Expense,
            transfer_to: None,
            amount: Decimal::new(500, 0),
            fee: Some(Decimal::new(20, 0)),
            balance_after: None,
            counterparty: Some("BIZIMANA Boniface".into()),
            counterparty_code: None,
            reference: Some("ZOU13439961".into()),
            account_hint: None,
            category_hint: None,
            received_at: Utc::now(),
            learned_own_name: None,
        };
        assert_eq!(effective_amount(&item), Decimal::new(520, 0));
        let desc = build_sms_description(&item);
        assert!(desc.contains("Zigama CSS"));
        assert!(desc.contains("Ref ZOU13439961"));
        assert!(desc.contains("Fee 20 RWF"));
    }
}
