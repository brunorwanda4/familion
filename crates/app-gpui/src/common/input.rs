//! Text and password input primitives ported from `web/src/components/ui/input.tsx`.
//!
//! Matches `--preset b1oaDsAa` (`base-sera`):
//! - `Input`: `h-10 w-full min-w-0 border-b border-b-input bg-transparent px-0 py-1 text-sm focus-visible:border-b-ring aria-invalid:border-b-destructive disabled:opacity-50`
//! - Preserves `text_field` and `password_field` labeled compound helpers used across
//!   auth, onboarding, quick-entry, and entity modal screens.

use std::sync::{Mutex, OnceLock};

use gpui_kit::component::StyledExt as _;
pub use gpui_kit::component::input::{Input as KitInput, InputContentType, InputState};
use gpui_kit::{
    AnyElement, App, ElementId, Entity, Focusable as _, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, px,
};

use crate::common::button::{Button, ButtonSize};
use crate::common::field::Field;
use crate::common::label::Label;
use crate::common::utils::{PresetSpacing, PresetTokens, StyleComposeExt};
use crate::components::icon::AppIcon;
use crate::safe_area::SoftKeyboardType;
use crate::theme::{FONT_FAMILY, SemanticTheme};

#[derive(Debug, Default)]
struct SoftKeyboardFocusTracker {
    focused_entity: Option<u64>,
    active_type: SoftKeyboardType,
}

impl SoftKeyboardFocusTracker {
    fn update(
        &mut self,
        entity_id: u64,
        is_focused: bool,
        desired_type: SoftKeyboardType,
    ) -> Option<(SoftKeyboardType, bool)> {
        if !is_focused {
            if self.focused_entity == Some(entity_id) {
                self.focused_entity = None;
                if self.active_type != SoftKeyboardType::Default {
                    return Some((SoftKeyboardType::Default, false));
                }
            }
            return None;
        }

        if self.focused_entity == Some(entity_id) && self.active_type == desired_type {
            return None;
        }

        self.focused_entity = Some(entity_id);
        if desired_type != SoftKeyboardType::Default || self.active_type != SoftKeyboardType::Default
        {
            self.active_type = desired_type;
            return Some((desired_type, true));
        }
        None
    }
}

static SOFT_KEYBOARD_TRACKER: OnceLock<Mutex<SoftKeyboardFocusTracker>> = OnceLock::new();

pub(crate) fn sync_soft_keyboard_focus(
    entity_id: u64,
    is_focused: bool,
    desired_type: SoftKeyboardType,
    window: &mut Window,
) {
    let tracker = SOFT_KEYBOARD_TRACKER.get_or_init(|| Mutex::new(SoftKeyboardFocusTracker::default()));
    let transition = tracker
        .lock()
        .ok()
        .and_then(|mut guard| guard.update(entity_id, is_focused, desired_type));

    if let Some((keyboard_type, should_show)) = transition {
        crate::safe_area::platform::set_preferred_soft_keyboard_type(keyboard_type);
        if should_show {
            window.on_next_frame(move |_, _| {
                crate::safe_area::platform::show_soft_keyboard_type(keyboard_type);
            });
        }
    }
}

fn default_soft_keyboard_for_content_type(
    content_type: Option<InputContentType>,
) -> SoftKeyboardType {
    match content_type {
        Some(InputContentType::TelephoneNumber) => SoftKeyboardType::NumberPad,
        _ => SoftKeyboardType::Default,
    }
}

/// Underline text input matching `Input` in `web/src/components/ui/input.tsx`.
#[derive(IntoElement)]
pub struct Input {
    id: Option<ElementId>,
    state: Entity<InputState>,
    content_type: Option<InputContentType>,
    soft_keyboard_type: Option<SoftKeyboardType>,
    disabled: bool,
    invalid: bool,
    borderless: bool,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
}

impl Input {
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            id: None,
            state: state.clone(),
            content_type: None,
            soft_keyboard_type: None,
            disabled: false,
            invalid: false,
            borderless: false,
            prefix: None,
            suffix: None,
            theme: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn content_type(mut self, content_type: InputContentType) -> Self {
        self.content_type = Some(content_type);
        self
    }

    pub fn soft_keyboard_type(mut self, keyboard_type: SoftKeyboardType) -> Self {
        self.soft_keyboard_type = Some(keyboard_type);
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

    /// Removes the bottom underline when nested inside `InputGroup`.
    pub fn borderless(mut self, borderless: bool) -> Self {
        self.borderless = borderless;
        self
    }

    pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
        self.prefix = Some(prefix.into_any_element());
        self
    }

    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }
}

impl Styled for Input {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Input {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let resolved_theme = crate::common::utils::resolve_theme(self.theme.as_ref(), cx);
        let theme = &resolved_theme;
        let tokens = PresetTokens::from_theme(theme);

        let is_focused = self.state.read(cx).focus_handle(cx).is_focused(window);
        let desired_keyboard = self
            .soft_keyboard_type
            .unwrap_or_else(|| default_soft_keyboard_for_content_type(self.content_type));
        sync_soft_keyboard_focus(
            self.state.entity_id().as_u64(),
            is_focused,
            desired_keyboard,
            window,
        );
        let border_bottom = if self.invalid {
            tokens.destructive
        } else if is_focused {
            tokens.ring
        } else {
            tokens.input
        };

        let mut inner = KitInput::new(&self.state)
            .appearance(false)
            .bordered(false)
            .focus_bordered(false)
            .disabled(self.disabled)
            .w_full()
            .px(px(0.0))
            .py(px(4.0))
            .font_family(FONT_FAMILY)
            .text_sm()
            .text_color(tokens.foreground);

        if let Some(id) = self.id {
            inner = inner.id(id);
        }
        if let Some(content_type) = self.content_type {
            inner = inner.content_type(content_type);
        }
        if let Some(prefix) = self.prefix {
            inner = inner.prefix(prefix);
        }
        if let Some(suffix) = self.suffix {
            inner = inner.suffix(suffix);
        }

        div()
            .flex()
            .flex_row()
            .items_center()
            .h(PresetSpacing::CONTROL_DEFAULT) // h-10 (40px)
            .w_full()
            .min_w_0()
            .rounded(tokens.radius_md)
            .cx_when(!self.borderless, |d| {
                d.border_b_1().border_color(border_bottom)
            })
            .preset_disabled(self.disabled)
            .refine_style(&self.style)
            .child(inner)
    }
}

/// Convenience constructor for a themed `--preset b1oaDsAa` [`Input`].
pub fn input_primitive(
    id: impl Into<ElementId>,
    state: &Entity<InputState>,
    theme: &SemanticTheme,
) -> Input {
    Input::new(state).id(id).theme(theme)
}

/// Single-line text input with a label above it and a blinking cursor when focused.
pub fn text_field(
    id: &'static str,
    label: impl Into<SharedString>,
    state: &Entity<InputState>,
    theme: &SemanticTheme,
) -> impl IntoElement {
    labeled(label, input_primitive(id, state, theme), theme)
}

/// Password input: masked by default, with an eye button to reveal or hide the text.
///
/// The owning `InputState` should be created with `.masked(true)`.
pub fn password_field(
    id: &'static str,
    label: impl Into<SharedString>,
    state: &Entity<InputState>,
    theme: &SemanticTheme,
    cx: &App,
) -> impl IntoElement {
    let input = input_primitive(id, state, theme).suffix(mask_toggle(id, state, theme, cx));
    labeled(label, input, theme)
}

/// Eye button that flips the password field between masked and plain text.
pub(crate) fn mask_toggle(
    id: &'static str,
    state: &Entity<InputState>,
    theme: &SemanticTheme,
    cx: &App,
) -> impl IntoElement {
    let masked = state.read(cx).presentation().is_masked();
    let target = state.clone();

    Button::new(ElementId::Name(format!("{id}-mask-toggle").into()))
        .ghost()
        .size(ButtonSize::IconXs)
        .icon(if masked {
            AppIcon::Eye
        } else {
            AppIcon::EyeSlash
        })
        .theme(theme)
        .on_click(move |_, window, cx| {
            target.update(cx, |input, cx| input.toggle_masked(window, cx));
            window.refresh();
        })
}

/// Compact localized `"Show"` / `"Hide"` text toggle for rounded password fields.
pub fn text_mask_toggle(
    id: &'static str,
    state: &Entity<InputState>,
    show_label: impl Into<SharedString>,
    hide_label: impl Into<SharedString>,
    theme: &SemanticTheme,
    cx: &App,
) -> impl IntoElement {
    let masked = state.read(cx).presentation().is_masked();
    let label: SharedString = if masked {
        show_label.into()
    } else {
        hide_label.into()
    };
    let target = state.clone();
    let hover_color = theme.text_primary;

    div()
        .id(ElementId::Name(format!("{id}-text-mask-toggle").into()))
        .px(px(6.0))
        .py(px(4.0))
        .font_family(FONT_FAMILY)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.text_muted)
        .cursor_pointer()
        .hover(move |s| s.text_color(hover_color))
        .on_click(move |_, window, cx| {
            target.update(cx, |input, cx| input.toggle_masked(window, cx));
            window.refresh();
        })
        .child(label)
}

fn labeled(
    label: impl Into<SharedString>,
    input: Input,
    theme: &SemanticTheme,
) -> impl IntoElement {
    Field::new()
        .gap(px(4.0))
        .theme(theme)
        .child(Label::new(label).theme(theme))
        .child(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_content_type_defaults_to_number_pad() {
        assert_eq!(
            default_soft_keyboard_for_content_type(Some(InputContentType::TelephoneNumber)),
            SoftKeyboardType::NumberPad
        );
        assert_eq!(
            default_soft_keyboard_for_content_type(None),
            SoftKeyboardType::Default
        );
    }

    #[test]
    fn soft_keyboard_tracker_switches_between_numeric_and_text_inputs() {
        let mut tracker = SoftKeyboardFocusTracker::default();

        // Focusing phone input requests NumberPad once.
        assert_eq!(
            tracker.update(1, true, SoftKeyboardType::NumberPad),
            Some((SoftKeyboardType::NumberPad, true))
        );
        // Subsequent frames while still focused do not re-trigger IME restart.
        assert_eq!(tracker.update(1, true, SoftKeyboardType::NumberPad), None);

        // Moving focus directly to a text input switches back to Default.
        assert_eq!(
            tracker.update(1, false, SoftKeyboardType::NumberPad),
            Some((SoftKeyboardType::Default, false))
        );
        assert_eq!(
            tracker.update(2, true, SoftKeyboardType::Default),
            Some((SoftKeyboardType::Default, true))
        );

        // Moving between two standard text inputs is a no-op.
        assert_eq!(tracker.update(2, false, SoftKeyboardType::Default), None);
        assert_eq!(tracker.update(3, true, SoftKeyboardType::Default), None);

        // Blurring phone input and refocusing it re-requests NumberPad.
        assert_eq!(
            tracker.update(1, true, SoftKeyboardType::NumberPad),
            Some((SoftKeyboardType::NumberPad, true))
        );
        assert_eq!(
            tracker.update(1, false, SoftKeyboardType::NumberPad),
            Some((SoftKeyboardType::Default, false))
        );
        assert_eq!(
            tracker.update(1, true, SoftKeyboardType::NumberPad),
            Some((SoftKeyboardType::NumberPad, true))
        );
    }
}
