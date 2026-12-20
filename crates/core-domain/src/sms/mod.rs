pub mod amount;
pub mod generic;
pub mod linking;
pub mod provider_mtn;
pub mod provider_zigama;

pub use linking::{PendingSms, ProcessAction, compute_fingerprint, is_own_name, process_sms};

#[cfg(test)]
mod tests;

use chrono::NaiveDateTime;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::WalletChannel;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmsProvider {
    MtnMomo,
    AirtelMoney,
    BankOfKigali,
    Equity,
    ImBank,
    Zigama,
    Custom,
}

impl SmsProvider {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::MtnMomo => "mtn_momo",
            Self::AirtelMoney => "airtel_money",
            Self::BankOfKigali => "bank_of_kigali",
            Self::Equity => "equity",
            Self::ImBank => "im_bank",
            Self::Zigama => "zigama",
            Self::Custom => "custom",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::MtnMomo => "MTN MoMo",
            Self::AirtelMoney => "Airtel Money",
            Self::BankOfKigali => "BK",
            Self::Equity => "Equity",
            Self::ImBank => "I&M",
            Self::Zigama => "Zigama CSS",
            Self::Custom => "SMS",
        }
    }

    pub fn default_channel(&self) -> WalletChannel {
        match self {
            Self::MtnMomo | Self::AirtelMoney => WalletChannel::MobileMoney,
            Self::BankOfKigali | Self::Equity | Self::ImBank | Self::Zigama => WalletChannel::Bank,
            Self::Custom => WalletChannel::MobileMoney,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SmsKind {
    Income,
    Expense,
    Transfer { from: SmsProvider, to: SmsProvider },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategoryHint {
    Airtime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SenderRule {
    pub id: String,
    pub sender_match: String,
    pub provider: SmsProvider,
    pub channel: WalletChannel,
    pub enabled: bool,
    pub default_wallet_id: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmsCaptureConfig {
    pub enabled: bool,
    pub rules: Vec<SenderRule>,
    pub own_names: Vec<String>,
}

impl Default for SmsCaptureConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            rules: builtin_sender_rules(),
            own_names: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedMoneySms {
    pub provider: SmsProvider,
    pub kind: SmsKind,
    pub amount: Decimal,
    pub fee: Option<Decimal>,
    pub balance_after: Option<Decimal>,
    pub counterparty: Option<String>,
    pub counterparty_code: Option<String>,
    pub reference: Option<String>,
    pub account_hint: Option<String>,
    pub other_provider_hint: Option<SmsProvider>,
    pub category_hint: Option<CategoryHint>,
    pub occurred_at: Option<NaiveDateTime>,
    pub learned_own_name: Option<String>,
}

pub fn builtin_sender_rules() -> Vec<SenderRule> {
    vec![
        SenderRule {
            id: "mtn-momo".into(),
            sender_match: "M-Money".into(),
            provider: SmsProvider::MtnMomo,
            channel: WalletChannel::MobileMoney,
            enabled: true,
            default_wallet_id: None,
        },
        SenderRule {
            id: "zigama-css".into(),
            sender_match: "Zigama CSS".into(),
            provider: SmsProvider::Zigama,
            channel: WalletChannel::Bank,
            enabled: true,
            default_wallet_id: None,
        },
        SenderRule {
            id: "airtel-money".into(),
            sender_match: "Airtel Money".into(),
            provider: SmsProvider::AirtelMoney,
            channel: WalletChannel::MobileMoney,
            enabled: false,
            default_wallet_id: None,
        },
        SenderRule {
            id: "bank-of-kigali".into(),
            sender_match: "BK".into(),
            provider: SmsProvider::BankOfKigali,
            channel: WalletChannel::Bank,
            enabled: false,
            default_wallet_id: None,
        },
        SenderRule {
            id: "equity-bank".into(),
            sender_match: "Equity".into(),
            provider: SmsProvider::Equity,
            channel: WalletChannel::Bank,
            enabled: false,
            default_wallet_id: None,
        },
        SenderRule {
            id: "im-bank".into(),
            sender_match: "I&M".into(),
            provider: SmsProvider::ImBank,
            channel: WalletChannel::Bank,
            enabled: false,
            default_wallet_id: None,
        },
    ]
}

/// Normalize sender IDs for case-, space-, and dash-insensitive matching.
pub fn normalize_sender(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .flat_map(|c| c.to_lowercase())
        .collect()
}

pub fn find_matching_rule<'a>(sender: &str, cfg: &'a SmsCaptureConfig) -> Option<&'a SenderRule> {
    let norm = normalize_sender(sender);
    if norm.is_empty() {
        return None;
    }
    cfg.rules
        .iter()
        .find(|r| r.enabled && normalize_sender(&r.sender_match) == norm)
}

/// Detect another financial institution mentioned in a message (e.g. `at Zigama CSS`, `FSP:Zigama CSS`).
pub fn detect_provider_mention(text: &str) -> Option<SmsProvider> {
    let lower = text.to_ascii_lowercase();
    if lower.contains("zigama") {
        Some(SmsProvider::Zigama)
    } else if lower.contains("airtel") {
        Some(SmsProvider::AirtelMoney)
    } else if lower.contains("bank of kigali") || lower.contains("bk ") {
        Some(SmsProvider::BankOfKigali)
    } else if lower.contains("equity") {
        Some(SmsProvider::Equity)
    } else if lower.contains("i&m") {
        Some(SmsProvider::ImBank)
    } else if lower.contains("m-money")
        || lower.contains("mtn momo")
        || lower.contains("mobile money")
    {
        Some(SmsProvider::MtnMomo)
    } else {
        None
    }
}

pub fn is_non_transaction_sms(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    let negative_markers = [
        "has failed",
        "failed",
        "unsuccessful",
        "verification code",
        "one-time password",
        "one time password",
        " otp",
        "otp ",
        "otp:",
        "promo",
        "promotion",
    ];
    if negative_markers.iter().any(|m| lower.contains(m)) {
        return true;
    }
    // Balance-check messages have no payment/received/transfer verb.
    let is_balance_check = (lower.contains("your balance is")
        || lower.contains("available balance is"))
        && !lower.contains("received")
        && !lower.contains("payment")
        && !lower.contains("transfer")
        && !lower.contains("transaction");
    is_balance_check
}

/// Parse a user-shared or selected SMS body without an SMS sender header.
pub fn parse_shared_money_sms(body: &str) -> Option<ParsedMoneySms> {
    if is_non_transaction_sms(body) {
        return None;
    }
    let lower = body.to_ascii_lowercase();
    let prefer_zigama = lower.trim_start().starts_with("dear ")
        || lower.contains("your transfer of ")
        || (lower.contains("zigama") && !lower.contains("mobile money account"));
    let parsed = if prefer_zigama {
        provider_zigama::parse(body).or_else(|| provider_mtn::parse(body))
    } else {
        provider_mtn::parse(body).or_else(|| provider_zigama::parse(body))
    };
    parsed.or_else(|| {
        let provider = detect_provider_mention(body).unwrap_or(SmsProvider::Custom);
        generic::parse(provider, body)
    })
}

pub fn parse_money_sms(sender: &str, body: &str, cfg: &SmsCaptureConfig) -> Option<ParsedMoneySms> {
    if sender.trim().is_empty() {
        return parse_shared_money_sms(body);
    }
    if !cfg.enabled {
        return None;
    }
    let rule = find_matching_rule(sender, cfg)?;
    if is_non_transaction_sms(body) {
        return None;
    }
    match rule.provider {
        SmsProvider::MtnMomo => provider_mtn::parse(body),
        SmsProvider::Zigama => provider_zigama::parse(body),
        other => generic::parse(other, body),
    }
}
