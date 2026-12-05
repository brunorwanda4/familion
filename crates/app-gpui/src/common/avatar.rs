//! Avatar, badge, and stacked group primitives ported from `web/src/components/ui/avatar.tsx`.
//!
//! Matches `--preset b1oaDsAa` (`base-sera`):
//! - `Avatar`: circular `rounded-full` (`Sm` `24px`, `Default` `32px`, `Lg` `40px`) with subtle `border-border`
//! - `AvatarImage`, `AvatarFallback` (`initials_from_name`), `AvatarBadge`, `AvatarGroup`, `AvatarGroupCount`.

use std::sync::Arc;

use gpui_kit::base::box_shadow;
use gpui_kit::component::StyledExt as _;
pub use gpui_kit::component::avatar::{Avatar as KitAvatar, AvatarGroup as KitAvatarGroup};
use gpui_kit::{
    AnyElement, App, FontWeight, Image, ImageFormat, ImageSource, IntoElement, ObjectFit,
    ParentElement, RenderOnce, SharedString, StyleRefinement, Styled, StyledImage as _, Window,
    div, img, px,
};

use crate::common::utils::{PresetRadius, PresetTokens, StyleComposeExt};
use crate::theme::{FONT_FAMILY, SemanticTheme, ThemeConfig, ThemeMode};

/// Avatar dimensions matching `size = "default" | "sm" | "lg"` in `avatar.tsx`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarSize {
    Sm, // 24px (`size-6`)
    #[default]
    Default, // 32px (`size-8`)
    Lg, // 40px (`size-10`)
}

impl AvatarSize {
    pub const fn px(self) -> f32 {
        match self {
            Self::Sm => 24.0,
            Self::Default => 32.0,
            Self::Lg => 40.0,
        }
    }

    pub const fn badge_px(self) -> f32 {
        match self {
            Self::Sm => 8.0,       // size-2
            Self::Default => 10.0, // size-2.5
            Self::Lg => 12.0,      // size-3
        }
    }
}

fn resolve_theme(explicit: Option<&SemanticTheme>, cx: &App) -> SemanticTheme {
    explicit.cloned().unwrap_or_else(|| {
        SemanticTheme::from_config(
            &ThemeConfig::default(),
            if gpui_kit::component::Theme::global(cx).mode.is_dark() {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
        )
    })
}

/// Normalizes an optional avatar URL by trimming whitespace and rejecting empty strings.
pub fn normalize_avatar_url(avatar_url: Option<&str>) -> Option<&str> {
    avatar_url.map(str::trim).filter(|s| !s.is_empty())
}

fn decode_percent_encoded_bytes(input: &str) -> Vec<u8> {
    let raw = input.as_bytes();
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%'
            && i + 2 < raw.len()
            && let (Some(hi), Some(lo)) = (hex_nibble(raw[i + 1]), hex_nibble(raw[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(raw[i]);
        i += 1;
    }
    out
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn decode_base64_bytes(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for byte in input.bytes() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        if byte == b'=' {
            break;
        }
        let val = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

/// Decodes an inline `data:image/svg+xml` URI into raw SVG bytes for GPUI's native SVG renderer.
pub fn decode_svg_data_uri(uri: &str) -> Option<Vec<u8>> {
    let trimmed = uri.trim();
    let lower_prefix = trimmed.get(..18)?.to_ascii_lowercase();
    if lower_prefix != "data:image/svg+xml" {
        return None;
    }
    let (meta, payload) = trimmed.split_once(',')?;
    let bytes = if meta.to_ascii_lowercase().contains(";base64") {
        decode_base64_bytes(payload)?
    } else {
        decode_percent_encoded_bytes(payload)
    };
    let text = std::str::from_utf8(&bytes).ok()?.trim_start();
    if text.starts_with("<svg") || text.starts_with("<?xml") {
        Some(bytes)
    } else {
        None
    }
}

/// Resolves an avatar URL or `data:image/svg+xml` URI into a GPUI [`ImageSource`].
pub fn avatar_image_source(url: &str) -> ImageSource {
    if let Some(svg_bytes) = decode_svg_data_uri(url) {
        ImageSource::Image(Arc::new(Image::from_bytes(ImageFormat::Svg, svg_bytes)))
    } else {
        ImageSource::from(url.to_string())
    }
}

/// Extracts up to 2 uppercase initials from a person or wallet name (e.g. `"Mama Uwase"` -> `"MU"`).
pub fn initials_from_name(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().filter(|s| !s.is_empty()).collect();
    match parts.as_slice() {
        [] => "?".to_string(),
        [single] => single.chars().take(2).collect::<String>().to_uppercase(),
        [first, .., last] => {
            let mut out = String::with_capacity(2);
            if let Some(c) = first.chars().next() {
                out.extend(c.to_uppercase());
            }
            if let Some(c) = last.chars().next() {
                out.extend(c.to_uppercase());
            }
            out
        }
    }
}

/// Circular profile avatar root (`Avatar` in `web/src/components/ui/avatar.tsx`).
#[derive(IntoElement)]
pub struct Avatar {
    size: AvatarSize,
    badge: Option<AvatarBadge>,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Default for Avatar {
    fn default() -> Self {
        Self::new()
    }
}

impl Avatar {
    pub fn new() -> Self {
        Self {
            size: AvatarSize::Default,
            badge: None,
            theme: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// Convenience constructor rendering initials fallback from `full_name`.
    pub fn from_name(full_name: &str, theme: &SemanticTheme) -> Self {
        Self::new()
            .theme(theme)
            .child(AvatarFallback::new(initials_from_name(full_name)).theme(theme))
    }

    /// Renders a circular profile image when `avatar_url` is present, gracefully falling back
    /// to uppercase initials derived from `full_name` while loading or on load failure.
    pub fn from_profile(
        full_name: &str,
        avatar_url: Option<&str>,
        size: AvatarSize,
        theme: &SemanticTheme,
    ) -> Self {
        let base = Self::new().size(size).theme(theme);
        if let Some(url) = normalize_avatar_url(avatar_url) {
            base.child(
                AvatarImage::new(avatar_image_source(url)).fallback_initials(
                    initials_from_name(full_name),
                    size,
                    theme,
                ),
            )
        } else {
            base.child(
                AvatarFallback::new(initials_from_name(full_name))
                    .size(size)
                    .theme(theme),
            )
        }
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    pub fn badge(mut self, badge: AvatarBadge) -> Self {
        self.badge = Some(badge);
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }
}

impl Styled for Avatar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Avatar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Avatar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = resolve_theme(self.theme.as_ref(), cx);
        let tokens = PresetTokens::from_theme(&theme);
        let dim = px(self.size.px());

        let mut root = div()
            .relative()
            .flex()
            .flex_shrink_0()
            .size(dim)
            .rounded(PresetRadius::FULL)
            .border_1()
            .border_color(tokens.border)
            .refine_style(&self.style)
            .children(self.children);

        if let Some(badge) = self.badge {
            root = root.child(badge.parent_size(self.size).theme(&theme));
        }

        root
    }
}

/// Circular cropped image inside [`Avatar`] (`AvatarImage` in `avatar.tsx`).
#[derive(IntoElement)]
pub struct AvatarImage {
    source: ImageSource,
    fallback_initials: Option<(String, AvatarSize, SemanticTheme)>,
    style: StyleRefinement,
}

impl AvatarImage {
    pub fn new(source: impl Into<ImageSource>) -> Self {
        Self {
            source: source.into(),
            fallback_initials: None,
            style: StyleRefinement::default(),
        }
    }

    /// Configures loading and error fallback initials for remote or uncached images.
    pub fn fallback_initials(
        mut self,
        initials: impl Into<String>,
        size: AvatarSize,
        theme: &SemanticTheme,
    ) -> Self {
        self.fallback_initials = Some((initials.into(), size, theme.clone()));
        self
    }
}

impl Styled for AvatarImage {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AvatarImage {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut el = img(self.source)
            .size_full()
            .rounded(PresetRadius::FULL)
            .object_fit(ObjectFit::Cover)
            .refine_style(&self.style);

        if let Some((initials, size, theme)) = self.fallback_initials {
            let loading_initials = initials.clone();
            let loading_theme = theme.clone();
            el = el
                .with_loading(move || {
                    AvatarFallback::new(loading_initials.clone())
                        .size(size)
                        .theme(&loading_theme)
                        .into_any_element()
                })
                .with_fallback(move || {
                    AvatarFallback::new(initials.clone())
                        .size(size)
                        .theme(&theme)
                        .into_any_element()
                });
        }

        el
    }
}

/// Initials or placeholder inside [`Avatar`] (`AvatarFallback` in `avatar.tsx`).
#[derive(IntoElement)]
pub struct AvatarFallback {
    text: SharedString,
    size: AvatarSize,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
}

impl AvatarFallback {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            size: AvatarSize::Default,
            theme: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }
}

impl Styled for AvatarFallback {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AvatarFallback {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = resolve_theme(self.theme.as_ref(), cx);
        let tokens = PresetTokens::from_theme(&theme);
        let bg = if tokens.is_dark {
            theme.bg_surface
        } else {
            tokens.secondary
        };

        div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .rounded(PresetRadius::FULL)
            .bg(bg)
            .font_family(FONT_FAMILY)
            .font_weight(FontWeight::SEMIBOLD)
            .cx_when(matches!(self.size, AvatarSize::Sm), |d| d.text_xs())
            .cx_when(!matches!(self.size, AvatarSize::Sm), |d| d.text_sm())
            .text_color(tokens.muted_foreground)
            .refine_style(&self.style)
            .child(self.text)
    }
}

/// Bottom-right status dot on [`Avatar`] (`AvatarBadge` in `avatar.tsx`).
#[derive(IntoElement)]
pub struct AvatarBadge {
    parent_size: AvatarSize,
    color: Option<gpui_kit::Hsla>,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
}

impl Default for AvatarBadge {
    fn default() -> Self {
        Self::new()
    }
}

impl AvatarBadge {
    pub fn new() -> Self {
        Self {
            parent_size: AvatarSize::Default,
            color: None,
            theme: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn parent_size(mut self, size: AvatarSize) -> Self {
        self.parent_size = size;
        self
    }

    pub fn color(mut self, color: impl Into<gpui_kit::Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }
}

impl Styled for AvatarBadge {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AvatarBadge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = resolve_theme(self.theme.as_ref(), cx);
        let tokens = PresetTokens::from_theme(&theme);
        let fill = self.color.unwrap_or(tokens.primary);
        let sz = px(self.parent_size.badge_px());

        div()
            .absolute()
            .right_0()
            .bottom_0()
            .size(sz)
            .rounded(PresetRadius::FULL)
            .bg(fill)
            .shadow(vec![box_shadow(
                px(0.0),
                px(0.0),
                px(0.0),
                px(2.0),
                tokens.background,
            )])
            .refine_style(&self.style)
    }
}

/// Overlapping horizontal row of avatars (`AvatarGroup` in `avatar.tsx`).
#[derive(IntoElement)]
pub struct AvatarGroup {
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Default for AvatarGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl AvatarGroup {
    pub fn new() -> Self {
        Self {
            theme: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }
}

impl Styled for AvatarGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for AvatarGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for AvatarGroup {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = resolve_theme(self.theme.as_ref(), cx);
        let tokens = PresetTokens::from_theme(&theme);
        let ring = vec![box_shadow(
            px(0.0),
            px(0.0),
            px(0.0),
            px(2.0),
            tokens.background,
        )];

        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .refine_style(&self.style);

        for (idx, child) in self.children.into_iter().enumerate() {
            row = row.child(
                div()
                    .rounded(PresetRadius::FULL)
                    .shadow(ring.clone())
                    .cx_when(idx > 0, |d| d.ml(px(-8.0)))
                    .child(child),
            );
        }
        row
    }
}

/// Overflow counter bubble inside [`AvatarGroup`] (`AvatarGroupCount` in `avatar.tsx`).
#[derive(IntoElement)]
pub struct AvatarGroupCount {
    count: usize,
    size: AvatarSize,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
}

impl AvatarGroupCount {
    pub fn new(count: usize) -> Self {
        Self {
            count,
            size: AvatarSize::Default,
            theme: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }
}

impl Styled for AvatarGroupCount {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AvatarGroupCount {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = resolve_theme(self.theme.as_ref(), cx);
        let tokens = PresetTokens::from_theme(&theme);
        let bg = if tokens.is_dark {
            theme.bg_surface
        } else {
            tokens.secondary
        };

        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .size(px(self.size.px()))
            .rounded(PresetRadius::FULL)
            .bg(bg)
            .font_family(FONT_FAMILY)
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tokens.muted_foreground)
            .refine_style(&self.style)
            .child(format!("+{}", self.count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_extracted_properly() {
        assert_eq!(initials_from_name("Mama Uwase"), "MU");
        assert_eq!(initials_from_name("Bruno"), "BR");
        assert_eq!(initials_from_name(""), "?");
    }

    #[test]
    fn normalizes_avatar_url_trims_and_skips_blank() {
        assert_eq!(normalize_avatar_url(None), None);
        assert_eq!(normalize_avatar_url(Some("   ")), None);
        assert_eq!(
            normalize_avatar_url(Some("  https://lh3.googleusercontent.com/a/abc  ")),
            Some("https://lh3.googleusercontent.com/a/abc")
        );
    }

    #[test]
    fn decodes_percent_and_base64_svg_data_uris() {
        let percent_uri = "data:image/svg+xml;charset=utf-8,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%3E%3C%2Fsvg%3E";
        let decoded = decode_svg_data_uri(percent_uri).expect("percent svg decoded");
        assert_eq!(
            std::str::from_utf8(&decoded).expect("utf8"),
            "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"
        );
        assert!(matches!(
            avatar_image_source(percent_uri),
            ImageSource::Image(img) if img.format == ImageFormat::Svg
        ));

        let b64_uri = "data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=";
        let decoded_b64 = decode_svg_data_uri(b64_uri).expect("base64 svg decoded");
        assert_eq!(decoded_b64, b"<svg></svg>");

        assert!(decode_svg_data_uri("https://lh3.googleusercontent.com/a/abc").is_none());
        assert!(matches!(
            avatar_image_source("https://lh3.googleusercontent.com/a/abc"),
            ImageSource::Resource(_)
        ));
    }
}
