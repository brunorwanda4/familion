use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use umuryango_core_domain::models::{
    CategoryKind, Family, FamilyRole, FamilyWithRole, LoanDirection, PendingFamilyInvite,
    ProjectItemKind, Transaction, TransactionType, User, Wallet, WalletChannel,
};
use umuryango_core_domain::scope::LedgerScope;
use umuryango_i18n::Locale;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResponse {
    pub token: String,
    #[serde(default)]
    pub user: Option<User>,
    #[serde(default)]
    pub user_id: Option<Uuid>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub full_name: Option<String>,
    #[serde(default)]
    pub locale: Option<Locale>,
    #[serde(default)]
    pub families: Vec<FamilyWithRole>,
    #[serde(default)]
    pub pending_invites: Vec<PendingFamilyInvite>,
    #[serde(default)]
    pub is_new_account: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub full_name: String,
    pub phone: Option<String>,
    pub phone_number: Option<String>,
    pub gender: Option<String>,
    pub password: String,
    pub confirm_password: Option<String>,
    pub email: Option<String>,
    pub preferred_locale: Option<Locale>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub birth_date: Option<chrono::NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub google_signup_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub phone: Option<String>,
    pub login: Option<String>,
    pub email: Option<String>,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateFamilyRequest {
    pub name: String,
    pub description: Option<String>,
    pub currency: Option<String>,
    #[serde(default)]
    pub member_phones: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<FamilyRole>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relationship_role: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateFamilyResponse {
    pub family: Family,
    pub invite_code: String,
    #[serde(default)]
    pub added_invites_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JoinFamilyRequest {
    pub invite_code: Option<String>,
    pub invite_id: Option<Uuid>,
    pub display_name: Option<String>,
    pub role: Option<FamilyRole>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relationship_role: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JoinFamilyResponse {
    pub status: String,
    pub family_id: Uuid,
    pub family_name: String,
    pub role: FamilyRole,
    pub family: Family,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateWalletRequest {
    pub name: String,
    pub channel: WalletChannel,
    pub currency: String,
    pub account_number: Option<String>,
    pub custodian_id: Option<Uuid>,
    pub scope: String,
    pub family_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCategoryRequest {
    pub scope: String,
    pub family_id: Option<Uuid>,
    pub kind: CategoryKind,
    pub name: String,
    pub idempotency_key: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCategoryRequest {
    pub kind: CategoryKind,
    pub name: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustodyWalletView {
    pub id: Uuid,
    pub scope: LedgerScope,
    pub channel: WalletChannel,
    pub name: String,
    pub account_number: Option<String>,
    pub currency: String,
    pub balance: Decimal,
    pub custodian_id: Option<Uuid>,
    pub custodian_name: Option<String>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl CustodyWalletView {
    pub fn into_wallet(self) -> (Wallet, Option<String>) {
        let custodian_name = self.custodian_name;
        let wallet = Wallet {
            id: self.id,
            scope: self.scope,
            channel: self.channel,
            name: self.name,
            account_number: self.account_number,
            currency: self.currency,
            balance: self.balance,
            custodian_id: self.custodian_id,
            is_active: self.is_active,
            created_at: self.created_at,
            updated_at: self.updated_at,
        };
        (wallet, custodian_name)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTransactionRequest {
    pub scope: String,
    pub family_id: Option<Uuid>,
    pub source_wallet_id: Uuid,
    pub destination_wallet_id: Option<Uuid>,
    pub tx_type: TransactionType,
    pub amount: Decimal,
    pub category: String,
    pub description: Option<String>,
    pub paid_to: Option<String>,
    pub receipt_url: Option<String>,
    pub tx_date: Option<DateTime<Utc>>,
    pub idempotency_key: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorized_by: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateTransactionRequest {
    pub source_wallet_id: Uuid,
    pub tx_type: TransactionType,
    pub amount: Decimal,
    pub category: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteTransactionResponse {
    pub deleted_id: Uuid,
    pub wallet_id: Uuid,
    pub wallet_balance: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionExecutionResult {
    pub transaction: Transaction,
    pub source_wallet_balance: Decimal,
    pub destination_wallet_balance: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProjectRequest {
    pub scope: String,
    pub family_id: Option<Uuid>,
    pub item_kind: ProjectItemKind,
    pub connect_to_savings: bool,
    pub linked_wallet_id: Option<Uuid>,
    pub assigned_to: Option<Uuid>,
    pub name: String,
    pub description: Option<String>,
    pub target_amount: Decimal,
    pub start_date: Option<chrono::NaiveDate>,
    pub target_end_date: Option<chrono::NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllocateProjectRequest {
    pub amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleProjectRequest {
    pub is_completed: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateLoanRequest {
    pub scope: String,
    pub family_id: Option<Uuid>,
    pub counterparty_name: String,
    pub principal_amount: Decimal,
    pub interest_rate: Option<Decimal>,
    pub due_date: Option<chrono::NaiveDate>,
    pub direction: LoanDirection,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePlanRequest {
    pub scope: String,
    pub family_id: Option<Uuid>,
    pub title: String,
    pub description: Option<String>,
    pub estimated_cost: Decimal,
    pub target_date: Option<chrono::NaiveDate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareLinkResponse {
    pub share_token: String,
    pub share_url: String,
    #[serde(default)]
    pub whatsapp_preview_text: String,
    pub expires_at: DateTime<Utc>,
}
