use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use umuryango_core_domain::models::{
    FamilyRole, LoanDirection, ProjectItemKind, RecurringFrequency, TimeMeridiem, TransactionType,
    WalletChannel,
};
use umuryango_core_domain::realtime::RealtimeEvent;
use umuryango_i18n::{Locale, Translator, terms};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AuthViewMode {
    #[default]
    Welcome,
    Login,
    Register,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthFocusField {
    Phone,
    Password,
    FullName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OnboardingStep {
    #[default]
    Choose,
    CreateFamily,
    FamilyCreated,
    JoinFamily,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MoneyTab {
    #[default]
    Overview,
    CashFlow,
    Commit,
    Savings,
}

impl MoneyTab {
    pub const fn to_index(self) -> usize {
        match self {
            Self::Overview => 0,
            Self::CashFlow => 1,
            Self::Commit => 2,
            Self::Savings => 3,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::CashFlow,
            2 => Self::Commit,
            3 => Self::Savings,
            _ => Self::Overview,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CashFlowSubTab {
    #[default]
    CashFlow,
    Categories,
}

impl CashFlowSubTab {
    pub const fn to_index(self) -> usize {
        match self {
            Self::CashFlow => 0,
            Self::Categories => 1,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Categories,
            _ => Self::CashFlow,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CommitSubTab {
    #[default]
    Loans,
    Handovers,
    Recurring,
}

impl CommitSubTab {
    pub const fn to_index(self) -> usize {
        match self {
            Self::Loans => 0,
            Self::Handovers => 1,
            Self::Recurring => 2,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Handovers,
            2 => Self::Recurring,
            _ => Self::Loans,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProjectsFilter {
    #[default]
    All,
    Savings,
    Events,
    Tasks,
}

impl ProjectsFilter {
    pub const fn to_index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Savings => 1,
            Self::Events => 2,
            Self::Tasks => 3,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Savings,
            2 => Self::Events,
            3 => Self::Tasks,
            _ => Self::All,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ReportPeriod {
    Day,
    Week,
    #[default]
    Month,
    Year,
    All,
}

impl ReportPeriod {
    pub const ALL: [Self; 5] = [Self::Day, Self::Week, Self::Month, Self::Year, Self::All];

    pub const fn to_index(self) -> usize {
        match self {
            Self::Day => 0,
            Self::Week => 1,
            Self::Month => 2,
            Self::Year => 3,
            Self::All => 4,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Day,
            1 => Self::Week,
            2 => Self::Month,
            3 => Self::Year,
            4 => Self::All,
            _ => Self::Month,
        }
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
            Self::All => "all",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MoneyCashflowFilter {
    #[default]
    All,
    Income,
    Expense,
    Handover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MoneyLoanFilter {
    #[default]
    All,
    Lent,
    Borrowed,
    Active,
    Repaid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MoneyRecurringFilter {
    #[default]
    All,
    Income,
    Expense,
    Active,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MemberTxFilter {
    #[default]
    All,
    Income,
    Expense,
    Handover,
}

impl MemberTxFilter {
    pub const fn to_index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Income => 1,
            Self::Expense => 2,
            Self::Handover => 3,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Income,
            2 => Self::Expense,
            3 => Self::Handover,
            _ => Self::All,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SettingsSubpage {
    #[default]
    Main,
    Profile,
    Family,
    Language,
    Appearance,
    Notifications,
    Devices,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DashboardTxFilter {
    #[default]
    All,
    Income,
    Expense,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Screen {
    Auth,
    Onboarding,
    Dashboard,
    Transactions,
    Reports,
    Projects,
    Loans,
    Plans,
    Notifications,
    Members,
    Settings,
    Terms,
}

impl Screen {
    pub fn label(&self, locale: Locale) -> String {
        match self {
            Screen::Auth => Translator::t(locale, terms::LOGIN_TITLE, None),
            Screen::Onboarding => Translator::t(locale, terms::ONBOARDING_TITLE, None),
            Screen::Dashboard => Translator::t(locale, terms::NAV_DASHBOARD, None),
            Screen::Transactions => Translator::t(locale, terms::NAV_TRANSACTIONS, None),
            Screen::Reports => Translator::t(locale, terms::NAV_REPORTS, None),
            Screen::Projects => Translator::t(locale, terms::NAV_PROJECTS, None),
            Screen::Loans => Translator::t(locale, terms::NAV_LOANS, None),
            Screen::Plans => Translator::t(locale, terms::NAV_PLANS, None),
            Screen::Notifications => umuryango_i18n::t(locale, "nav.notifications"),
            Screen::Members => Translator::t(locale, terms::NAV_MEMBERS, None),
            Screen::Settings => umuryango_i18n::t(locale, "settings.title"),
            Screen::Terms => umuryango_i18n::t(locale, "legal.title"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveModal {
    AddWallet,
    AddProject,
    AllocateProject {
        project_id: Uuid,
        title: String,
        remaining: Decimal,
        wallet_name: Option<String>,
    },
    AddLoan,
    RepayLoan {
        loan_id: Uuid,
        counterparty: String,
        remaining: Decimal,
    },
    AddPlan,
    AllocatePlan {
        plan_id: Uuid,
        title: String,
    },
    InviteMember,
    AddRecurring,
    EditRecurring {
        rule_id: Uuid,
    },
    PayRecurring {
        rule_id: Uuid,
    },
}

#[derive(Debug, Clone)]
pub struct EntityFormState {
    pub primary_text: String,
    pub secondary_text: String,
    pub amount_text: String,
    pub date_text: String,
    pub task_hour_text: String,
    pub task_minute_text: String,
    pub task_time_use_12h: bool,
    pub task_time_period: TimeMeridiem,
    pub project_date_picker_open: bool,
    pub project_kind: ProjectItemKind,
    pub project_connect_savings: bool,
    pub project_wallet_id: Option<Uuid>,
    pub project_assigned_to: Option<Uuid>,
    pub wallet_channel: WalletChannel,
    pub wallet_custodian_id: Option<Uuid>,
    pub loan_direction: LoanDirection,
    pub invite_role: FamilyRole,
    pub recurring_tx_type: TransactionType,
    pub recurring_frequency: RecurringFrequency,
    pub recurring_wallet_id: Option<Uuid>,
    pub recurring_category: String,
    pub recurring_weekday: u32,
    pub recurring_month_day: u32,
    pub recurring_yearly_month: u32,
    pub recurring_yearly_day: u32,
    pub recurring_date_picker_open: bool,
    pub recurring_next_due_override: Option<NaiveDate>,
    pub recurring_recipient_member_id: Option<Uuid>,
    pub recurring_recipient_name: String,
    pub recurring_recipient_wallet_id: Option<Uuid>,
    pub recurring_recipient_wallet_name: String,
    pub recurring_pay_date: NaiveDate,
    pub recurring_pay_date_picker_open: bool,
    pub recurring_pay_wallet_id: Option<Uuid>,
}

impl Default for EntityFormState {
    fn default() -> Self {
        Self {
            primary_text: String::new(),
            secondary_text: String::new(),
            amount_text: String::new(),
            date_text: String::new(),
            task_hour_text: String::new(),
            task_minute_text: String::new(),
            task_time_use_12h: false,
            task_time_period: TimeMeridiem::Am,
            project_date_picker_open: false,
            project_kind: ProjectItemKind::Savings,
            project_connect_savings: true,
            project_wallet_id: None,
            project_assigned_to: None,
            wallet_channel: WalletChannel::MobileMoney,
            wallet_custodian_id: None,
            loan_direction: LoanDirection::Lent,
            invite_role: FamilyRole::Member,
            recurring_tx_type: TransactionType::Income,
            recurring_frequency: RecurringFrequency::Monthly,
            recurring_wallet_id: None,
            recurring_category: String::new(),
            recurring_weekday: 0,
            recurring_month_day: 1,
            recurring_yearly_month: 1,
            recurring_yearly_day: 1,
            recurring_date_picker_open: false,
            recurring_next_due_override: None,
            recurring_recipient_member_id: None,
            recurring_recipient_name: String::new(),
            recurring_recipient_wallet_id: None,
            recurring_recipient_wallet_name: String::new(),
            recurring_pay_date: Utc::now().date_naive(),
            recurring_pay_date_picker_open: false,
            recurring_pay_wallet_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: Uuid,
    pub event: RealtimeEvent,
    pub message: String,
    pub timestamp: DateTime<Utc>,
    pub is_read: bool,
}
