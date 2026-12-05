//! Reusable RWF currency input with live thousand-separator comma formatting.
//!
//! Styled after [`PhoneInput`](crate::common::phone_input::PhoneInput):
//! renders a unified `[RWF | Amount]` control supporting dark & light themes,
//! strips invalid characters, formats integer groups with `,` as the user types,
//! and preserves logical cursor position across live reformatting.

use std::str::FromStr;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::Position;
use gpui_kit::{
    App, Context, ElementId, Entity, Focusable as _, FontWeight, Hsla, InteractiveElement,
    IntoElement, ParentElement, Pixels, RenderOnce, SharedString, StyleRefinement, Styled, Window,
    div, px,
};
use rust_decimal::Decimal;

use crate::common::field::Field;
use crate::common::input::{Input, InputState};
use crate::common::label::Label;
use crate::theme::{SemanticTheme, ThemeMode};

pub const DEFAULT_MONEY_CURRENCY: &str = "RWF";
pub const MONEY_CONTROL_HEIGHT_PX: f32 = 40.0;
pub const MONEY_CONTROL_RADIUS_PX: f32 = 8.0;
pub const MAX_MONEY_INPUT_LEN: usize = 24;

/// Returns `true` when `value` contains only digits, `,`, and at most one `.`.
pub fn is_valid_money_input(value: &str) -> bool {
    if value.len() > MAX_MONEY_INPUT_LEN {
        return false;
    }
    let mut dot_count = 0u8;
    for b in value.bytes() {
        match b {
            b'0'..=b'9' | b',' => {}
            b'.' => {
                dot_count += 1;
                if dot_count > 1 {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

/// Strips commas and invalid characters, keeping digits and at most one decimal dot.
pub fn sanitize_money_raw(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut seen_dot = false;
    for ch in raw.chars() {
        if ch.is_ascii_digit() {
            out.push(ch);
        } else if ch == '.' && !seen_dot {
            seen_dot = true;
            out.push('.');
        }
    }
    out
}

/// Formats a numeric string with thousand-separator commas on its integer part.
///
/// Examples:
/// - `"10000"` -> `"10,000"`
/// - `"1000000"` -> `"1,000,000"`
/// - `"12500.50"` -> `"12,500.50"`
pub fn format_money_with_commas(raw: &str) -> String {
    let cleaned = sanitize_money_raw(raw);
    if cleaned.is_empty() {
        return String::new();
    }

    let (int_part, frac_part) = match cleaned.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (cleaned.as_str(), None),
    };

    let int_bytes = int_part.as_bytes();
    let len = int_bytes.len();
    let mut grouped = String::with_capacity(len + len / 3 + 4);
    for (idx, &b) in int_bytes.iter().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(b as char);
    }

    if let Some(frac) = frac_part {
        grouped.push('.');
        grouped.push_str(frac);
    }
    grouped
}

/// Parses a formatted or raw money string into a [`Decimal`].
pub fn parse_money_decimal(raw: &str) -> Option<Decimal> {
    let cleaned = sanitize_money_raw(raw);
    if cleaned.is_empty() || cleaned == "." {
        return None;
    }
    Decimal::from_str(&cleaned).ok()
}

/// Constructs an [`InputState`] configured for numeric RWF entry.
pub fn money_input_state(
    placeholder: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut Context<InputState>,
) -> InputState {
    InputState::new(window, cx)
        .placeholder(placeholder)
        .validate(|text, _| is_valid_money_input(text))
}

/// Live-formats a money [`InputState`] on change while preserving cursor position.
///
/// Returns the formatted string so callers can sync their form state.
pub fn handle_money_input_change(
    input: &mut InputState,
    window: &mut Window,
    cx: &mut Context<InputState>,
) -> String {
    let current = input.value().to_string();
    let cursor_byte = input.cursor().min(current.len());

    let mut seen_dot = false;
    let mut logical_idx = 0usize;
    for ch in current[..cursor_byte].chars() {
        if ch.is_ascii_digit() {
            logical_idx += 1;
        } else if ch == '.' && !seen_dot {
            seen_dot = true;
            logical_idx += 1;
        }
    }

    let formatted = format_money_with_commas(&current);
    if formatted != current {
        let new_col = if logical_idx == 0 {
            0usize
        } else {
            let mut seen = 0usize;
            let mut col = formatted.len();
            for (idx, ch) in formatted.char_indices() {
                if ch != ',' {
                    seen += 1;
                    if seen == logical_idx {
                        col = idx + ch.len_utf8();
                        break;
                    }
                }
            }
            col
        };

        input.set_value(formatted.clone(), window, cx);
        input.set_cursor_position(Position::new(0, new_col as u32), window, cx);
    }

    formatted
}

/// Programmatically sets a money [`InputState`] using comma-formatted currency digits.
pub fn set_money_input_value(
    state: &Entity<InputState>,
    raw: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let formatted = format_money_with_commas(raw);
    state.update(cx, |input, cx| input.set_value(formatted, window, cx));
}

/// Reusable currency amount input with an `RWF` prefix badge and live comma formatting.
#[derive(IntoElement)]
pub struct MoneyInput {
    id: ElementId,
    state: Entity<InputState>,
    label: Option<SharedString>,
    currency_code: SharedString,
    height: Pixels,
    radius: Pixels,
    disabled: bool,
    invalid: bool,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
}

impl MoneyInput {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: None,
            currency_code: DEFAULT_MONEY_CURRENCY.into(),
            height: px(MONEY_CONTROL_HEIGHT_PX),
            radius: px(MONEY_CONTROL_RADIUS_PX),
            disabled: false,
            invalid: false,
            theme: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn currency_code(mut self, code: impl Into<SharedString>) -> Self {
        self.currency_code = code.into();
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = height;
        self
    }

    pub fn radius(mut self, radius: Pixels) -> Self {
        self.radius = radius;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }
}

impl Styled for MoneyInput {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for MoneyInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let resolved_theme = crate::common::utils::resolve_theme(self.theme.as_ref(), cx);
        let theme = &resolved_theme;
        let is_dark = theme.mode == ThemeMode::Dark;
        let is_focused = !self.disabled && self.state.read(cx).focus_handle(cx).is_focused(window);

        let border_color: Hsla = if self.invalid {
            theme.expense_color
        } else if is_focused {
            theme.primary_hover
        } else if is_dark {
            theme.text_primary.opacity(0.16)
        } else {
            theme.border_subtle
        };

        let divider_color: Hsla = if is_dark {
            theme.text_primary.opacity(0.14)
        } else {
            theme.border_subtle
        };

        let badge_bg: Hsla = if is_dark {
            theme.bg_elevated.opacity(0.55)
        } else {
            theme.bg_canvas
        };

        let mut control = div()
            .id(self.id)
            .w_full()
            .h(self.height)
            .rounded(self.radius)
            .border_1()
            .border_color(border_color)
            .bg(theme.bg_canvas)
            .flex()
            .flex_row()
            .items_center()
            .overflow_hidden()
            .child(
                div()
                    .h_full()
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(badge_bg)
                    .border_r_1()
                    .border_color(divider_color)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_muted)
                            .child(self.currency_code),
                    ),
            )
            .child(
                div().flex_1().min_w_0().px(px(12.0)).child(
                    Input::new(&self.state)
                        .borderless(true)
                        .disabled(self.disabled)
                        .invalid(self.invalid)
                        .theme(theme),
                ),
            );

        if self.disabled {
            control = control.opacity(0.55);
        }

        if let Some(label) = self.label {
            Field::new()
                .gap(px(6.0))
                .theme(theme)
                .refine_style(&self.style)
                .child(Label::new(label).theme(theme))
                .child(control)
                .into_any_element()
        } else {
            control.refine_style(&self.style).into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_money_strings_with_commas() {
        assert_eq!(format_money_with_commas(""), "");
        assert_eq!(format_money_with_commas("500"), "500");
        assert_eq!(format_money_with_commas("1000"), "1,000");
        assert_eq!(format_money_with_commas("10000"), "10,000");
        assert_eq!(format_money_with_commas("1000000"), "1,000,000");
        assert_eq!(format_money_with_commas("1,000,000"), "1,000,000");
        assert_eq!(format_money_with_commas("45000.75"), "45,000.75");
        assert_eq!(format_money_with_commas("45abc000"), "45,000");
    }

    #[test]
    fn parses_formatted_money_into_decimal() {
        assert_eq!(parse_money_decimal(""), None);
        assert_eq!(parse_money_decimal("."), None);
        assert_eq!(parse_money_decimal("10,000"), Some(Decimal::new(10000, 0)));
        assert_eq!(
            parse_money_decimal("1,000,000.50"),
            Some(Decimal::new(100000050, 2))
        );
    }

    #[test]
    fn validates_allowed_money_characters() {
        assert!(is_valid_money_input(""));
        assert!(is_valid_money_input("10,000"));
        assert!(is_valid_money_input("1,000,000.50"));
        assert!(!is_valid_money_input("10,000a"));
        assert!(!is_valid_money_input("10.00.0"));
        assert!(!is_valid_money_input("-500"));
    }
}
