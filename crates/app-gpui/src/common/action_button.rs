//! High-level reusable action buttons built on [`Button`](crate::common::button::Button).
//!
//! Encapsulates recurring bilingual actions (`GoBack`, `Copy`, `Copied`, `Close`,
//! `Cancel`, `Save`, `Delete`, `Retry`, `Download`) with canonical icons, variants,
//! and clipboard integration while keeping `Button` as the single rendering primitive.

use gpui_kit::component::StyledExt as _;
use gpui_kit::{
    App, ClickEvent, ClipboardItem, ElementId, IntoElement, RenderOnce, SharedString,
    StyleRefinement, Styled, Window,
};
use umuryango_i18n::Locale;

use crate::common::button::{Button, ButtonSize, ButtonVariant};
use crate::common::utils::PresetRadius;
use crate::components::icon::AppIcon;
use crate::theme::SemanticTheme;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Controls whether [`ActionButton`] renders an icon, a label, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ActionButtonDisplay {
    /// Renders both the action icon and localized label.
    #[default]
    IconAndLabel,
    /// Renders only the action icon using an icon-sized [`ButtonSize`].
    IconOnly,
    /// Renders only the localized or overridden text label.
    LabelOnly,
}

/// Standard semantic actions shared across screens and dialogs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommonButtonAction {
    GoBack,
    Copy,
    Copied,
    Close,
    Cancel,
    Save,
    Delete,
    Retry,
    Download,
}

impl CommonButtonAction {
    pub const fn icon(self) -> AppIcon {
        match self {
            Self::GoBack => AppIcon::ArrowLeft,
            Self::Copy => AppIcon::Copy,
            Self::Copied | Self::Save => AppIcon::Check,
            Self::Close | Self::Cancel | Self::Delete => AppIcon::Close,
            Self::Retry => AppIcon::SyncPending,
            Self::Download => AppIcon::Download,
        }
    }

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::GoBack => "common.back",
            Self::Copy => "common.copy",
            Self::Copied => "common.copied",
            Self::Close => "common.close",
            Self::Cancel => "common.cancel",
            Self::Save => "common.save",
            Self::Delete => "common.delete",
            Self::Retry => "common.retry",
            Self::Download => "common.download",
        }
    }

    pub const fn default_variant(self) -> ButtonVariant {
        match self {
            Self::GoBack | Self::Close => ButtonVariant::Ghost,
            Self::Copy | Self::Copied | Self::Cancel | Self::Retry | Self::Download => {
                ButtonVariant::Outline
            }
            Self::Save => ButtonVariant::Default,
            Self::Delete => ButtonVariant::Destructive,
        }
    }

    pub const fn default_size(self) -> ButtonSize {
        match self {
            Self::Save | Self::Cancel => ButtonSize::Default,
            Self::GoBack
            | Self::Copy
            | Self::Copied
            | Self::Close
            | Self::Delete
            | Self::Retry
            | Self::Download => ButtonSize::Sm,
        }
    }

    pub fn label(self, locale: Locale) -> String {
        umuryango_i18n::t(locale, self.i18n_key())
    }
}

/// Common action button wrapping [`Button`] with pre-wired bilingual labels, icons,
/// and optional clipboard copy behavior.
#[derive(IntoElement)]
pub struct ActionButton {
    id: ElementId,
    action: CommonButtonAction,
    locale: Locale,
    theme: SemanticTheme,
    variant: Option<ButtonVariant>,
    size: Option<ButtonSize>,
    label_override: Option<SharedString>,
    copy_value: Option<SharedString>,
    display: ActionButtonDisplay,
    disabled: bool,
    loading: bool,
    on_click: Option<ClickHandler>,
    style: StyleRefinement,
}

impl ActionButton {
    pub fn new(
        id: impl Into<ElementId>,
        action: CommonButtonAction,
        locale: Locale,
        theme: &SemanticTheme,
    ) -> Self {
        Self {
            id: id.into(),
            action,
            locale,
            theme: theme.clone(),
            variant: None,
            size: None,
            label_override: None,
            copy_value: None,
            display: ActionButtonDisplay::default(),
            disabled: false,
            loading: false,
            on_click: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn go_back(id: impl Into<ElementId>, locale: Locale, theme: &SemanticTheme) -> Self {
        Self::new(id, CommonButtonAction::GoBack, locale, theme)
    }

    pub fn copy(id: impl Into<ElementId>, locale: Locale, theme: &SemanticTheme) -> Self {
        Self::new(id, CommonButtonAction::Copy, locale, theme)
    }

    /// Creates a copy button that writes `value` to the system clipboard on click.
    pub fn copy_text(
        id: impl Into<ElementId>,
        value: impl Into<SharedString>,
        locale: Locale,
        theme: &SemanticTheme,
    ) -> Self {
        Self::copy(id, locale, theme).copy_value(value)
    }

    pub fn close(id: impl Into<ElementId>, locale: Locale, theme: &SemanticTheme) -> Self {
        Self::new(id, CommonButtonAction::Close, locale, theme)
    }

    pub fn cancel(id: impl Into<ElementId>, locale: Locale, theme: &SemanticTheme) -> Self {
        Self::new(id, CommonButtonAction::Cancel, locale, theme)
    }

    pub fn save(id: impl Into<ElementId>, locale: Locale, theme: &SemanticTheme) -> Self {
        Self::new(id, CommonButtonAction::Save, locale, theme)
    }

    pub fn delete(id: impl Into<ElementId>, locale: Locale, theme: &SemanticTheme) -> Self {
        Self::new(id, CommonButtonAction::Delete, locale, theme)
    }

    pub fn retry(id: impl Into<ElementId>, locale: Locale, theme: &SemanticTheme) -> Self {
        Self::new(id, CommonButtonAction::Retry, locale, theme)
    }

    pub fn download(id: impl Into<ElementId>, locale: Locale, theme: &SemanticTheme) -> Self {
        Self::new(id, CommonButtonAction::Download, locale, theme)
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = Some(variant);
        self
    }

    pub fn primary(self) -> Self {
        self.variant(ButtonVariant::Default)
    }

    pub fn outline(self) -> Self {
        self.variant(ButtonVariant::Outline)
    }

    pub fn secondary(self) -> Self {
        self.variant(ButtonVariant::Secondary)
    }

    pub fn ghost(self) -> Self {
        self.variant(ButtonVariant::Ghost)
    }

    pub fn destructive(self) -> Self {
        self.variant(ButtonVariant::Destructive)
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = Some(size);
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label_override = Some(label.into());
        self
    }

    pub fn copy_value(mut self, value: impl Into<SharedString>) -> Self {
        self.copy_value = Some(value.into());
        self
    }

    /// Toggles `Copy` state between `Copy` and `Copied`.
    pub fn copied(mut self, is_copied: bool) -> Self {
        if matches!(
            self.action,
            CommonButtonAction::Copy | CommonButtonAction::Copied
        ) {
            self.action = if is_copied {
                CommonButtonAction::Copied
            } else {
                CommonButtonAction::Copy
            };
        }
        self
    }

    pub fn display(mut self, display: ActionButtonDisplay) -> Self {
        self.display = display;
        self
    }

    pub fn icon_and_label(self) -> Self {
        self.display(ActionButtonDisplay::IconAndLabel)
    }

    pub fn label_only(self) -> Self {
        self.display(ActionButtonDisplay::LabelOnly)
    }

    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.display = if icon_only {
            ActionButtonDisplay::IconOnly
        } else {
            ActionButtonDisplay::IconAndLabel
        };
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl Styled for ActionButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ActionButton {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let variant = self
            .variant
            .unwrap_or_else(|| self.action.default_variant());
        let default_size = self.action.default_size();
        let size = match self.display {
            ActionButtonDisplay::IconOnly => match self.size.unwrap_or(default_size) {
                ButtonSize::Xs | ButtonSize::IconXs => ButtonSize::IconXs,
                ButtonSize::Sm | ButtonSize::IconSm => ButtonSize::IconSm,
                ButtonSize::Lg | ButtonSize::IconLg => ButtonSize::IconLg,
                ButtonSize::Default | ButtonSize::Icon => ButtonSize::Icon,
            },
            ActionButtonDisplay::IconAndLabel | ActionButtonDisplay::LabelOnly => {
                self.size.unwrap_or(default_size)
            }
        };

        let mut btn = Button::new(self.id)
            .variant(variant)
            .size(size)
            .rounded(PresetRadius::LG)
            .disabled(self.disabled)
            .loading(self.loading)
            .theme(&self.theme);

        match self.display {
            ActionButtonDisplay::IconOnly => {
                btn = btn.icon(self.action.icon());
            }
            ActionButtonDisplay::LabelOnly => {
                let label = self
                    .label_override
                    .unwrap_or_else(|| self.action.label(self.locale).into());
                btn = btn.label(label);
            }
            ActionButtonDisplay::IconAndLabel => {
                let label = self
                    .label_override
                    .unwrap_or_else(|| self.action.label(self.locale).into());
                btn = btn.icon_start(self.action.icon()).label(label);
            }
        }

        match (self.copy_value, self.on_click) {
            (Some(value), Some(handler)) => {
                btn = btn.on_click(move |ev, window, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
                    handler(ev, window, cx);
                });
            }
            (Some(value), None) => {
                btn = btn.on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
                });
            }
            (None, Some(handler)) => {
                btn = btn.on_click(move |ev, window, cx| {
                    handler(ev, window, cx);
                });
            }
            (None, None) => {}
        }

        btn.refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_actions_resolve_icons_variants_and_bilingual_labels() {
        assert_eq!(CommonButtonAction::GoBack.icon(), AppIcon::ArrowLeft);
        assert_eq!(
            CommonButtonAction::GoBack.default_variant(),
            ButtonVariant::Ghost
        );
        assert_eq!(CommonButtonAction::GoBack.default_size(), ButtonSize::Sm);
        assert_eq!(CommonButtonAction::GoBack.label(Locale::En), "Back");
        assert_eq!(
            CommonButtonAction::GoBack.label(Locale::Rw),
            "Subira Inyuma"
        );

        assert_eq!(CommonButtonAction::Copy.icon(), AppIcon::Copy);
        assert_eq!(
            CommonButtonAction::Copy.default_variant(),
            ButtonVariant::Outline
        );
        assert_eq!(CommonButtonAction::Copy.label(Locale::En), "Copy");
        assert_eq!(CommonButtonAction::Copy.label(Locale::Rw), "Kopera");

        assert_eq!(CommonButtonAction::Copied.icon(), AppIcon::Check);
        assert_eq!(CommonButtonAction::Copied.label(Locale::En), "Copied");
        assert_eq!(CommonButtonAction::Copied.label(Locale::Rw), "Byakopewe");
    }

    #[test]
    fn action_button_copied_toggles_copy_state() {
        let theme = SemanticTheme::from_config(
            &crate::theme::ThemeConfig::default(),
            crate::theme::ThemeMode::Dark,
        );
        let btn = ActionButton::copy("copy-btn", Locale::En, &theme).copied(true);
        assert_eq!(btn.action, CommonButtonAction::Copied);

        let reset = btn.copied(false);
        assert_eq!(reset.action, CommonButtonAction::Copy);
    }

    #[test]
    fn action_button_display_helpers_set_display_mode() {
        let theme = SemanticTheme::from_config(
            &crate::theme::ThemeConfig::default(),
            crate::theme::ThemeMode::Dark,
        );

        let default_btn = ActionButton::save("save-btn", Locale::En, &theme);
        assert_eq!(default_btn.display, ActionButtonDisplay::IconAndLabel);

        let icon_btn = ActionButton::save("save-icon", Locale::En, &theme).icon_only(true);
        assert_eq!(icon_btn.display, ActionButtonDisplay::IconOnly);

        let label_btn = ActionButton::save("save-label", Locale::En, &theme).label_only();
        assert_eq!(label_btn.display, ActionButtonDisplay::LabelOnly);

        let back_to_both = label_btn.icon_and_label();
        assert_eq!(back_to_both.display, ActionButtonDisplay::IconAndLabel);
    }
}
