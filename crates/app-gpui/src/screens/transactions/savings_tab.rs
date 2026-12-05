//! Savings tab for the Money page (`Screen::Transactions`), displaying active
//! future plans and family savings projects with Allocate & + Add triggers.

use gpui_kit::{Context, IntoElement};
use umuryango_i18n::t;

use crate::RootView;
use crate::components::dashboard::{GoalsFooterAction, GoalsHeaderAction, GoalsProgressCard};
use crate::screens::transactions::metrics::MoneyPageSnapshot;
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub fn render_savings_tab(
    snap: &MoneyPageSnapshot,
    state: &AppState,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let locale = state.locale;
    let empty_msg = (!snap.is_family).then(|| t(locale, "money_page.personal_goals_empty"));

    GoalsProgressCard::render_with_actions(
        "money-savings-goals",
        &snap.savings_goals,
        GoalsHeaderAction::AddPlan,
        GoalsFooterAction::None,
        empty_msg,
        locale,
        is_mobile,
        theme,
        cx,
    )
}
