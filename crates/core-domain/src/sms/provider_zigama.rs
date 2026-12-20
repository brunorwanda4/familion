use super::amount::{extract_balance, extract_fee, extract_rwf_amount};
use super::provider_mtn::clean_masked_party;
use super::{ParsedMoneySms, SmsKind, SmsProvider};

pub fn parse(raw_body: &str) -> Option<ParsedMoneySms> {
    let learned_own_name = extract_dear_name(raw_body);
    let reference = extract_reference(raw_body);
    let fee = extract_fee(raw_body);
    let balance_after = extract_balance(raw_body);
    let lower = raw_body.to_ascii_lowercase();

    if let Some(pos) = lower.find("you have received ") {
        let tail = &raw_body[pos + "you have received ".len()..];
        let amount = extract_rwf_amount(tail)?;
        let counterparty = extract_after_ci(
            tail,
            " from ",
            &["\n", " new balance", " reference", " ref:"],
        )
        .and_then(clean_masked_party);
        return Some(ParsedMoneySms {
            provider: SmsProvider::Zigama,
            kind: SmsKind::Income,
            amount,
            fee,
            balance_after,
            counterparty,
            counterparty_code: None,
            reference,
            account_hint: None,
            other_provider_hint: None,
            category_hint: None,
            occurred_at: None,
            learned_own_name,
        });
    }

    if let Some(pos) = lower.find("your transfer of ") {
        let tail = &raw_body[pos + "your transfer of ".len()..];
        let amount = extract_rwf_amount(tail)?;
        let counterparty = extract_after_ci(
            tail,
            " to ",
            &[" has succeeded", " succeeded", "\n", " reference"],
        )
        .and_then(clean_masked_party);
        return Some(ParsedMoneySms {
            provider: SmsProvider::Zigama,
            kind: SmsKind::Expense,
            amount,
            fee,
            balance_after,
            counterparty,
            counterparty_code: None,
            reference,
            account_hint: None,
            other_provider_hint: None,
            category_hint: None,
            occurred_at: None,
            learned_own_name,
        });
    }

    None
}

fn extract_dear_name(text: &str) -> Option<String> {
    let first_line = text.lines().next()?.trim();
    let lower = first_line.to_ascii_lowercase();
    let rest = if lower.starts_with("dear ") {
        first_line[5..].trim()
    } else {
        return None;
    };
    let name = rest.trim_end_matches([',', '.']).trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn extract_reference(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let pos = lower.find("reference:")?;
    let rest = text[pos + "reference:".len()..].trim_start();
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    if token.is_empty() { None } else { Some(token) }
}

fn extract_after_ci<'a>(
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
