use chrono::{DateTime, NaiveDateTime};

use super::amount::{extract_balance, extract_fee, extract_rwf_amount};
use super::{CategoryHint, ParsedMoneySms, SmsKind, SmsProvider, detect_provider_mention};

pub fn parse(raw_body: &str) -> Option<ParsedMoneySms> {
    let reference = extract_reference(raw_body);
    let fee = extract_fee(raw_body);
    let balance_after = extract_balance(raw_body);
    let occurred_at = extract_occurred_at(raw_body);
    let account_hint = extract_acct_id(raw_body);
    let other_provider_hint = extract_fsp(raw_body);

    let clean = strip_ussd_wrappers(raw_body);
    let lower = clean.to_ascii_lowercase();

    if let Some(pos) = lower.find("your payment of ") {
        let after_of = &clean[pos + "your payment of ".len()..];
        let amount = extract_rwf_amount(after_of)?;
        let target_raw = extract_between_ci(
            after_of,
            " to ",
            &[" was completed", " with token", " at 20"],
        )?;
        let (counterparty, counterparty_code, target_provider) = split_payment_target(target_raw);
        let category_hint = detect_category_hint(raw_body, counterparty.as_deref());
        return Some(ParsedMoneySms {
            provider: SmsProvider::MtnMomo,
            kind: SmsKind::Expense,
            amount,
            fee,
            balance_after,
            counterparty,
            counterparty_code,
            reference,
            account_hint,
            other_provider_hint: other_provider_hint.or(target_provider),
            category_hint,
            occurred_at,
            learned_own_name: None,
        });
    }

    if let Some(pos) = lower.find("you have received ") {
        let after_rec = &clean[pos + "you have received ".len()..];
        let amount = extract_rwf_amount(after_rec)?;
        let from_raw = extract_between_ci(
            after_rec,
            " from ",
            &[
                " on your mobile money account",
                " at 20",
                ". message from sender",
                ". balance",
                " balance",
            ],
        )?;
        let counterparty = clean_masked_party(from_raw);
        let category_hint = detect_category_hint(raw_body, counterparty.as_deref());
        return Some(ParsedMoneySms {
            provider: SmsProvider::MtnMomo,
            kind: SmsKind::Income,
            amount,
            fee,
            balance_after,
            counterparty,
            counterparty_code: None,
            reference,
            account_hint,
            other_provider_hint,
            category_hint,
            occurred_at,
            learned_own_name: None,
        });
    }

    if let Some(pos) = lower.find("a transaction of ") {
        let after_tx = &clean[pos + "a transaction of ".len()..];
        let amount = extract_rwf_amount(after_tx)?;
        let by_raw = extract_between_ci(after_tx, " by ", &[" was completed", " at 20"])?;
        let counterparty = Some(by_raw.trim().to_string()).filter(|s| !s.is_empty());
        let category_hint = detect_category_hint(raw_body, counterparty.as_deref());
        return Some(ParsedMoneySms {
            provider: SmsProvider::MtnMomo,
            kind: SmsKind::Expense,
            amount,
            fee,
            balance_after,
            counterparty,
            counterparty_code: None,
            reference,
            account_hint,
            other_provider_hint,
            category_hint,
            occurred_at,
            learned_own_name: None,
        });
    }

    None
}

fn strip_ussd_wrappers(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if let Some(idx) = s.find("*S*") {
        s = s[idx + 3..].to_string();
    }
    if let Some(stripped) = s.strip_suffix("*EN#") {
        s = stripped.to_string();
    }
    s
}

fn extract_reference(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for label in [
        "financial transaction id:",
        "transactionid:",
        "txid:",
        "ft id:",
    ] {
        if let Some(pos) = lower.find(label) {
            let rest = text[pos + label.len()..].trim_start();
            let token: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            if !token.is_empty() {
                return Some(token);
            }
        }
    }
    None
}

fn extract_acct_id(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let pos = lower.find("acctid:")?;
    let rest = text[pos + "acctid:".len()..].trim_start();
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    let digits: String = token.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        Some(digits)
    }
}

fn extract_fsp(text: &str) -> Option<SmsProvider> {
    let lower = text.to_ascii_lowercase();
    let pos = lower.find("fsp:")?;
    let rest = &text[pos + 4..];
    let end = rest.find(['.', ',', '\n']).unwrap_or(rest.len());
    detect_provider_mention(&rest[..end])
}

fn extract_between_ci<'a>(
    haystack: &'a str,
    start_marker: &str,
    end_markers: &[&str],
) -> Option<&'a str> {
    let lower = haystack.to_ascii_lowercase();
    let start_pos = lower.find(start_marker)? + start_marker.len();
    let tail_lower = &lower[start_pos..];
    let end_rel = end_markers
        .iter()
        .filter_map(|m| tail_lower.find(m))
        .min()
        .unwrap_or(tail_lower.len());
    Some(haystack[start_pos..start_pos + end_rel].trim())
}

fn split_payment_target(raw: &str) -> (Option<String>, Option<String>, Option<SmsProvider>) {
    let trimmed = raw.trim();
    if let Some(at_pos) = trimmed.to_ascii_lowercase().rfind(" at ") {
        let after_at = trimmed[at_pos + 4..].trim();
        if let Some(provider) = detect_provider_mention(after_at) {
            let name = trimmed[..at_pos].trim().to_string();
            return (
                if name.is_empty() { None } else { Some(name) },
                None,
                Some(provider),
            );
        }
    }

    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() >= 2 {
        let last = parts[parts.len() - 1];
        if last.len() >= 3 && last.chars().all(|c| c.is_ascii_digit()) {
            let name = parts[..parts.len() - 1].join(" ");
            return (Some(name), Some(last.to_string()), None);
        }
    }

    (
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        },
        None,
        None,
    )
}

pub(crate) fn clean_masked_party(raw: &str) -> Option<String> {
    let mut s = raw.trim().to_string();
    if let Some(paren_start) = s.find('(')
        && let Some(paren_end) = s[paren_start..].find(')')
    {
        let inner = &s[paren_start + 1..paren_start + paren_end];
        if inner.contains('*') {
            s = format!("{}{}", &s[..paren_start], &s[paren_start + paren_end + 1..]);
        }
    }
    let tokens: Vec<&str> = s
        .split_whitespace()
        .filter(|t| !t.starts_with("***"))
        .collect();
    let joined = tokens.join(" ").trim().to_string();
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

fn detect_category_hint(raw_body: &str, counterparty: Option<&str>) -> Option<CategoryHint> {
    let lower = raw_body.to_ascii_lowercase();
    let cp_lower = counterparty.unwrap_or("").to_ascii_lowercase();
    if raw_body.contains("*164*")
        || cp_lower.contains("voice pack")
        || lower.contains("airtime")
        || lower.contains("bundle")
    {
        Some(CategoryHint::Airtime)
    } else {
        None
    }
}

fn extract_occurred_at(text: &str) -> Option<NaiveDateTime> {
    for token in text.split_whitespace() {
        let cleaned = token.trim_end_matches(['.', ',']);
        if cleaned.contains('T')
            && cleaned.len() >= 19
            && let Ok(dt) = DateTime::parse_from_rfc3339(cleaned)
        {
            return Some(dt.naive_local());
        }
    }
    let bytes = text.as_bytes();
    if bytes.len() < 19 {
        return None;
    }
    for i in 0..=bytes.len() - 19 {
        let slice = &text[i..i + 19];
        if let Ok(dt) = NaiveDateTime::parse_from_str(slice, "%Y-%m-%d %H:%M:%S") {
            return Some(dt);
        }
    }
    None
}
