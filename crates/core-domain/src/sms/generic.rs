use super::amount::{extract_balance, extract_fee, extract_rwf_amount};
use super::{ParsedMoneySms, SmsKind, SmsProvider, detect_provider_mention};

const INCOME_KEYWORDS: &[&str] = &[
    "received",
    "credited",
    "credit",
    "deposited",
    "deposit",
    "wakiriye",
    "injiye",
    "reçu",
    "recu",
    "crédité",
    "credite",
    "dépôt",
    "depot",
];

const EXPENSE_KEYWORDS: &[&str] = &[
    "payment",
    "paid",
    "transfer",
    "sent",
    "debited",
    "debit",
    "withdrawn",
    "withdrawal",
    "purchase",
    "wishyuye",
    "wohereje",
    "wavanywe",
    "paiement",
    "débité",
    "debite",
    "retrait",
    "virement",
];

/// Generic bilingual (en/rw/fr) keyword parser for Airtel, BK, Equity, I&M, and custom senders.
pub fn parse(provider: SmsProvider, raw_body: &str) -> Option<ParsedMoneySms> {
    let lower = raw_body.to_ascii_lowercase();
    let has_income = INCOME_KEYWORDS.iter().any(|k| contains_word(&lower, k));
    let has_expense = EXPENSE_KEYWORDS.iter().any(|k| contains_word(&lower, k));

    let kind = match (has_income, has_expense) {
        (true, false) => SmsKind::Income,
        (false, true) => SmsKind::Expense,
        _ => return None,
    };

    let amount = extract_rwf_amount(raw_body)?;
    let fee = extract_fee(raw_body);
    let balance_after = extract_balance(raw_body);
    let reference = extract_generic_reference(raw_body);
    let counterparty = extract_counterparty(raw_body, kind);
    let other_provider_hint = detect_provider_mention(raw_body).filter(|p| *p != provider);

    Some(ParsedMoneySms {
        provider,
        kind,
        amount,
        fee,
        balance_after,
        counterparty,
        counterparty_code: None,
        reference,
        account_hint: None,
        other_provider_hint,
        category_hint: None,
        occurred_at: None,
        learned_own_name: None,
    })
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let before_ok = abs == 0
            || !haystack[..abs]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric());
        let after_idx = abs + needle.len();
        let after_ok = after_idx >= haystack.len()
            || !haystack[after_idx..]
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric());
        if before_ok && after_ok {
            return true;
        }
        start = abs + needle.len();
    }
    false
}

fn extract_generic_reference(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for label in ["reference:", "ref:", "txid:", "transaction id:", "ft id:"] {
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

fn extract_counterparty(text: &str, kind: SmsKind) -> Option<String> {
    let marker = match kind {
        SmsKind::Income => " from ",
        SmsKind::Expense => " to ",
        SmsKind::Transfer { .. } => return None,
    };
    let lower = text.to_ascii_lowercase();
    let pos = lower.find(marker)? + marker.len();
    let tail = &text[pos..];
    let end = tail.find(['.', '\n', ',']).unwrap_or(tail.len());
    let candidate = tail[..end].trim();
    if candidate.is_empty() {
        None
    } else {
        Some(candidate.to_string())
    }
}
