use rust_decimal::Decimal;
use std::str::FromStr;

/// Parse a numeric string that may contain comma thousand separators (e.g. "14,400", "500.00").
pub fn parse_decimal_str(raw: &str) -> Option<Decimal> {
    let cleaned: String = raw.trim().chars().filter(|c| *c != ',').collect();
    if cleaned.is_empty() || !cleaned.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    Decimal::from_str(&cleaned).ok()
}

/// Read a number token starting at `s[0]` (digits, commas, optional single decimal point).
/// Returns `(parsed_decimal, byte_len_consumed)`.
pub fn read_leading_number(s: &str) -> Option<(Decimal, usize)> {
    let mut end = 0;
    let mut seen_dot = false;
    let mut has_digit = false;
    for (idx, ch) in s.char_indices() {
        if ch.is_ascii_digit() {
            has_digit = true;
            end = idx + ch.len_utf8();
        } else if ch == ',' && has_digit {
            end = idx + 1;
        } else if ch == '.' && !seen_dot && has_digit {
            // Only treat '.' as decimal separator if followed by a digit.
            let rest = &s[idx + 1..];
            if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                seen_dot = true;
                end = idx + 1;
            } else {
                break;
            }
        } else {
            break;
        }
    }
    if !has_digit {
        return None;
    }
    let slice = s[..end].trim_end_matches(',');
    let val = parse_decimal_str(slice)?;
    Some((val, slice.len()))
}

/// Extract an amount adjacent to `RWF` (either `RWF 60000` / `RWF20` or `60000 RWF` / `14,400 RWF`).
pub fn extract_rwf_amount(text: &str) -> Option<Decimal> {
    let lower = text.to_ascii_lowercase();
    let mut search_from = 0;
    while let Some(pos) = lower[search_from..].find("rwf") {
        let abs_pos = search_from + pos;
        let after = text[abs_pos + 3..].trim_start_matches([' ', ':']);
        if let Some((val, _)) = read_leading_number(after) {
            return Some(val);
        }
        let before = text[..abs_pos].trim_end();
        if let Some(token) = before.split_whitespace().last() {
            let trimmed = token.trim_start_matches(|c: char| !c.is_ascii_digit());
            if let Some(val) = parse_decimal_str(trimmed) {
                return Some(val);
            }
        }
        search_from = abs_pos + 3;
    }
    None
}

/// Extract transaction fee from labels like `Fee 0 RWF`, `Fee : 20 RWF`, `Service fee: RWF20`.
pub fn extract_fee(text: &str) -> Option<Decimal> {
    let lower = text.to_ascii_lowercase();
    for marker in ["service fee", "fee"] {
        if let Some(pos) = lower.find(marker) {
            let tail = &text[pos + marker.len()..];
            if let Some(val) = extract_rwf_amount(tail) {
                return Some(val);
            }
        }
    }
    None
}

/// Extract post-transaction balance from `Balance:`, `New Balance:`, `Your new balance:`, `Balance `.
pub fn extract_balance(text: &str) -> Option<Decimal> {
    let lower = text.to_ascii_lowercase();
    for marker in ["your new balance", "new balance", "balance"] {
        if let Some(pos) = lower.find(marker) {
            let tail = &text[pos + marker.len()..];
            if let Some(val) = extract_rwf_amount(tail) {
                return Some(val);
            }
        }
    }
    None
}
