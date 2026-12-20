use chrono::{DateTime, Duration, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{
    CategoryHint, ParsedMoneySms, SmsCaptureConfig, SmsKind, SmsProvider, parse_money_sms,
};

const TRANSFER_LINK_WINDOW_MINUTES: i64 = 15;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingSms {
    pub fingerprint: String,
    pub sender: String,
    pub provider: SmsProvider,
    pub kind: SmsKind,
    pub transfer_to: Option<SmsProvider>,
    pub amount: Decimal,
    pub fee: Option<Decimal>,
    pub balance_after: Option<Decimal>,
    pub counterparty: Option<String>,
    pub counterparty_code: Option<String>,
    pub reference: Option<String>,
    pub account_hint: Option<String>,
    pub category_hint: Option<CategoryHint>,
    pub received_at: DateTime<Utc>,
    pub learned_own_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ProcessAction {
    New {
        item: PendingSms,
    },
    MergeInto {
        fingerprint: String,
        merged: PendingSms,
    },
    Skip,
}

pub fn compute_fingerprint(
    provider: SmsProvider,
    reference: Option<&str>,
    body: &str,
    received_at: DateTime<Utc>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(provider.as_str().as_bytes());
    hasher.update(b":");
    if let Some(r) = reference.map(str::trim).filter(|s| !s.is_empty()) {
        hasher.update(r.to_ascii_lowercase().as_bytes());
    } else {
        hasher.update(body.trim().as_bytes());
        hasher.update(b":");
        hasher.update(received_at.format("%Y-%m-%dT%H:%M").to_string().as_bytes());
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

pub fn is_own_name(counterparty: &str, own_names: &[String]) -> bool {
    let norm = normalize_name(counterparty);
    if norm.is_empty() {
        return false;
    }
    own_names.iter().any(|n| normalize_name(n) == norm)
}

fn normalize_name(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

pub fn process_sms(
    sender: &str,
    body: &str,
    received_at: DateTime<Utc>,
    cfg: &SmsCaptureConfig,
    pending: &[PendingSms],
) -> ProcessAction {
    let Some(parsed) = parse_money_sms(sender, body, cfg) else {
        return ProcessAction::Skip;
    };

    let fingerprint = compute_fingerprint(
        parsed.provider,
        parsed.reference.as_deref(),
        body,
        received_at,
    );

    if pending.iter().any(|p| p.fingerprint == fingerprint) {
        return ProcessAction::Skip;
    }

    if let Some(ref_str) = parsed.reference.as_deref()
        && let Some(existing) =
            find_linkable_pending(pending, ref_str, parsed.provider, received_at)
    {
        let (from, to) = match (existing.kind, parsed.kind) {
            (SmsKind::Expense, SmsKind::Income) => (existing.provider, parsed.provider),
            (SmsKind::Income, SmsKind::Expense) => (parsed.provider, existing.provider),
            (SmsKind::Transfer { from, to }, _) => (from, to),
            _ => (existing.provider, parsed.provider),
        };
        let mut merged = existing.clone();
        merged.kind = SmsKind::Transfer { from, to };
        merged.transfer_to = Some(to);
        merged.fee = existing
            .fee
            .filter(|f| *f > Decimal::ZERO)
            .or(parsed.fee)
            .or(existing.fee);
        merged.account_hint = existing.account_hint.clone().or(parsed.account_hint);
        merged.learned_own_name = parsed
            .learned_own_name
            .or(existing.learned_own_name.clone());
        return ProcessAction::MergeInto {
            fingerprint: existing.fingerprint.clone(),
            merged,
        };
    }

    let kind = resolve_own_wallet_transfer(&parsed, cfg);
    let transfer_to = match kind {
        SmsKind::Transfer { to, .. } => Some(to),
        _ => None,
    };

    ProcessAction::New {
        item: PendingSms {
            fingerprint,
            sender: if sender.trim().is_empty() {
                parsed.provider.display_name().to_string()
            } else {
                sender.to_string()
            },
            provider: parsed.provider,
            kind,
            transfer_to,
            amount: parsed.amount,
            fee: parsed.fee,
            balance_after: parsed.balance_after,
            counterparty: parsed.counterparty,
            counterparty_code: parsed.counterparty_code,
            reference: parsed.reference,
            account_hint: parsed.account_hint,
            category_hint: parsed.category_hint,
            received_at,
            learned_own_name: parsed.learned_own_name,
        },
    }
}

fn find_linkable_pending<'a>(
    pending: &'a [PendingSms],
    reference: &str,
    provider: SmsProvider,
    received_at: DateTime<Utc>,
) -> Option<&'a PendingSms> {
    let window = Duration::minutes(TRANSFER_LINK_WINDOW_MINUTES);
    pending.iter().find(|p| {
        p.provider != provider
            && p.reference
                .as_deref()
                .is_some_and(|r| r.eq_ignore_ascii_case(reference))
            && (received_at - p.received_at).abs() <= window
    })
}

fn resolve_own_wallet_transfer(parsed: &ParsedMoneySms, cfg: &SmsCaptureConfig) -> SmsKind {
    if let Some(other_p) = parsed.other_provider_hint
        && other_p != parsed.provider
        && cfg.rules.iter().any(|r| r.enabled && r.provider == other_p)
        && parsed
            .counterparty
            .as_deref()
            .is_some_and(|cp| is_own_name(cp, &cfg.own_names))
    {
        return match parsed.kind {
            SmsKind::Expense => SmsKind::Transfer {
                from: parsed.provider,
                to: other_p,
            },
            SmsKind::Income => SmsKind::Transfer {
                from: other_p,
                to: parsed.provider,
            },
            SmsKind::Transfer { from, to } => SmsKind::Transfer { from, to },
        };
    }
    parsed.kind
}
