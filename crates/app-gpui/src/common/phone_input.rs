//! Reusable digits-only phone number input with Rwanda (`+250`) country prefix.
//!
//! Enforces ASCII-digit-only entry via `phone_input_state` (`InputState::validate`),
//! sets `InputContentType::TelephoneNumber` for virtual/browser numeric keypads,
//! and renders a unified rounded `[Flag +250 | Digits]` control supporting dark & light modes.

use gpui_kit::component::StyledExt as _;
use gpui_kit::{
    AnyElement, App, Context, ElementId, Entity, Focusable as _, FontWeight, Hsla,
    InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, px,
};
use umuryango_i18n::Locale;

use crate::common::field::Field;
use crate::common::input::{Input, InputContentType, InputState};
use crate::common::label::Label;
use crate::common::utils::StyleComposeExt as _;
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon, locale_flag};
use crate::safe_area::SoftKeyboardType;
use crate::theme::{SemanticTheme, ThemeMode, hex_to_hsla};

pub const DEFAULT_PHONE_COUNTRY_CODE: &str = "+250";
pub const PHONE_CONTROL_HEIGHT_PX: f32 = 48.0;
pub const PHONE_CONTROL_RADIUS_PX: f32 = 12.0;
pub const MAX_PHONE_DIGITS: usize = 15;

/// Returns `true` when `value` contains only ASCII digits (`0..=9`) within `MAX_PHONE_DIGITS`.
pub fn is_valid_phone_digits(value: &str) -> bool {
    value.len() <= MAX_PHONE_DIGITS && value.bytes().all(|b| b.is_ascii_digit())
}

/// Strips any non-digit characters and truncates to `MAX_PHONE_DIGITS`.
pub fn sanitize_phone_digits(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_digit)
        .take(MAX_PHONE_DIGITS)
        .collect()
}

/// Constructs an [`InputState`] configured for digits-only phone number entry.
pub fn phone_input_state(
    placeholder: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut Context<InputState>,
) -> InputState {
    InputState::new(window, cx)
        .placeholder(placeholder)
        .validate(|text, _| is_valid_phone_digits(text))
}

/// Programmatically sets a phone [`InputState`] after stripping non-digit characters.
pub fn set_phone_input_value(
    state: &Entity<InputState>,
    raw: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let digits = sanitize_phone_digits(raw);
    state.update(cx, |input, cx| input.set_value(digits, window, cx));
}

/// Reusable phone number input with circular flag + calling code badge and digits-only text box.
#[derive(IntoElement)]
pub struct PhoneInput {
    id: ElementId,
    state: Entity<InputState>,
    label: Option<SharedString>,
    country_code: SharedString,
    flag_locale: Locale,
    show_country_chevron: bool,
    custom_prefix: Option<AnyElement>,
    height: Pixels,
    radius: Pixels,
    disabled: bool,
    invalid: bool,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
}

impl PhoneInput {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: None,
            country_code: DEFAULT_PHONE_COUNTRY_CODE.into(),
            flag_locale: Locale::Rw,
            show_country_chevron: false,
            custom_prefix: None,
            height: px(PHONE_CONTROL_HEIGHT_PX),
            radius: px(PHONE_CONTROL_RADIUS_PX),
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

    pub fn country_code(mut self, code: impl Into<SharedString>) -> Self {
        self.country_code = code.into();
        self
    }

    pub fn flag_locale(mut self, locale: Locale) -> Self {
        self.flag_locale = locale;
        self
    }

    pub fn show_country_chevron(mut self, show: bool) -> Self {
        self.show_country_chevron = show;
        self
    }

    pub fn country_prefix(mut self, prefix: impl IntoElement) -> Self {
        self.custom_prefix = Some(prefix.into_any_element());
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

impl Styled for PhoneInput {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for PhoneInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let resolved_theme = crate::common::utils::resolve_theme(self.theme.as_ref(), cx);
        let theme = &resolved_theme;
        let is_dark = theme.mode == ThemeMode::Dark;
        let is_focused = !self.disabled && self.state.read(cx).focus_handle(cx).is_focused(window);

        let border_color: Hsla = if self.invalid {
            theme.expense_color
        } else if is_focused {
            hex_to_hsla("#FFC700").opacity(0.65)
        } else if is_dark {
            theme.text_primary.opacity(0.14)
        } else {
            theme.border_subtle
        };

        let bg_color: Hsla = if is_dark {
            theme.bg_surface.opacity(0.88)
        } else {
            theme.bg_surface
        };

        let divider_color: Hsla = if is_dark {
            theme.text_primary.opacity(0.14)
        } else {
            theme.border_subtle
        };

        let prefix_el =
            if let Some(custom) = self.custom_prefix {
                custom
            } else {
                div()
                    .h_full()
                    .px(px(14.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .border_r_1()
                    .border_color(divider_color)
                    .child(
                        div()
                            .size(px(22.0))
                            .rounded_full()
                            .overflow_hidden()
                            .flex_shrink_0()
                            .child(locale_flag(self.flag_locale, 22.0)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_primary)
                            .child(self.country_code),
                    )
                    .children(self.show_country_chevron.then(|| {
                        app_icon(AppIcon::ChevronDown, IconSize::Xs, IconTone::Muted, theme)
                    }))
                    .into_any_element()
            };

        let mut control = div()
            .id(self.id)
            .w_full()
            .h(self.height)
            .rounded(self.radius)
            .cx_when(is_focused && !self.invalid, |d| d.border_2())
            .cx_when(!is_focused || self.invalid, |d| d.border_1())
            .border_color(border_color)
            .bg(bg_color)
            .flex()
            .flex_row()
            .items_center()
            .overflow_hidden()
            .child(prefix_el)
            .child(
                div().flex_1().min_w_0().px(px(14.0)).child(
                    Input::new(&self.state)
                        .borderless(true)
                        .content_type(InputContentType::TelephoneNumber)
                        .soft_keyboard_type(SoftKeyboardType::NumberPad)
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
    fn validates_ascii_digits_only() {
        assert!(is_valid_phone_digits(""));
        assert!(is_valid_phone_digits("788123456"));
        assert!(is_valid_phone_digits("0788123456"));
        assert!(is_valid_phone_digits("250788123456"));
        assert!(is_valid_phone_digits("123456789012345"));

        assert!(!is_valid_phone_digits("788 123 456"));
        assert!(!is_valid_phone_digits("+250788123456"));
        assert!(!is_valid_phone_digits("788abc456"));
        assert!(!is_valid_phone_digits("788-123-456"));
        assert!(!is_valid_phone_digits("1234567890123456"));
    }

    #[test]
    fn sanitizes_mixed_phone_strings_to_digits() {
        assert_eq!(sanitize_phone_digits("+250 788-123 456"), "250788123456");
        assert_eq!(sanitize_phone_digits("(078) 812-3456 abc"), "0788123456");
        assert_eq!(
            sanitize_phone_digits("1234567890123456789"),
            "123456789012345"
        );
    }
}
