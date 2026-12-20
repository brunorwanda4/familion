//! Pending SMS payments dashboard banner and slide-over inbox sheet.

use gpui_kit::{
    Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use umuryango_core_domain::sms::{PendingSms, SmsKind};
use umuryango_i18n::{Locale, t, t_args};

use crate::RootView;
use crate::common::{
    Badge, BadgeVariant, Button, ButtonSize, ButtonVariant, DialogPortal, SheetContent,
    SheetHeader, SheetOverlay, SheetSide, SheetTitle, format_money_with_commas,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::sms_capture::effective_amount;
use crate::theme::SemanticTheme;

pub struct SmsPendingBanner;

impl SmsPendingBanner {
    pub fn render(
        id: impl Into<ElementId>,
        pending_count: usize,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> Option<impl IntoElement> {
        if pending_count == 0 {
            return None;
        }
        let label = if pending_count == 1 {
            t(locale, "sms_capture.pending_banner_one")
        } else {
            let count_str = pending_count.to_string();
            t_args(
                locale,
                "sms_capture.pending_banner_many",
                &[("count", &count_str)],
            )
        };
        let view = cx.entity().clone();
        Some(
            div()
                .id(id)
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .px(px(14.0))
                .py(px(10.0))
                .rounded(px(8.0))
                .bg(theme.bg_surface)
                .border_1()
                .border_color(theme.accent_primary)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .min_w_0()
                        .child(app_icon(
                            AppIcon::Bell,
                            IconSize::Sm,
                            IconTone::AccentPrimary,
                            theme,
                        ))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .child(label),
                        ),
                )
                .child(
                    Button::new("sms-banner-review-btn")
                        .variant(ButtonVariant::Default)
                        .size(ButtonSize::Sm)
                        .theme(theme)
                        .label(t(locale, "sms_capture.pending_banner_cta"))
                        .on_click(move |_, _, cx| {
                            view.update(cx, |this, cx| {
                                this.sms_capture.show_inbox_sheet = true;
                                cx.notify();
                            });
                        }),
                ),
        )
    }
}

pub struct SmsInboxSheet;

impl SmsInboxSheet {
    pub fn render(
        id: impl Into<ElementId>,
        pending: &[PendingSms],
        has_family: bool,
        locale: Locale,
        theme: &SemanticTheme,
        _window: &Window,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let view_close = cx.entity().clone();
        let view_backdrop = cx.entity().clone();

        let _ = id;
        DialogPortal::new()
            .child(
                SheetOverlay::new("sms-inbox-overlay").on_click(move |_, _, cx| {
                    view_backdrop.update(cx, |this, cx| {
                        this.sms_capture.show_inbox_sheet = false;
                        cx.notify();
                    });
                }),
            )
            .child(
                SheetContent::new("sms-inbox-content")
                    .side(SheetSide::Right)
                    .theme(theme)
                    .show_close_button(true)
                    .on_close(move |_, cx| {
                        view_close.update(cx, |this, cx| {
                            this.sms_capture.show_inbox_sheet = false;
                            cx.notify();
                        });
                    })
                    .child(
                        SheetHeader::new().child(
                            SheetTitle::new(t(locale, "sms_capture.inbox_title")).theme(theme),
                        ),
                    )
                    .child(
                        div()
                            .id("sms-inbox-list")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(px(16.0))
                            .pb(px(20.0))
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .children(if pending.is_empty() {
                                vec![
                                    div()
                                        .py(px(24.0))
                                        .text_size(px(13.0))
                                        .text_color(theme.text_muted)
                                        .child(t(locale, "sms_capture.inbox_empty"))
                                        .into_any_element(),
                                ]
                            } else {
                                pending
                                    .iter()
                                    .enumerate()
                                    .map(|(idx, item)| {
                                        render_pending_row(idx, item, has_family, locale, theme, cx)
                                            .into_any_element()
                                    })
                                    .collect()
                            }),
                    ),
            )
    }
}

fn render_pending_row(
    idx: usize,
    item: &PendingSms,
    has_family: bool,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let amt = format_money_with_commas(&effective_amount(item).normalize().to_string());
    let (badge_label, badge_variant) = match item.kind {
        SmsKind::Income => (
            t(locale, "sms_capture.kind_income"),
            BadgeVariant::Secondary,
        ),
        SmsKind::Expense => (t(locale, "sms_capture.kind_expense"), BadgeVariant::Default),
        SmsKind::Transfer { .. } => (
            t(locale, "sms_capture.kind_transfer"),
            BadgeVariant::Outline,
        ),
    };
    let subtitle = match item.kind {
        SmsKind::Transfer { from, to } => {
            format!("{} -> {}", from.display_name(), to.display_name())
        }
        _ => item
            .counterparty
            .clone()
            .unwrap_or_else(|| item.sender.clone()),
    };

    let fp_personal = item.fingerprint.clone();
    let fp_family = item.fingerprint.clone();
    let fp_ignore = item.fingerprint.clone();
    let view_p = cx.entity().clone();
    let view_f = cx.entity().clone();
    let view_i = cx.entity().clone();

    div()
        .id(("sms-pending-row", idx))
        .w_full()
        .p(px(12.0))
        .rounded(px(8.0))
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(Badge::new(badge_label).variant(badge_variant).theme(theme))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme.text_muted)
                                .child(item.provider.display_name()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(format!("{amt} RWF")),
                ),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(theme.text_secondary)
                .child(subtitle),
        )
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(6.0))
                .child(
                    Button::new(("sms-btn-personal", idx))
                        .variant(ButtonVariant::Default)
                        .size(ButtonSize::Xs)
                        .theme(theme)
                        .label(t(locale, "sms_capture.btn_personal"))
                        .on_click(move |_, window, cx| {
                            let fp = fp_personal.clone();
                            view_p.update(cx, |this, cx| {
                                this.open_quick_entry_from_sms(&fp, "personal", window, cx);
                            });
                        }),
                )
                .children(has_family.then(|| {
                    Button::new(("sms-btn-family", idx))
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::Xs)
                        .theme(theme)
                        .label(t(locale, "sms_capture.btn_family"))
                        .on_click(move |_, window, cx| {
                            let fp = fp_family.clone();
                            view_f.update(cx, |this, cx| {
                                this.open_quick_entry_from_sms(&fp, "family", window, cx);
                            });
                        })
                }))
                .child(
                    Button::new(("sms-btn-ignore", idx))
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Xs)
                        .theme(theme)
                        .label(t(locale, "sms_capture.btn_ignore"))
                        .on_click(move |_, _, cx| {
                            let fp = fp_ignore.clone();
                            view_i.update(cx, |this, cx| {
                                this.ignore_pending_sms(&fp, cx);
                            });
                        }),
                ),
        )
}
