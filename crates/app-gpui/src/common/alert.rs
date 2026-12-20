//! Inline callout alert primitives ported from `web/src/components/ui/alert.tsx`.
//!
//! Matches `--preset b1oaDsAa` (`base-sera`):
//! - `Alert`: responsive flex callout with an optional `3px` left accent stripe
//!   (`bg-foreground` on `Default`, `bg-destructive` on `Destructive`)
//! - `AlertTitle` (`text-sm font-semibold`), `AlertDescription` (`text-sm text-muted-foreground`),
//!   `AlertAction` (inline flex slot on tablet/desktop, stacked bottom-right row on narrow mobile).

use gpui_kit::component::StyledExt as _;
pub use gpui_kit::component::alert::Alert as KitAlert;
use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, px,
};

use crate::common::utils::{PresetTokens, StyleComposeExt};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::hooks::use_mobile::viewport_width;
use crate::theme::{FONT_FAMILY, SemanticTheme};

const ALERT_COMPACT_BREAKPOINT_PX: f32 = 640.0;

/// Visual intent matching `alertVariants.variant` in `web/src/components/ui/alert.tsx`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlertVariant {
    #[default]
    Default,
    Destructive,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlertLayout {
    pub compact: bool,
    pub pad_x: f32,
    pub pad_y: f32,
}

impl AlertLayout {
    pub fn compute(raw_vw: f32) -> Self {
        let compact = if raw_vw > 0.0 {
            raw_vw < ALERT_COMPACT_BREAKPOINT_PX
        } else {
            gpui_kit::is_mobile()
        };
        Self {
            compact,
            pad_x: if compact { 12.0 } else { 16.0 },
            pad_y: if compact { 10.0 } else { 12.0 },
        }
    }
}

fn resolve_theme(explicit: Option<&SemanticTheme>, cx: &App) -> SemanticTheme {
    crate::common::utils::resolve_theme(explicit, cx)
}

/// Inline status banner matching `Alert` in `web/src/components/ui/alert.tsx`.
#[derive(IntoElement)]
pub struct Alert {
    variant: AlertVariant,
    accent_bar: bool,
    icon: Option<AppIcon>,
    action: Option<AnyElement>,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Default for Alert {
    fn default() -> Self {
        Self::new()
    }
}

impl Alert {
    pub fn new() -> Self {
        Self {
            variant: AlertVariant::Default,
            accent_bar: true,
            icon: None,
            action: None,
            theme: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    pub fn variant(mut self, variant: AlertVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn accent_bar(mut self, show: bool) -> Self {
        self.accent_bar = show;
        self
    }

    pub fn destructive(self) -> Self {
        self.variant(AlertVariant::Destructive)
    }

    pub fn icon(mut self, icon: AppIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }
}

impl Styled for Alert {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Alert {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Alert {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = resolve_theme(self.theme.as_ref(), cx);
        let tokens = PresetTokens::from_theme(&theme);
        let layout = AlertLayout::compute(viewport_width(window));

        let (fg, stripe, icon_tone) = match self.variant {
            AlertVariant::Default => (tokens.card_foreground, tokens.foreground, IconTone::Default),
            AlertVariant::Destructive => {
                (tokens.destructive, tokens.destructive, IconTone::Expense)
            }
        };

        let multi_line_body = self.children.len() > 1;
        let body = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .children(self.children);

        let mut leading_and_body = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_row()
            .cx_when(multi_line_body || layout.compact, |d| d.items_start())
            .cx_when(!multi_line_body && !layout.compact, |d| d.items_center())
            .gap(px(10.0));

        if let Some(icon) = self.icon {
            leading_and_body = leading_and_body.child(
                div()
                    .cx_when(multi_line_body || layout.compact, |d| d.pt(px(2.0)))
                    .flex_shrink_0()
                    .child(app_icon(icon, IconSize::Md, icon_tone, &theme)),
            );
        }

        leading_and_body = leading_and_body.child(body);

        let mut root = div()
            .relative()
            .overflow_hidden()
            .w_full()
            .px(px(layout.pad_x))
            .py(px(layout.pad_y))
            .rounded(tokens.radius_lg)
            .border_1()
            .border_color(tokens.border)
            .bg(tokens.card)
            .font_family(FONT_FAMILY)
            .text_sm()
            .text_color(fg)
            .flex()
            .refine_style(&self.style)
            .cx_when(self.accent_bar, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(0.0))
                        .bottom(px(0.0))
                        .left(px(0.0))
                        .w(px(3.0))
                        .bg(stripe),
                )
            });

        if layout.compact {
            root = root
                .flex_col()
                .gap(px(10.0))
                .child(leading_and_body.w_full());
            if let Some(action) = self.action {
                root = root.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .child(action),
                );
            }
        } else {
            root = root
                .flex_row()
                .cx_when(multi_line_body, |d| d.items_start())
                .cx_when(!multi_line_body, |d| d.items_center())
                .justify_between()
                .gap(px(12.0))
                .child(leading_and_body);
            if let Some(action) = self.action {
                root = root.child(div().flex_shrink_0().flex().items_center().child(action));
            }
        }

        root
    }
}

/// Primary heading inside [`Alert`] (`AlertTitle` in `alert.tsx`).
#[derive(IntoElement)]
pub struct AlertTitle {
    text: SharedString,
    style: StyleRefinement,
}

impl AlertTitle {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for AlertTitle {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AlertTitle {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .w_full()
            .min_w_0()
            .font_family(FONT_FAMILY)
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .refine_style(&self.style)
            .child(self.text)
    }
}

/// Supporting detail inside [`Alert`] (`AlertDescription` in `alert.tsx`).
#[derive(IntoElement)]
pub struct AlertDescription {
    text: SharedString,
    destructive: bool,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
}

impl AlertDescription {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            destructive: false,
            theme: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }
}

impl Styled for AlertDescription {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AlertDescription {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = resolve_theme(self.theme.as_ref(), cx);
        let tokens = PresetTokens::from_theme(&theme);
        let fg = if self.destructive {
            tokens.destructive.opacity(0.90)
        } else {
            tokens.muted_foreground
        };
        div()
            .w_full()
            .min_w_0()
            .font_family(FONT_FAMILY)
            .text_sm()
            .text_color(fg)
            .cx_when(self.destructive, |d| d.text_color(fg))
            .refine_style(&self.style)
            .child(self.text)
    }
}

/// Action slot inside [`Alert`] (`AlertAction` in `alert.tsx`).
#[derive(IntoElement)]
pub struct AlertAction {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Default for AlertAction {
    fn default() -> Self {
        Self::new()
    }
}

impl AlertAction {
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }
}

impl Styled for AlertAction {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for AlertAction {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for AlertAction {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .refine_style(&self.style)
            .children(self.children)
    }
}

#[cfg(test)]
mod tests {
    use super::AlertLayout;

    #[test]
    fn compact_alert_layout_used_on_mobile_widths() {
        let phone = AlertLayout::compute(375.0);
        assert!(phone.compact);
        assert_eq!(phone.pad_x, 12.0);
        assert_eq!(phone.pad_y, 10.0);

        let split = AlertLayout::compute(639.0);
        assert!(split.compact);
    }

    #[test]
    fn wide_alert_layout_used_on_tablet_and_desktop() {
        let tablet = AlertLayout::compute(640.0);
        assert!(!tablet.compact);
        assert_eq!(tablet.pad_x, 16.0);
        assert_eq!(tablet.pad_y, 12.0);

        let desktop = AlertLayout::compute(1280.0);
        assert!(!desktop.compact);
    }
}
