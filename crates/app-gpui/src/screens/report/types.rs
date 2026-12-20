//! Strongly-typed view models and accounting snapshots for the 5-tab Financial Report screen.

use chrono::{DateTime, NaiveDate, Utc};
use gpui_kit::Hsla;
use rust_decimal::Decimal;
use umuryango_core_domain::models::{
    LoanDirection, LoanStatus, ProjectStatus, RecurringFrequency, TransactionType, WalletChannel,
};
use umuryango_core_domain::scope::LedgerScope;
use umuryango_i18n::Locale;
use uuid::Uuid;

use crate::state::ReportPeriod;

#[derive(Debug, Clone)]
pub struct PeriodWindow {
    pub period: ReportPeriod,
    pub anchor_date: NaiveDate,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub active_days: i64,
    pub title: String,
    pub range_label: String,
}

#[derive(Debug, Clone, Default)]
pub struct MoneyVelocity {
    pub per_day: Decimal,
    pub per_week: Decimal,
    pub per_month: Decimal,
    pub per_year: Decimal,
}

#[derive(Debug, Clone, Default)]
pub struct CoreMoneyMetrics {
    pub opening_balance: Decimal,
    pub external_income: Decimal,
    pub expenses: Decimal,
    pub closing_balance: Decimal,
    pub net_cash_flow: Decimal,
    pub savings_rate_pct: f64,
    pub income_velocity: MoneyVelocity,
    pub expense_velocity: MoneyVelocity,
    pub income_tx_count: usize,
    pub expense_tx_count: usize,
    pub handover_audit_total: Decimal,
    pub handover_count: usize,
}

#[derive(Debug, Clone)]
pub struct CashflowBucket {
    pub label: String,
    pub income: Decimal,
    pub expense: Decimal,
    pub inflow_ratio: f32,
    pub outflow_ratio: f32,
    pub has_inflow: bool,
    pub has_outflow: bool,
}

#[derive(Debug, Clone)]
pub struct CategorySlice {
    pub name: String,
    pub amount: Decimal,
    pub compact_amount: String,
    pub share_pct: i32,
    pub value_f32: f32,
    pub prev_amount: Option<Decimal>,
    pub delta_pct: Option<f64>,
    pub color: Hsla,
}

#[derive(Debug, Clone)]
pub struct WalletSummaryRow {
    pub id: Uuid,
    pub name: String,
    pub channel: WalletChannel,
    pub channel_label: String,
    pub custodian_name: String,
    pub balance: Decimal,
    pub is_active: bool,
    pub period_in: Decimal,
    pub period_out: Decimal,
    pub period_handovers: Decimal,
    pub touched_in_period: bool,
}

#[derive(Debug, Clone)]
pub struct CustodyGroup {
    pub custodian_name: String,
    pub total_balance: Decimal,
    pub share_pct: i32,
    pub wallets: Vec<WalletSummaryRow>,
}

#[derive(Debug, Clone)]
pub struct TxLedgerRow {
    pub id: Uuid,
    pub tx_date: DateTime<Utc>,
    pub date_label: String,
    pub time_label: String,
    pub tx_type: TransactionType,
    pub category: String,
    pub description: String,
    pub wallet_name: String,
    pub destination_wallet_name: Option<String>,
    pub actor_name: String,
    pub paid_to: Option<String>,
    pub amount: Decimal,
}

#[derive(Debug, Clone)]
pub struct HandoverAuditRow {
    pub id: Uuid,
    pub tx_date: DateTime<Utc>,
    pub date_label: String,
    pub from_wallet: String,
    pub to_wallet: String,
    pub actor_name: String,
    pub amount: Decimal,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct LoanSummaryRow {
    pub id: Uuid,
    pub counterparty: String,
    pub direction: LoanDirection,
    pub principal: Decimal,
    pub remaining: Decimal,
    pub repaid_pct: i32,
    pub status: LoanStatus,
    pub due_date: Option<NaiveDate>,
}

#[derive(Debug, Clone)]
pub struct RecurringSummaryRow {
    pub id: Uuid,
    pub title: String,
    pub tx_type: TransactionType,
    pub amount: Decimal,
    pub category: String,
    pub wallet_name: String,
    pub frequency: RecurringFrequency,
    pub next_due_date: NaiveDate,
    pub is_active: bool,
    pub paid_in_window: bool,
    pub due_in_next_7d: bool,
}

#[derive(Debug, Clone)]
pub struct ProjectSummaryRow {
    pub id: Uuid,
    pub name: String,
    pub status: ProjectStatus,
    pub is_completed: bool,
    pub target_amount: Decimal,
    pub allocated_amount: Decimal,
    pub remaining_amount: Decimal,
    pub pct: i32,
    pub wallet_name: Option<String>,
    pub target_date: Option<NaiveDate>,
}

#[derive(Debug, Clone)]
pub struct EventSummaryRow {
    pub id: Uuid,
    pub title: String,
    pub date: Option<NaiveDate>,
    pub date_label: String,
    pub organizer: Option<String>,
    pub is_birthday: bool,
    pub is_completed: bool,
    pub linked_savings_pct: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct TaskSummaryRow {
    pub id: Uuid,
    pub title: String,
    pub due_date: Option<NaiveDate>,
    pub due_label: String,
    pub target_time: Option<String>,
    pub assignee: Option<String>,
    pub is_completed: bool,
}

#[derive(Debug, Clone)]
pub struct MemberContributionRow {
    pub member_name: String,
    pub role_label: String,
    pub contributed: Decimal,
    pub spent: Decimal,
    pub currently_held: Decimal,
}

#[derive(Debug, Clone)]
pub struct MemberDirectoryRow {
    pub name: String,
    pub role_label: String,
    pub relationship_label: Option<String>,
    pub phone: String,
    pub held_balance: Decimal,
}

#[derive(Debug, Clone)]
pub struct YearHistoryRow {
    pub year: i32,
    pub income: Decimal,
    pub expense: Decimal,
    pub net_flow: Decimal,
    pub closing_balance: Decimal,
    pub handover_volume: Decimal,
    pub tx_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct DayReportData {
    pub spending_today: Decimal,
    pub baseline_daily_avg: Decimal,
    pub pace_delta_pct: Option<f64>,
    pub wallets_touched: Vec<WalletSummaryRow>,
    pub transactions: Vec<TxLedgerRow>,
    pub handovers: Vec<HandoverAuditRow>,
    pub events: Vec<EventSummaryRow>,
    pub tasks: Vec<TaskSummaryRow>,
}

#[derive(Debug, Clone, Default)]
pub struct WeekReportData {
    pub avg_spend_per_day: Decimal,
    pub mon_sun_bars: Vec<CashflowBucket>,
    pub y_ticks: [String; 4],
    pub top_categories: Vec<CategorySlice>,
    pub recurring_bills: Vec<RecurringSummaryRow>,
    pub project_allocs: Vec<ProjectSummaryRow>,
    pub tasks_done: usize,
    pub tasks_total: usize,
    pub tasks: Vec<TaskSummaryRow>,
    pub events: Vec<EventSummaryRow>,
}

#[derive(Debug, Clone, Default)]
pub struct MonthReportData {
    pub week_bars: Vec<CashflowBucket>,
    pub y_ticks: [String; 4],
    pub expense_categories: Vec<CategorySlice>,
    pub income_categories: Vec<CategorySlice>,
    pub recurring_bills: Vec<RecurringSummaryRow>,
    pub loans: Vec<LoanSummaryRow>,
    pub handovers: Vec<HandoverAuditRow>,
    pub projects: Vec<ProjectSummaryRow>,
    pub events: Vec<EventSummaryRow>,
    pub tasks: Vec<TaskSummaryRow>,
}

#[derive(Debug, Clone, Default)]
pub struct YearReportData {
    pub monthly_avg_income: Decimal,
    pub monthly_avg_expense: Decimal,
    pub year_start_balance: Decimal,
    pub year_end_balance: Decimal,
    pub year_growth: Decimal,
    pub month_bars: Vec<CashflowBucket>,
    pub y_ticks: [String; 4],
    pub peak_income_month: Option<(String, Decimal)>,
    pub peak_spend_month: Option<(String, Decimal)>,
    pub low_spend_month: Option<(String, Decimal)>,
    pub expense_categories: Vec<CategorySlice>,
    pub income_categories: Vec<CategorySlice>,
    pub completed_projects: Vec<ProjectSummaryRow>,
    pub active_projects: Vec<ProjectSummaryRow>,
    pub loans: Vec<LoanSummaryRow>,
    pub member_contributions: Vec<MemberContributionRow>,
}

#[derive(Debug, Clone, Default)]
pub struct AllTimeReportData {
    pub family_name: Option<String>,
    pub invite_code: Option<String>,
    pub members: Vec<MemberDirectoryRow>,
    pub liquid_wallets: Decimal,
    pub allocated_projects: Decimal,
    pub owed_to_us: Decimal,
    pub we_owe: Decimal,
    pub true_net_worth: Decimal,
    pub yearly_history: Vec<YearHistoryRow>,
    pub loans: Vec<LoanSummaryRow>,
    pub recurring: Vec<RecurringSummaryRow>,
    pub handovers: Vec<HandoverAuditRow>,
    pub projects: Vec<ProjectSummaryRow>,
    pub events: Vec<EventSummaryRow>,
    pub tasks: Vec<TaskSummaryRow>,
    pub full_ledger: Vec<TxLedgerRow>,
}

#[derive(Debug, Clone)]
pub struct ReportSnapshot {
    pub scope: LedgerScope,
    pub is_family: bool,
    pub scope_title: String,
    pub locale: Locale,
    pub generated_at: DateTime<Utc>,
    pub window: PeriodWindow,
    pub metrics: CoreMoneyMetrics,
    pub wallets: Vec<WalletSummaryRow>,
    pub custody_groups: Vec<CustodyGroup>,
    pub period_transactions: Vec<TxLedgerRow>,
    pub period_handovers: Vec<HandoverAuditRow>,
    pub day: DayReportData,
    pub week: WeekReportData,
    pub month: MonthReportData,
    pub year: YearReportData,
    pub all: AllTimeReportData,
}
