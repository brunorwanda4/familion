//! Floating-label input primitive ported from `web/src/components/comp-32.tsx`.
//!
//! Composes [`crate::common::input::Input`] with an animated label driven by
//! GPUI's stateful [`SpringAnimation`]:
//! - When unfocused and empty, the label rests vertically centered inside the
//!   input (`text-sm`, `muted_foreground/70`, `FontWeight::NORMAL`, `cursor_text`),
//!   and clicking it focuses the underlying `InputState`.
//! - When focused or containing text, the label smoothly springs upward to the
//!   top edge (`text-xs`, `foreground`, `FontWeight::MEDIUM`).
//! - Supports both `--preset b1oaDsAa` underline inputs (`FloatingInputVariant::Underline`)
//!   and full-border inputs with a background cutout pill (`FloatingInputVariant::Outline`).
//!
//! Note: Create the owning `InputState` with an empty placeholder
//! (`InputState::new(window, cx)`) so the resting label acts as the prompt
//! without overlapping a static placeholder.

use gpui_kit::component::StyledExt as _;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, ElementId, Entity, Focusable as _, FontWeight, Hsla,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, RenderOnce, Rgba,
    SharedString, SpringAnimation, SpringConfig, StyleRefinement, Styled, Window, div, px,
};

use crate::common::input::{Input, InputState, mask_toggle};
use crate::common::utils::{PresetRadius, PresetTokens, StyleComposeExt};
use crate::theme::{FONT_FAMILY, SemanticTheme, ThemeConfig, ThemeMode};

const LABEL_TOP_RESERVE: f32 = 8.0;
const RESTING_LABEL_FONT_PX: f32 = 14.0;
const FLOATED_LABEL_FONT_PX: f32 = 12.0;
const RESTING_LABEL_HEIGHT_PX: f32 = 18.0;
const FLOATED_LABEL_HEIGHT_PX: f32 = 16.0;
const CONTROL_HEIGHT_PX: f32 = 40.0;
const OUTLINE_HORIZONTAL_PADDING_PX: f32 = 12.0;
const OUTLINE_LABEL_PILL_PX: f32 = 8.0;
const OUTLINE_LABEL_LEFT_PX: f32 = 4.0;
const DEFAULT_PREFIX_INSET_PX: f32 = 24.0;

/// Visual frame variant for [`FloatingInput`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FloatingInputVariant {
    /// `--preset b1oaDsAa` underline input (`border_b_1`) via [`Input`].
    #[default]
    Underline,
    /// Full 1px outline (`border_1`) where the floated label pill masks the top border line.
    Outline,
}

/// Text input with an overlapping spring-animated floating label.
#[derive(IntoElement)]
pub struct FloatingInput {
    id: ElementId,
    label: SharedString,
    state: Entity<InputState>,
    variant: FloatingInputVariant,
    disabled: bool,
    invalid: bool,
    required: bool,
    on_surface: bool,
    ring_enabled: bool,
    radius: Option<Pixels>,
    height_px: Option<f32>,
    horizontal_padding_px: Option<f32>,
    bg_color: Option<Hsla>,
    border_color: Option<Hsla>,
    focus_border_color: Option<Hsla>,
    label_bg: Option<Hsla>,
    resting_left_inset: Option<f32>,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
}

impl FloatingInput {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        state: &Entity<InputState>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            state: state.clone(),
            variant: FloatingInputVariant::Underline,
            disabled: false,
            invalid: false,
            required: false,
            on_surface: false,
            ring_enabled: true,
            radius: None,
            height_px: None,
            horizontal_padding_px: None,
            bg_color: None,
            border_color: None,
            focus_border_color: None,
            label_bg: None,
            resting_left_inset: None,
            prefix: None,
            suffix: None,
            theme: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn variant(mut self, variant: FloatingInputVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Uses the underline `--preset b1oaDsAa` [`Input`] frame (default).
    pub fn underline(self) -> Self {
        self.variant(FloatingInputVariant::Underline)
    }

    /// Uses a full 1px outline where the floated label masks the top border.
    pub fn outlined(self) -> Self {
        self.variant(FloatingInputVariant::Outline)
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Uses `tokens.card` instead of `tokens.background` for the floated label pill
    /// when placed inside a `Card`, `Dialog`, or `Sheet`.
    pub fn on_surface(mut self) -> Self {
        self.on_surface = true;
        self
    }

    /// Enables or disables the outer focus/invalid ring shadow in `Outline` mode.
    pub fn ring(mut self, enabled: bool) -> Self {
        self.ring_enabled = enabled;
        self
    }

    /// Sets corner radius for `Outline` mode (defaults to sharp `--preset b1oaDsAa` corners).
    pub fn radius(mut self, radius: impl Into<Pixels>) -> Self {
        self.radius = Some(radius.into());
        self
    }

    /// Sets the height of the input box (defaults to `40.0px`) and adjusts resting label alignment.
    pub fn height_px(mut self, height_px: f32) -> Self {
        self.height_px = Some(height_px.max(32.0));
        self
    }

    /// Sets horizontal inner padding for `Outline` mode (defaults to `12.0px`).
    pub fn horizontal_padding(mut self, padding_px: f32) -> Self {
        self.horizontal_padding_px = Some(padding_px.max(0.0));
        self
    }

    /// Overrides container background color in `Outline` mode.
    pub fn bg_color(mut self, color: impl Into<Hsla>) -> Self {
        self.bg_color = Some(color.into());
        self
    }

    /// Overrides resting border color in `Outline` mode.
    pub fn border_color(mut self, color: impl Into<Hsla>) -> Self {
        self.border_color = Some(color.into());
        self
    }

    /// Overrides focused border color in `Outline` mode.
    pub fn focus_border_color(mut self, color: impl Into<Hsla>) -> Self {
        self.focus_border_color = Some(color.into());
        self
    }

    /// Overrides the background color of the floated label pill in `Outline` mode.
    pub fn label_bg(mut self, color: impl Into<Hsla>) -> Self {
        self.label_bg = Some(color.into());
        self
    }

    /// Overrides the resting horizontal offset (useful when `prefix` has custom width).
    pub fn resting_left_inset(mut self, px_offset: f32) -> Self {
        self.resting_left_inset = Some(px_offset);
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

impl Styled for FloatingInput {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for FloatingInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let fallback_theme = SemanticTheme::from_config(
            &ThemeConfig::default(),
            if gpui_kit::component::Theme::global(cx).mode.is_dark() {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
        );
        let theme = self.theme.as_ref().unwrap_or(&fallback_theme);
        let tokens = PresetTokens::from_theme(theme);

        let is_focused = self.state.read(cx).focus_handle(cx).is_focused(window);
        let has_value = self.state.read(cx).text().len() > 0;
        let is_floated = is_focused || has_value;
        let has_prefix = self.prefix.is_some();
        let control_height = self.height_px.unwrap_or(CONTROL_HEIGHT_PX);
        let h_padding = self
            .horizontal_padding_px
            .unwrap_or(OUTLINE_HORIZONTAL_PADDING_PX);
        let radius = self.radius.unwrap_or(PresetRadius::NONE);

        let input_id = ElementId::Name(format!("{}-input", self.id).into());
        let spring_id = ElementId::Name(format!("{}-label-spring", self.id).into());

        let mut input = Input::new(&self.state)
            .id(input_id)
            .disabled(self.disabled)
            .invalid(self.invalid)
            .borderless(matches!(self.variant, FloatingInputVariant::Outline))
            .theme(theme);

        if let Some(prefix) = self.prefix {
            input = input.prefix(prefix);
        }
        if let Some(suffix) = self.suffix {
            input = input.suffix(suffix);
        }

        let control_frame = match self.variant {
            FloatingInputVariant::Underline => input.into_any_element(),
            FloatingInputVariant::Outline => {
                let border_color = if self.invalid {
                    tokens.destructive
                } else if is_focused {
                    self.focus_border_color.unwrap_or(tokens.ring)
                } else {
                    self.border_color.unwrap_or(tokens.input)
                };

                let mut frame = div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .h(px(control_height))
                    .w_full()
                    .min_w_0()
                    .px(px(h_padding))
                    .rounded(radius)
                    .border_1()
                    .border_color(border_color)
                    .cx_when_some(self.bg_color, |d, bg| d.bg(bg));

                if self.ring_enabled {
                    frame = frame.preset_ring(is_focused, self.invalid, theme);
                }

                frame
                    .preset_disabled(self.disabled)
                    .child(input)
                    .into_any_element()
            }
        };

        let resting_color = if self.invalid {
            tokens.destructive.opacity(0.8)
        } else {
            tokens.muted_foreground.opacity(0.7)
        };
        let floated_color = if self.invalid {
            tokens.destructive
        } else {
            tokens.foreground
        };
        let pill_bg = self.label_bg.unwrap_or(if self.on_surface {
            tokens.card
        } else {
            tokens.background
        });

        let (resting_left, floated_left, pill_px) = match self.variant {
            FloatingInputVariant::Underline => {
                let rest = self.resting_left_inset.unwrap_or(if has_prefix {
                    DEFAULT_PREFIX_INSET_PX
                } else {
                    0.0
                });
                (rest, 0.0, 0.0)
            }
            FloatingInputVariant::Outline => {
                let label_left_base = if let Some(hp) = self.horizontal_padding_px {
                    (hp - OUTLINE_LABEL_PILL_PX).max(OUTLINE_LABEL_LEFT_PX)
                } else {
                    OUTLINE_LABEL_LEFT_PX
                };
                let rest = self
                    .resting_left_inset
                    .map(|inset| label_left_base + inset)
                    .unwrap_or(if has_prefix {
                        label_left_base + DEFAULT_PREFIX_INSET_PX
                    } else {
                        label_left_base
                    });
                (rest, label_left_base, OUTLINE_LABEL_PILL_PX)
            }
        };

        let target = if is_floated { 1.0 } else { 0.0 };
        let spring = SpringAnimation::new(SpringConfig::new(500.0, 44.0, 1.0)).to(target);

        let label_text = self.label;
        let required = self.required;
        let destructive = tokens.destructive;
        let is_outline = matches!(self.variant, FloatingInputVariant::Outline);
        let focus_target = (!is_floated && !self.disabled).then(|| self.state.clone());

        let label_el = div()
            .absolute()
            .flex()
            .flex_row()
            .items_center()
            .font_family(FONT_FAMILY)
            .cx_when(!is_floated && !self.disabled, |d| d.cursor_text())
            .cx_when_some(focus_target, |d, state_to_focus| {
                d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    state_to_focus.update(cx, |s, cx| s.focus(window, cx));
                    cx.stop_propagation();
                })
            })
            .with_spring(spring_id, spring, move |el, t| {
                let metrics =
                    interpolate_label_metrics(t, resting_left, floated_left, control_height);
                let color = lerp_hsla(resting_color, floated_color, metrics.progress);
                let weight = if metrics.progress >= 0.5 {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                };

                let mut pill = div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .h(px(metrics.height_px))
                    .px(px(pill_px))
                    .rounded(px(4.0))
                    .text_size(px(metrics.font_px))
                    .font_weight(weight)
                    .text_color(color)
                    .cx_when(is_outline && metrics.progress > 0.01, |d| {
                        d.bg(pill_bg.opacity(metrics.progress))
                    })
                    .child(label_text);

                if required {
                    pill = pill.child(div().text_color(destructive).child("*"));
                }

                el.top(px(metrics.top_px))
                    .left(px(metrics.left_px))
                    .child(pill)
            });

        div()
            .relative()
            .w_full()
            .min_w_0()
            .pt(px(LABEL_TOP_RESERVE))
            .preset_disabled(self.disabled)
            .refine_style(&self.style)
            .child(control_frame)
            .child(label_el)
    }
}

/// Convenience constructor for a themed [`FloatingInput`] text field.
pub fn floating_text_field(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    state: &Entity<InputState>,
    theme: &SemanticTheme,
) -> FloatingInput {
    FloatingInput::new(id, label, state).theme(theme)
}

/// Convenience constructor for a masked [`FloatingInput`] with an eye reveal toggle.
///
/// The owning `InputState` should be created with `.masked(true)`.
pub fn floating_password_field(
    id: &'static str,
    label: impl Into<SharedString>,
    state: &Entity<InputState>,
    theme: &SemanticTheme,
    cx: &App,
) -> FloatingInput {
    FloatingInput::new(id, label, state)
        .theme(theme)
        .suffix(mask_toggle(id, state, theme, cx))
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LabelMetrics {
    progress: f32,
    top_px: f32,
    left_px: f32,
    height_px: f32,
    font_px: f32,
}

fn interpolate_label_metrics(
    t: f32,
    resting_left: f32,
    floated_left: f32,
    control_height_px: f32,
) -> LabelMetrics {
    let progress = t.clamp(0.0, 1.0);
    let resting_top =
        LABEL_TOP_RESERVE + (control_height_px / 2.0) - (RESTING_LABEL_HEIGHT_PX / 2.0);
    let floated_top = LABEL_TOP_RESERVE - (FLOATED_LABEL_HEIGHT_PX / 2.0);

    LabelMetrics {
        progress,
        top_px: resting_top + (floated_top - resting_top) * t,
        left_px: resting_left + (floated_left - resting_left) * progress,
        height_px: RESTING_LABEL_HEIGHT_PX
            + (FLOATED_LABEL_HEIGHT_PX - RESTING_LABEL_HEIGHT_PX) * progress,
        font_px: RESTING_LABEL_FONT_PX + (FLOATED_LABEL_FONT_PX - RESTING_LABEL_FONT_PX) * progress,
    }
}

fn lerp_hsla(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    let a = Rgba::from(from);
    let b = Rgba::from(to);
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_metrics_match_resting_and_floated_endpoints() {
        let resting = interpolate_label_metrics(0.0, 4.0, 4.0, CONTROL_HEIGHT_PX);
        assert_eq!(resting.progress, 0.0);
        assert_eq!(resting.top_px, 19.0);
        assert_eq!(resting.left_px, 4.0);
        assert_eq!(resting.height_px, 18.0);
        assert_eq!(resting.font_px, 14.0);

        let floated = interpolate_label_metrics(1.0, 24.0, 0.0, CONTROL_HEIGHT_PX);
        assert_eq!(floated.progress, 1.0);
        assert_eq!(floated.top_px, 0.0);
        assert_eq!(floated.left_px, 0.0);
        assert_eq!(floated.height_px, 16.0);
        assert_eq!(floated.font_px, 12.0);
    }

    #[test]
    fn label_metrics_center_inside_custom_48px_height() {
        let resting = interpolate_label_metrics(0.0, 6.0, 6.0, 48.0);
        assert_eq!(resting.top_px, 23.0);
        assert_eq!(resting.left_px, 6.0);

        let floated = interpolate_label_metrics(1.0, 6.0, 6.0, 48.0);
        assert_eq!(floated.top_px, 0.0);
        assert_eq!(floated.left_px, 6.0);
    }

    #[test]
    fn color_interpolation_reaches_exact_endpoints() {
        let cfg = ThemeConfig::default();
        let theme = SemanticTheme::from_config(&cfg, ThemeMode::Light);
        let tokens = PresetTokens::from_theme(&theme);

        let from = tokens.muted_foreground.opacity(0.7);
        let to = tokens.foreground;

        let start = Rgba::from(lerp_hsla(from, to, 0.0));
        let end = Rgba::from(lerp_hsla(from, to, 1.0));
        let expected_start = Rgba::from(from);
        let expected_end = Rgba::from(to);

        assert!((start.a - expected_start.a).abs() < 1e-4);
        assert!((end.r - expected_end.r).abs() < 1e-4);
        assert!((end.a - expected_end.a).abs() < 1e-4);
    }
}
