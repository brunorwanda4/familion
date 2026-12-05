//! Custom rich select dropdown primitives ported from `web/src/components/ui/select.tsx`.
//!
//! Split into focused submodules (`mod.rs` + `items.rs`) to stay well below the 1,000-line limit.

mod items;

use std::rc::Rc;

pub use gpui_kit::component::select::{
    Select as KitSelect, SelectDelegate as KitSelectDelegate, SelectEvent as KitSelectEvent,
    SelectState as KitSelectState,
};
pub use items::{
    SelectGroup, SelectItem, SelectLabel, SelectScrollDownButton, SelectScrollUpButton,
    SelectSeparator,
};

use gpui_kit::component::StyledExt as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, Hsla, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, deferred, div, px,
};

use crate::common::popover::{PopoverAlign, PopoverSide, apply_anchored_position};
use crate::common::utils::{PresetRadius, PresetTokens, StyleComposeExt, overlay_surface_shadow};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::theme::{FONT_FAMILY, SemanticTheme, ThemeConfig, ThemeMode};

/// Trigger height preset matching `size = "default" | "sm"` in `select.tsx`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectTriggerSize {
    #[default]
    Default,
    Sm,
}

impl SelectTriggerSize {
    pub const fn height_px(self) -> f32 {
        match self {
            Self::Default => 40.0,
            Self::Sm => 36.0,
        }
    }
}

pub(super) fn resolve_theme(explicit: Option<&SemanticTheme>, cx: &App) -> SemanticTheme {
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

/// Selected value or placeholder text slot (`SelectValue` in `select.tsx`).
#[derive(IntoElement)]
pub struct SelectValue {
    text: Option<SharedString>,
    placeholder: Option<SharedString>,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl SelectValue {
    pub fn new() -> Self {
        Self {
            text: None,
            placeholder: None,
            theme: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    pub fn value(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }
}

impl Default for SelectValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for SelectValue {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for SelectValue {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SelectValue {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = resolve_theme(self.theme.as_ref(), cx);
        let tokens = PresetTokens::from_theme(&theme);
        let is_placeholder = self.text.as_ref().is_none_or(|t| t.is_empty());

        let mut el = div()
            .flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .items_center()
            .gap(px(6.0))
            .font_family(FONT_FAMILY)
            .text_sm()
            .whitespace_nowrap()
            .text_color(if is_placeholder {
                tokens.muted_foreground
            } else {
                tokens.foreground
            });

        if let Some(val) = self.text.filter(|t| !t.is_empty()) {
            el = el.child(val);
        } else if let Some(ph) = self.placeholder {
            el = el.child(ph);
        }

        el.children(self.children).refine_style(&self.style)
    }
}

/// Select trigger button (`SelectTrigger` in `select.tsx`), supporting both
/// underline (`--preset b1oaDsAa`) and rounded outlined frames.
#[derive(IntoElement)]
pub struct SelectTrigger {
    id: ElementId,
    size: SelectTriggerSize,
    disabled: bool,
    invalid: bool,
    outlined: bool,
    radius: Option<Pixels>,
    height_px: Option<f32>,
    horizontal_padding_px: Option<f32>,
    bg_color: Option<Hsla>,
    border_color: Option<Hsla>,
    focus_border_color: Option<Hsla>,
    focus_handle: Option<FocusHandle>,
    theme: Option<SemanticTheme>,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl SelectTrigger {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: SelectTriggerSize::Default,
            disabled: false,
            invalid: false,
            outlined: false,
            radius: None,
            height_px: None,
            horizontal_padding_px: None,
            bg_color: None,
            border_color: None,
            focus_border_color: None,
            focus_handle: None,
            theme: None,
            on_click: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    pub fn size(mut self, size: SelectTriggerSize) -> Self {
        self.size = size;
        self
    }

    pub fn sm(self) -> Self {
        self.size(SelectTriggerSize::Sm)
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn outlined(mut self, outlined: bool) -> Self {
        self.outlined = outlined;
        self
    }

    pub fn radius(mut self, radius: impl Into<Pixels>) -> Self {
        self.radius = Some(radius.into());
        self
    }

    pub fn height_px(mut self, height_px: f32) -> Self {
        self.height_px = Some(height_px.max(32.0));
        self
    }

    pub fn horizontal_padding(mut self, padding_px: f32) -> Self {
        self.horizontal_padding_px = Some(padding_px.max(0.0));
        self
    }

    pub fn bg_color(mut self, color: impl Into<Hsla>) -> Self {
        self.bg_color = Some(color.into());
        self
    }

    pub fn border_color(mut self, color: impl Into<Hsla>) -> Self {
        self.border_color = Some(color.into());
        self
    }

    pub fn focus_border_color(mut self, color: impl Into<Hsla>) -> Self {
        self.focus_border_color = Some(color.into());
        self
    }

    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for SelectTrigger {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for SelectTrigger {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SelectTrigger {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = resolve_theme(self.theme.as_ref(), cx);
        let tokens = PresetTokens::from_theme(&theme);
        let is_focused = self
            .focus_handle
            .as_ref()
            .is_some_and(|fh| fh.is_focused(window));

        let border_color = if self.invalid {
            if tokens.is_dark {
                tokens.destructive.opacity(0.5)
            } else {
                tokens.destructive
            }
        } else if is_focused {
            self.focus_border_color.unwrap_or(tokens.ring)
        } else {
            self.border_color.unwrap_or(tokens.input)
        };

        let height = self.height_px.unwrap_or(self.size.height_px());
        let radius = if self.outlined {
            self.radius.unwrap_or(px(12.0))
        } else {
            self.radius.unwrap_or(PresetRadius::NONE)
        };
        let h_pad = if self.outlined {
            self.horizontal_padding_px.unwrap_or(14.0)
        } else {
            self.horizontal_padding_px.unwrap_or(0.0)
        };

        let mut trig = div()
            .id(self.id)
            .flex()
            .h(px(height))
            .items_center()
            .justify_between()
            .gap(px(6.0))
            .rounded(radius)
            .cx_when(self.outlined, |d| d.border_1())
            .cx_when(!self.outlined, |d| d.border_b_1())
            .border_color(border_color)
            .cx_when_some(self.bg_color, |d, bg| d.bg(bg))
            .px(px(h_pad))
            .py(px(8.0))
            .font_family(FONT_FAMILY)
            .text_sm()
            .whitespace_nowrap()
            .preset_disabled(self.disabled);

        if let Some(fh) = &self.focus_handle {
            trig = trig.track_focus(fh);
        }

        if !self.disabled {
            trig = trig.cursor_pointer();
            if let Some(on_click) = self.on_click {
                trig = trig.on_click(move |ev, window, cx| on_click(ev, window, cx));
            }
        }

        trig.children(self.children)
            .child(app_icon(
                AppIcon::ChevronDown,
                IconSize::Sm,
                IconTone::Muted,
                &theme,
            ))
            .refine_style(&self.style)
    }
}

/// Floating option list popup (`SelectContent` in `select.tsx`).
#[derive(IntoElement)]
pub struct SelectContent {
    id: ElementId,
    side: PopoverSide,
    side_offset: f32,
    align: PopoverAlign,
    align_offset: f32,
    min_width_px: Option<f32>,
    max_height_px: Option<f32>,
    radius: Option<Pixels>,
    border_color: Option<Hsla>,
    theme: Option<SemanticTheme>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl SelectContent {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            side: PopoverSide::Bottom,
            side_offset: 4.0,
            align: PopoverAlign::Start,
            align_offset: 0.0,
            min_width_px: None,
            max_height_px: None,
            radius: None,
            border_color: None,
            theme: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    pub fn side(mut self, side: PopoverSide) -> Self {
        self.side = side;
        self
    }

    pub fn side_offset(mut self, offset: f32) -> Self {
        self.side_offset = offset;
        self
    }

    pub fn align(mut self, align: PopoverAlign) -> Self {
        self.align = align;
        self
    }

    pub fn align_offset(mut self, offset: f32) -> Self {
        self.align_offset = offset;
        self
    }

    pub fn min_width_px(mut self, min_width_px: f32) -> Self {
        self.min_width_px = Some(min_width_px.max(48.0));
        self
    }

    pub fn max_height_px(mut self, max_height_px: f32) -> Self {
        self.max_height_px = Some(max_height_px.max(80.0));
        self
    }

    pub fn radius(mut self, radius: impl Into<Pixels>) -> Self {
        self.radius = Some(radius.into());
        self
    }

    pub fn border_color(mut self, color: impl Into<Hsla>) -> Self {
        self.border_color = Some(color.into());
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }
}

impl Styled for SelectContent {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for SelectContent {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SelectContent {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = resolve_theme(self.theme.as_ref(), cx);
        let tokens = PresetTokens::from_theme(&theme);

        div()
            .id(self.id)
            .flex()
            .flex_col()
            .min_w(px(self.min_width_px.unwrap_or(144.0)))
            .max_h(px(self.max_height_px.unwrap_or(288.0)))
            .overflow_y_scroll()
            .rounded(self.radius.unwrap_or(PresetRadius::NONE))
            .bg(tokens.popover)
            .cx_when_some(self.border_color, |d, bc| d.border_1().border_color(bc))
            .p(px(6.0))
            .font_family(FONT_FAMILY)
            .text_sm()
            .text_color(tokens.popover_foreground)
            .shadow(overlay_surface_shadow(&theme))
            .refine_style(&self.style)
            .children(self.children)
    }
}

#[derive(Debug, Clone, Default)]
struct SelectDropdownState {
    open: bool,
    selected_value: Option<SharedString>,
    highlighted_index: usize,
}

/// Interactive rich select root (`Select` in `select.tsx`).
#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    items: Vec<SelectItem>,
    value: Option<SharedString>,
    default_value: Option<SharedString>,
    placeholder: Option<SharedString>,
    size: SelectTriggerSize,
    disabled: bool,
    invalid: bool,
    outlined: bool,
    radius: Option<Pixels>,
    height_px: Option<f32>,
    horizontal_padding_px: Option<f32>,
    trigger_bg: Option<Hsla>,
    border_color: Option<Hsla>,
    focus_border_color: Option<Hsla>,
    max_content_height_px: Option<f32>,
    content_min_width_px: Option<f32>,
    focus_handle: Option<FocusHandle>,
    theme: Option<SemanticTheme>,
    on_value_change: Option<Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>>,
    style: StyleRefinement,
}

impl Select {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            value: None,
            default_value: None,
            placeholder: None,
            size: SelectTriggerSize::Default,
            disabled: false,
            invalid: false,
            outlined: false,
            radius: None,
            height_px: None,
            horizontal_padding_px: None,
            trigger_bg: None,
            border_color: None,
            focus_border_color: None,
            max_content_height_px: None,
            content_min_width_px: None,
            focus_handle: None,
            theme: None,
            on_value_change: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn item(mut self, item: SelectItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = SelectItem>) -> Self {
        self.items.extend(items);
        self
    }

    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn size(mut self, size: SelectTriggerSize) -> Self {
        self.size = size;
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

    pub fn outlined(mut self, outlined: bool) -> Self {
        self.outlined = outlined;
        self
    }

    pub fn radius(mut self, radius: impl Into<Pixels>) -> Self {
        self.radius = Some(radius.into());
        self
    }

    pub fn height_px(mut self, height_px: f32) -> Self {
        self.height_px = Some(height_px.max(32.0));
        self
    }

    pub fn horizontal_padding(mut self, padding_px: f32) -> Self {
        self.horizontal_padding_px = Some(padding_px.max(0.0));
        self
    }

    pub fn trigger_bg(mut self, color: impl Into<Hsla>) -> Self {
        self.trigger_bg = Some(color.into());
        self
    }

    pub fn border_color(mut self, color: impl Into<Hsla>) -> Self {
        self.border_color = Some(color.into());
        self
    }

    pub fn focus_border_color(mut self, color: impl Into<Hsla>) -> Self {
        self.focus_border_color = Some(color.into());
        self
    }

    pub fn max_content_height(mut self, max_height_px: f32) -> Self {
        self.max_content_height_px = Some(max_height_px.max(80.0));
        self
    }

    pub fn content_min_width(mut self, min_width_px: f32) -> Self {
        self.content_min_width_px = Some(min_width_px.max(48.0));
        self
    }

    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    pub fn theme(mut self, theme: &SemanticTheme) -> Self {
        self.theme = Some(theme.clone());
        self
    }

    pub fn on_value_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for Select {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = resolve_theme(self.theme.as_ref(), cx);
        let is_controlled = self.value.is_some();
        let init_val = self.default_value.clone();

        let state = window.use_keyed_state(
            ElementId::Name(format!("{}-select-state", self.id).into()),
            cx,
            |_w, _cx| SelectDropdownState {
                open: false,
                selected_value: init_val,
                highlighted_index: 0,
            },
        );

        let snap = state.read(cx).clone();
        let active_val = self.value.or(snap.selected_value);
        let selected_label = active_val.as_ref().and_then(|v| {
            self.items
                .iter()
                .find(|it| &it.value == v)
                .map(|it| it.label.clone())
        });

        let mut val_el = SelectValue::new().theme(&theme);
        if let Some(lbl) = selected_label {
            val_el = val_el.value(lbl);
        }
        if let Some(ph) = self.placeholder {
            val_el = val_el.placeholder(ph);
        }

        let state_trig = state.clone();
        let mut trigger =
            SelectTrigger::new(ElementId::Name(format!("{}-select-trig", self.id).into()))
                .size(self.size)
                .disabled(self.disabled)
                .invalid(self.invalid)
                .outlined(self.outlined)
                .theme(&theme)
                .w_full()
                .child(val_el);

        if let Some(r) = self.radius {
            trigger = trigger.radius(r);
        }
        if let Some(h) = self.height_px {
            trigger = trigger.height_px(h);
        }
        if let Some(hp) = self.horizontal_padding_px {
            trigger = trigger.horizontal_padding(hp);
        }
        if let Some(bg) = self.trigger_bg {
            trigger = trigger.bg_color(bg);
        }
        if let Some(bc) = self.border_color {
            trigger = trigger.border_color(bc);
        }
        if let Some(fbc) = self.focus_border_color {
            trigger = trigger.focus_border_color(fbc);
        }

        if let Some(fh) = &self.focus_handle {
            trigger = trigger.track_focus(fh);
        }

        if !self.disabled {
            trigger = trigger.on_click(move |_ev, _window, cx| {
                state_trig.update(cx, |s, cx| {
                    s.open = !s.open;
                    cx.notify();
                });
            });
        }

        let item_count = self.items.len();
        let state_key = state.clone();
        let on_change_key = self.on_value_change.clone();
        let items_for_key = self.items.clone();

        let mut root = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .refine_style(&self.style)
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let key = ev.keystroke.key.as_str();
                match key {
                    "escape" => {
                        state_key.update(cx, |s, cx| {
                            s.open = false;
                            cx.notify();
                        });
                    }
                    "down" if item_count > 0 => {
                        state_key.update(cx, |s, cx| {
                            s.open = true;
                            s.highlighted_index = (s.highlighted_index + 1) % item_count;
                            cx.notify();
                        });
                    }
                    "up" if item_count > 0 => {
                        state_key.update(cx, |s, cx| {
                            s.open = true;
                            s.highlighted_index = if s.highlighted_index == 0 {
                                item_count - 1
                            } else {
                                s.highlighted_index - 1
                            };
                            cx.notify();
                        });
                    }
                    "enter" | "space" | " " if item_count > 0 => {
                        let is_open = state_key.read(cx).open;
                        if is_open {
                            let idx = state_key.read(cx).highlighted_index.min(item_count - 1);
                            if let Some(chosen) = items_for_key.get(idx)
                                && !chosen.disabled
                            {
                                let val = chosen.value.clone();
                                state_key.update(cx, |s, cx| {
                                    if !is_controlled {
                                        s.selected_value = Some(val.clone());
                                    }
                                    s.open = false;
                                    cx.notify();
                                });
                                if let Some(cb) = &on_change_key {
                                    cb(&val, window, cx);
                                }
                            }
                        } else {
                            state_key.update(cx, |s, cx| {
                                s.open = true;
                                cx.notify();
                            });
                        }
                    }
                    _ => {}
                }
            })
            .child(trigger);

        if snap.open && !self.disabled {
            let mut content = SelectContent::new(ElementId::Name(
                format!("{}-select-content", self.id).into(),
            ))
            .w_full()
            .theme(&theme);

            if let Some(min_w) = self.content_min_width_px {
                content = content.min_width_px(min_w);
            } else if self.outlined {
                content = content.min_width_px(88.0);
            }
            if let Some(max_h) = self.max_content_height_px {
                content = content.max_height_px(max_h);
            }
            if let Some(r) = self.radius {
                content = content.radius(r);
            } else if self.outlined {
                content = content.radius(px(12.0));
            }
            if let Some(bc) = self.border_color {
                content = content.border_color(bc);
            }

            let item_radius = if self.radius.is_some() || self.outlined {
                Some(px(8.0))
            } else {
                None
            };

            for (idx, item) in self.items.into_iter().enumerate() {
                let is_sel = active_val.as_ref().is_some_and(|v| v == &item.value);
                let state_item = state.clone();
                let on_change_item = self.on_value_change.clone();

                let mut rendered = item
                    .selected(is_sel)
                    .highlighted(idx == snap.highlighted_index)
                    .theme(&theme)
                    .on_select(move |val, window, cx| {
                        state_item.update(cx, |s, cx| {
                            if !is_controlled {
                                s.selected_value = Some(val.clone());
                            }
                            s.highlighted_index = idx;
                            s.open = false;
                            cx.notify();
                        });
                        if let Some(cb) = &on_change_item {
                            cb(val, window, cx);
                        }
                    });
                if let Some(r) = item_radius {
                    rendered = rendered.radius(r);
                }
                content = content.child(rendered);
            }

            let state_out = state;
            let popup = apply_anchored_position(
                div()
                    .id(ElementId::Name(format!("{}-select-pos", self.id).into()))
                    .absolute()
                    .w_full(),
                PopoverSide::Bottom,
                4.0,
                PopoverAlign::Start,
                0.0,
            )
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_mouse_down_out(move |_ev, _window, cx| {
                state_out.update(cx, |s, cx| {
                    s.open = false;
                    cx.notify();
                });
            })
            .child(content);

            root = root.child(deferred(popup).with_priority(5));
        }

        root
    }
}
