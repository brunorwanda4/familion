use std::collections::HashMap;

use gpui_kit::{
    Context, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use umuryango_core_domain::models::{CategoryKind, TransactionType};
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::RootView;
use crate::common::{
    Button, ButtonSize, PresetRadius, Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
};
use crate::components::dashboard::{CategorySpendingCard, CategorySpendingItem};
use crate::components::money::{MoneyCategoryForm, MoneyCategoryInputs};
use crate::components::quick_entry::QuickEntryDialog;
use crate::screens::dashboard::formatters::{format_compact_rwf_precise, format_rwf};
use crate::state::AppState;
use crate::theme::SemanticTheme;

#[derive(Debug, Clone)]
struct CategoryBreakdownRow {
    name: String,
    kind: CategoryKind,
    amount: Decimal,
    count: usize,
    share_pct: i32,
    color: Hsla,
    is_active: bool,
    owned_category_id: Option<Uuid>,
    has_any_tx_relationship: bool,
}

fn category_slice_color(kind: CategoryKind, idx: usize, theme: &SemanticTheme) -> Hsla {
    let palette = match kind {
        CategoryKind::Income => [
            theme.income_color,
            theme.warning_color,
            theme.primary_hover,
            theme.text_secondary,
            theme.primary,
            theme.text_muted,
        ],
        CategoryKind::Expense => [
            theme.expense_color,
            theme.primary_hover,
            theme.warning_color,
            theme.primary,
            theme.text_secondary,
            theme.text_muted,
        ],
    };
    palette[idx % palette.len()]
}

fn build_kind_breakdown_rows(
    state: &AppState,
    kind: CategoryKind,
    theme: &SemanticTheme,
) -> Vec<CategoryBreakdownRow> {
    let mut map: HashMap<String, (String, Decimal, usize)> = HashMap::new();

    for default_cat in QuickEntryDialog::default_categories(kind) {
        map.insert(
            default_cat.to_lowercase(),
            ((*default_cat).to_string(), Decimal::ZERO, 0),
        );
    }

    for saved in &state.categories {
        if saved.kind == kind {
            map.entry(saved.name.trim().to_lowercase()).or_insert((
                saved.name.trim().to_string(),
                Decimal::ZERO,
                0,
            ));
        }
    }

    for tx in &state.transactions {
        let matches_kind = matches!(
            (kind, tx.tx_type),
            (CategoryKind::Income, TransactionType::Income)
                | (CategoryKind::Expense, TransactionType::Expense)
        );
        if matches_kind && tx.amount > Decimal::ZERO {
            let key = tx.category.trim().to_lowercase();
            let display = if tx.category.trim().is_empty() {
                t(state.locale, "transactions.general")
            } else {
                tx.category.trim().to_string()
            };
            let entry = map.entry(key).or_insert((display, Decimal::ZERO, 0));
            entry.1 += tx.amount;
            entry.2 += 1;
        }
    }

    let mut raw_rows: Vec<(String, Decimal, usize)> = map.into_values().collect();
    raw_rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    raw_rows
        .into_iter()
        .enumerate()
        .map(|(idx, (name, amount, count))| {
            let custom_cat = state
                .categories
                .iter()
                .find(|c| c.kind == kind && c.name.trim().eq_ignore_ascii_case(name.trim()));
            let is_active = custom_cat.map(|c| c.is_active).unwrap_or(true);
            let owned_category_id = custom_cat
                .filter(|c| state.is_own_category(c))
                .map(|c| c.id);
            let has_any_tx_relationship = count > 0
                || state
                    .transactions
                    .iter()
                    .chain(state.report_transactions.iter())
                    .any(|tx| tx.category.trim().eq_ignore_ascii_case(name.trim()));

            CategoryBreakdownRow {
                name,
                kind,
                amount,
                count,
                share_pct: 0,
                color: category_slice_color(kind, idx, theme),
                is_active,
                owned_category_id,
                has_any_tx_relationship,
            }
        })
        .collect()
}

fn build_combined_breakdown_rows(
    state: &AppState,
    theme: &SemanticTheme,
) -> (Vec<CategoryBreakdownRow>, Decimal) {
    let mut rows = build_kind_breakdown_rows(state, CategoryKind::Expense, theme);
    rows.extend(build_kind_breakdown_rows(
        state,
        CategoryKind::Income,
        theme,
    ));

    let combined_total: Decimal = rows.iter().map(|r| r.amount).sum();
    rows.sort_by(|a, b| {
        b.amount
            .cmp(&a.amount)
            .then_with(|| b.is_active.cmp(&a.is_active))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| {
                let a_rank = matches!(a.kind, CategoryKind::Income) as u8;
                let b_rank = matches!(b.kind, CategoryKind::Income) as u8;
                a_rank.cmp(&b_rank)
            })
    });

    for (idx, row) in rows.iter_mut().enumerate() {
        row.color = category_slice_color(row.kind, idx, theme);
        row.share_pct = if combined_total > Decimal::ZERO && row.amount > Decimal::ZERO {
            ((row.amount / combined_total) * Decimal::from(100))
                .round()
                .to_i32()
                .unwrap_or(0)
        } else {
            0
        };
    }

    (rows, combined_total)
}

pub fn render_categories_tab(
    state: &AppState,
    category_inputs: &MoneyCategoryInputs,
    _is_family: bool,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let locale = state.locale;
    let (rows, share_total) = build_combined_breakdown_rows(state, theme);

    let share_items: Vec<CategorySpendingItem> = rows
        .iter()
        .filter(|r| r.amount > Decimal::ZERO)
        .take(5)
        .map(|r| CategorySpendingItem {
            name: r.name.clone(),
            compact_amount: format_compact_rwf_precise(r.amount),
            share_pct: r.share_pct,
            value_f32: r.amount.to_f32().unwrap_or(0.0).max(0.0),
            color: r.color,
        })
        .collect();

    let pie_panel = CategorySpendingCard::render_custom(
        "money-cat-tab-pie",
        &t(locale, "money_page.share_title"),
        &t(locale, "money_page.total_caps"),
        &format_compact_rwf_precise(share_total),
        &t(locale, "dashboard.rwf_pct_header"),
        &t(locale, "money_page.share_empty"),
        &share_items,
        is_mobile,
        theme,
    );

    let total_len = rows.len();

    let header_block = div()
        .w_full()
        .p(px(if is_mobile { 14.0 } else { 20.0 }))
        .border_b_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_row()
        .flex_wrap()
        .justify_between()
        .items_center()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(t(locale, "money_page.categories_list_title")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(t(locale, "money_page.categories_list_sub")),
                ),
        )
        .child(MoneyCategoryForm::render(
            "categories-tab-add-form",
            CategoryKind::Expense,
            state,
            category_inputs,
            theme,
            cx,
        ));

    let list_body = if is_mobile {
        div()
            .w_full()
            .flex()
            .flex_col()
            .children(rows.into_iter().enumerate().map(|(idx, row)| {
                render_mobile_category_row(idx, idx + 1 == total_len, row, locale, theme, cx)
            }))
            .into_any_element()
    } else {
        Table::new("money-categories-breakdown-table")
            .theme(theme)
            .child(
                TableHeader::new().theme(theme).child(
                    TableRow::new()
                        .hoverable(false)
                        .border_bottom(false)
                        .theme(theme)
                        .child(
                            TableHead::new()
                                .label(t(locale, "money_page.col_category"))
                                .flex_1()
                                .min_w(px(160.0))
                                .theme(theme),
                        )
                        .child(
                            TableHead::new()
                                .label(t(locale, "money_page.col_type"))
                                .flex_none()
                                .w(px(110.0))
                                .theme(theme),
                        )
                        .child(
                            TableHead::new()
                                .label(t(locale, "money_page.col_tx_count"))
                                .flex_none()
                                .w(px(80.0))
                                .theme(theme),
                        )
                        .child(
                            TableHead::new()
                                .label(t(locale, "money_page.col_share"))
                                .flex_none()
                                .w(px(72.0))
                                .theme(theme),
                        )
                        .child(
                            TableHead::new()
                                .label(t(locale, "money_page.col_amount"))
                                .flex_none()
                                .w(px(136.0))
                                .align_right()
                                .theme(theme),
                        )
                        .child(
                            TableHead::new()
                                .label(t(locale, "money_page.col_actions"))
                                .flex_none()
                                .w(px(250.0))
                                .align_right()
                                .theme(theme),
                        ),
                ),
            )
            .child(
                TableBody::new().children(rows.into_iter().enumerate().map(|(idx, row)| {
                    render_category_breakdown_row(idx, idx + 1 == total_len, row, state, theme, cx)
                })),
            )
            .into_any_element()
    };

    let breakdown_card = div()
        .w_full()
        .rounded(theme.radius_xl())
        .overflow_hidden()
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .child(header_block)
        .child(list_body);

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(pie_panel)
        .child(breakdown_card)
}

fn render_mobile_category_row(
    idx: usize,
    is_last: bool,
    row: CategoryBreakdownRow,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let is_inc = row.kind == CategoryKind::Income;
    let is_active = row.is_active;
    let type_label = if is_inc {
        t(locale, "money_page.legend_income")
    } else {
        t(locale, "money_page.legend_expenses")
    };
    let cat_name = row.name.clone();
    let row_kind = row.kind;

    let mut container = div()
        .id(format!("mobile-cat-row-{idx}"))
        .w_full()
        .px(px(14.0))
        .py(px(10.0))
        .flex()
        .flex_col()
        .gap(px(6.0));

    if !is_last {
        container = container
            .border_b_1()
            .border_color(theme.border_subtle.opacity(0.65));
    }

    let mut top = div()
        .id(format!("mobile-cat-top-{idx}"))
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .size(px(8.0))
                        .rounded(PresetRadius::FULL)
                        .flex_shrink_0()
                        .bg(if is_active {
                            row.color
                        } else {
                            theme.text_muted.opacity(0.45)
                        }),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if is_active {
                            theme.text_primary
                        } else {
                            theme.text_muted
                        })
                        .child(row.name),
                )
                .children((!is_active).then(|| {
                    div()
                        .flex_shrink_0()
                        .px(px(5.0))
                        .py(px(1.5))
                        .rounded(theme.radius_sm())
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.border_subtle)
                        .text_size(px(10.0))
                        .text_color(theme.text_muted)
                        .child(t(locale, "categories.status_disabled"))
                })),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(if row.amount == Decimal::ZERO {
                    theme.text_muted
                } else if is_inc {
                    theme.income_color
                } else {
                    theme.expense_color
                })
                .child(format_rwf(row.amount)),
        );

    if is_active {
        top = top
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_quick_entry_for_category(row_kind, cat_name.clone(), window, cx);
            }));
    }

    container = container.child(top).child(
        div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .child(format!("{type_label} · {} · {}%", row.count, row.share_pct)),
            )
            .child(render_category_actions(
                idx,
                row.owned_category_id,
                is_active,
                row.has_any_tx_relationship,
                locale,
                theme,
                cx,
            )),
    );

    container
}

fn render_category_breakdown_row(
    idx: usize,
    is_last: bool,
    row: CategoryBreakdownRow,
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let locale = state.locale;
    let is_inc = row.kind == CategoryKind::Income;
    let type_label = if is_inc {
        t(locale, "money_page.legend_income")
    } else {
        t(locale, "money_page.legend_expenses")
    };
    let (badge_bg, badge_border, badge_fg) = if is_inc {
        (
            theme.income_color.opacity(0.14),
            theme.income_color.opacity(0.45),
            theme.income_color,
        )
    } else {
        (
            theme.primary_deep.opacity(0.45),
            theme.primary.opacity(0.50),
            theme.expense_color,
        )
    };

    let cat_name_for_click = row.name.clone();
    let row_kind = row.kind;
    let is_active = row.is_active;

    let mut name_cell_inner = div()
        .id(format!("cat-name-trigger-{idx}"))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .w(px(8.0))
                .h(px(8.0))
                .rounded(PresetRadius::FULL)
                .flex_shrink_0()
                .bg(if is_active {
                    row.color
                } else {
                    theme.text_muted.opacity(0.45)
                }),
        )
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if is_active {
                    theme.text_primary
                } else {
                    theme.text_muted
                })
                .truncate()
                .child(row.name),
        )
        .children((!is_active).then(|| {
            div()
                .px(px(6.0))
                .py(px(2.0))
                .rounded(theme.radius_sm())
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.border_subtle)
                .text_xs()
                .text_color(theme.text_muted)
                .child(t(locale, "categories.status_disabled"))
        }));

    if is_active {
        name_cell_inner =
            name_cell_inner
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_quick_entry_for_category(
                        row_kind,
                        cat_name_for_click.clone(),
                        window,
                        cx,
                    );
                }));
    }

    TableRow::new()
        .id(format!("cat-breakdown-row-{idx}"))
        .last(is_last)
        .theme(theme)
        .child(
            TableCell::new()
                .flex_1()
                .min_w(px(160.0))
                .theme(theme)
                .child(name_cell_inner),
        )
        .child(
            TableCell::new()
                .flex_none()
                .w(px(110.0))
                .theme(theme)
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(theme.radius_sm())
                        .bg(badge_bg)
                        .border_1()
                        .border_color(badge_border)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(badge_fg)
                        .child(type_label),
                ),
        )
        .child(
            TableCell::new()
                .flex_none()
                .w(px(80.0))
                .text_color(theme.text_muted)
                .text(row.count.to_string())
                .theme(theme),
        )
        .child(
            TableCell::new()
                .flex_none()
                .w(px(72.0))
                .text_color(theme.text_muted)
                .text(format!("{}%", row.share_pct))
                .theme(theme),
        )
        .child(
            TableCell::new()
                .flex_none()
                .w(px(136.0))
                .align_right()
                .theme(theme)
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if row.amount == Decimal::ZERO {
                            theme.text_muted
                        } else if is_inc {
                            theme.income_color
                        } else {
                            theme.expense_color
                        })
                        .child(format_rwf(row.amount)),
                ),
        )
        .child(
            TableCell::new()
                .flex_none()
                .w(px(250.0))
                .align_right()
                .theme(theme)
                .child(render_category_actions(
                    idx,
                    row.owned_category_id,
                    is_active,
                    row.has_any_tx_relationship,
                    locale,
                    theme,
                    cx,
                )),
        )
}

fn render_category_actions(
    idx: usize,
    owned_category_id: Option<Uuid>,
    is_active: bool,
    has_any_tx_relationship: bool,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    if let Some(cat_id) = owned_category_id {
        let toggle_label = if is_active {
            t(locale, "categories.disable_action")
        } else {
            t(locale, "categories.enable_action")
        };
        let can_delete = !has_any_tx_relationship;

        div()
            .flex()
            .flex_row()
            .justify_end()
            .items_center()
            .gap(px(6.0))
            .child(
                Button::new(format!("cat-edit-btn-{idx}"))
                    .outline()
                    .size(ButtonSize::Xs)
                    .label(t(locale, "categories.update_action"))
                    .theme(theme)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_edit_money_category_dialog(
                            cat_id,
                            "categories-tab-add-form".to_string(),
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new(format!("cat-toggle-btn-{idx}"))
                    .outline()
                    .size(ButtonSize::Xs)
                    .label(toggle_label)
                    .theme(theme)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_money_category_active(cat_id, cx);
                    })),
            )
            .children(can_delete.then(|| {
                Button::new(format!("cat-delete-btn-{idx}"))
                    .destructive()
                    .size(ButtonSize::Xs)
                    .label(t(locale, "categories.delete_action"))
                    .theme(theme)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.delete_money_category(cat_id, cx);
                    }))
            }))
            .into_any_element()
    } else {
        div()
            .flex()
            .justify_end()
            .text_xs()
            .text_color(theme.text_muted)
            .child("—")
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use rust_decimal::Decimal;
    use umuryango_core_domain::models::{
        CategoryKind, MoneyCategory, Transaction, TransactionType,
    };
    use umuryango_core_domain::scope::LedgerScope;
    use uuid::Uuid;

    use super::*;
    use crate::theme::{ThemeConfig, ThemeMode};

    #[test]
    fn combined_breakdown_includes_both_income_and_expense_with_delete_guards() {
        let uid = Uuid::new_v4();
        let other_uid = Uuid::new_v4();
        let scope = LedgerScope::Family {
            family_id: Uuid::new_v4(),
        };
        let wallet_id = Uuid::new_v4();
        let now = Utc::now();

        let used_expense_id = Uuid::new_v4();
        let unused_income_id = Uuid::new_v4();
        let disabled_other_id = Uuid::new_v4();

        let state = AppState {
            user_id: uid,
            active_scope: scope,
            categories: vec![
                MoneyCategory {
                    id: used_expense_id,
                    scope,
                    kind: CategoryKind::Expense,
                    name: "School Fees".to_string(),
                    created_by: Some(uid),
                    is_active: true,
                    created_at: now,
                },
                MoneyCategory {
                    id: unused_income_id,
                    scope,
                    kind: CategoryKind::Income,
                    name: "Coffee Harvest".to_string(),
                    created_by: Some(uid),
                    is_active: true,
                    created_at: now,
                },
                MoneyCategory {
                    id: disabled_other_id,
                    scope,
                    kind: CategoryKind::Expense,
                    name: "Legacy Fuel".to_string(),
                    created_by: Some(other_uid),
                    is_active: false,
                    created_at: now,
                },
            ],
            transactions: vec![
                Transaction {
                    id: Uuid::new_v4(),
                    scope,
                    source_wallet_id: wallet_id,
                    destination_wallet_id: None,
                    tx_type: TransactionType::Expense,
                    amount: Decimal::from(6000),
                    currency: "RWF".to_string(),
                    category: "School Fees".to_string(),
                    description: None,
                    authorized_by: uid,
                    paid_to: None,
                    tx_date: now,
                    created_at: now,
                },
                Transaction {
                    id: Uuid::new_v4(),
                    scope,
                    source_wallet_id: wallet_id,
                    destination_wallet_id: None,
                    tx_type: TransactionType::Income,
                    amount: Decimal::from(4000),
                    currency: "RWF".to_string(),
                    category: "Salary".to_string(),
                    description: None,
                    authorized_by: uid,
                    paid_to: None,
                    tx_date: now,
                    created_at: now,
                },
            ],
            ..Default::default()
        };

        let theme = SemanticTheme::from_config(&ThemeConfig::default(), ThemeMode::Dark);
        let (rows, total) = build_combined_breakdown_rows(&state, &theme);

        assert_eq!(total, Decimal::from(10000));
        assert!(rows.iter().any(|r| r.kind == CategoryKind::Income));
        assert!(rows.iter().any(|r| r.kind == CategoryKind::Expense));

        let school_row = rows.iter().find(|r| r.name == "School Fees").unwrap();
        assert_eq!(school_row.kind, CategoryKind::Expense);
        assert_eq!(school_row.amount, Decimal::from(6000));
        assert_eq!(school_row.share_pct, 60);
        assert_eq!(school_row.owned_category_id, Some(used_expense_id));
        assert!(school_row.has_any_tx_relationship);

        let salary_row = rows.iter().find(|r| r.name == "Salary").unwrap();
        assert_eq!(salary_row.kind, CategoryKind::Income);
        assert_eq!(salary_row.amount, Decimal::from(4000));
        assert_eq!(salary_row.share_pct, 40);

        let coffee_row = rows.iter().find(|r| r.name == "Coffee Harvest").unwrap();
        assert_eq!(coffee_row.kind, CategoryKind::Income);
        assert_eq!(coffee_row.amount, Decimal::ZERO);
        assert_eq!(coffee_row.owned_category_id, Some(unused_income_id));
        assert!(!coffee_row.has_any_tx_relationship);

        let disabled_row = rows.iter().find(|r| r.name == "Legacy Fuel").unwrap();
        assert!(!disabled_row.is_active);
        assert_eq!(disabled_row.owned_category_id, None);
    }
}
