use actix_web::{HttpResponse, web};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use umuryango_core_domain::DomainError;
use umuryango_core_domain::ledger::LedgerValidator;
use umuryango_core_domain::models::{
    FamilyRole, Transaction, TransactionType, Wallet, WalletChannel,
};
use umuryango_core_domain::scope::LedgerScope;
use umuryango_i18n::t;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::{ApiError, LocalizedErrorResponse};
use crate::handlers::notifications_helper::notify_family_activity;
use crate::handlers::transactions::TransactionExecutionResult;
use crate::middleware::{AuthenticatedUser, require_family_membership, set_current_user_context};
use crate::state::AppState;

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateTransactionPayload {
    #[schema(value_type = String, format = "uuid")]
    pub source_wallet_id: Uuid,
    pub tx_type: TransactionType,
    #[schema(value_type = String, example = "45000.00")]
    pub amount: Decimal,
    #[schema(example = "Food & Groceries")]
    pub category: String,
    #[schema(example = "Updated description")]
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct DeleteTransactionResponse {
    #[schema(value_type = String, format = "uuid")]
    pub deleted_id: Uuid,
    #[schema(value_type = String, format = "uuid")]
    pub wallet_id: Uuid,
    #[schema(value_type = String, example = "250000.00")]
    pub wallet_balance: Decimal,
}

#[derive(sqlx::FromRow)]
struct LockedTxRow {
    id: Uuid,
    scope: String,
    user_id: Uuid,
    family_id: Option<Uuid>,
    source_wallet_id: Uuid,
    tx_type: String,
    amount: Decimal,
    currency: String,
    category: String,
    tx_date: DateTime<Utc>,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct MutationWalletRow {
    id: Uuid,
    scope: String,
    user_id: Option<Uuid>,
    family_id: Option<Uuid>,
    wallet_type: String,
    name: String,
    account_number: Option<String>,
    currency: String,
    balance: Decimal,
    custodian_id: Option<Uuid>,
    is_active: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl MutationWalletRow {
    fn into_domain(self) -> Wallet {
        let channel = match self.wallet_type.to_lowercase().as_str() {
            "bank" => WalletChannel::Bank,
            "momo" | "mobile_money" => WalletChannel::MobileMoney,
            _ => WalletChannel::CashInHand,
        };
        let scope = if self.scope.eq_ignore_ascii_case("family") {
            LedgerScope::Family {
                family_id: self.family_id.unwrap_or_default(),
            }
        } else {
            LedgerScope::Personal {
                user_id: self.user_id.unwrap_or_default(),
            }
        };

        Wallet {
            id: self.id,
            scope,
            channel,
            name: self.name,
            account_number: self.account_number,
            currency: self.currency,
            balance: self.balance,
            custodian_id: self.custodian_id,
            is_active: self.is_active,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

fn parse_money_tx_type(raw: &str) -> Option<TransactionType> {
    match raw.trim().to_lowercase().as_str() {
        "income" => Some(TransactionType::Income),
        "expense" => Some(TransactionType::Expense),
        _ => None,
    }
}

/// Update an income or expense entry created by the authenticated user
#[utoipa::path(
    put,
    path = "/api/v1/transactions/{id}",
    tag = "Transactions",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "Transaction UUID")
    ),
    request_body = UpdateTransactionPayload,
    responses(
        (status = 200, description = "Transaction updated and wallet balance adjusted", body = TransactionExecutionResult),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Not entry author", body = LocalizedErrorResponse),
        (status = 404, description = "Transaction or wallet not found", body = LocalizedErrorResponse),
        (status = 409, description = "Insufficient balance or validation conflict", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn update_transaction(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    path: web::Path<Uuid>,
    payload: web::Json<UpdateTransactionPayload>,
) -> Result<HttpResponse, ApiError> {
    let loc = user.locale;
    let tx_id = path.into_inner();

    if !matches!(
        payload.tx_type,
        TransactionType::Income | TransactionType::Expense
    ) {
        return Err(ApiError::domain(DomainError::UnauthorizedRole, loc));
    }

    let mut db_tx = data
        .db
        .begin()
        .await
        .map_err(|e| ApiError::database(e, loc))?;

    set_current_user_context(&mut db_tx, user.user_id)
        .await
        .map_err(|e| ApiError::database(e, loc))?;

    let existing = sqlx::query_as::<_, LockedTxRow>(
        r#"
        SELECT id, scope::TEXT as scope, user_id, family_id, source_wallet_id,
               tx_type::TEXT as tx_type, amount, currency, category, tx_date, created_at
        FROM transactions
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(tx_id)
    .fetch_optional(&mut *db_tx)
    .await
    .map_err(|e| ApiError::database(e, loc))?
    .ok_or_else(|| ApiError::not_found(loc))?;

    if existing.user_id != user.user_id {
        let msg = t(loc, "money_page.only_own_entry_error");
        return Err(ApiError::forbidden(msg, loc));
    }

    let Some(old_tx_type) = parse_money_tx_type(&existing.tx_type) else {
        return Err(ApiError::domain(DomainError::UnauthorizedRole, loc));
    };

    let (scope, actor_role) = if existing.scope.eq_ignore_ascii_case("family") {
        let Some(fid) = existing.family_id else {
            return Err(ApiError::not_found(loc));
        };
        let member = require_family_membership(&data.db, user.user_id, fid, loc).await?;
        (LedgerScope::Family { family_id: fid }, member.role)
    } else {
        (
            LedgerScope::Personal {
                user_id: user.user_id,
            },
            FamilyRole::Head,
        )
    };

    let mut wallet_ids = vec![existing.source_wallet_id];
    if payload.source_wallet_id != existing.source_wallet_id {
        wallet_ids.push(payload.source_wallet_id);
    }

    let rows = sqlx::query_as::<_, MutationWalletRow>(
        r#"
        SELECT id, scope::TEXT as scope, user_id, family_id, wallet_type::TEXT as wallet_type,
               name, account_number, currency, balance, custodian_id, is_active, created_at, updated_at
        FROM wallets
        WHERE id = ANY($1)
        FOR UPDATE
        "#,
    )
    .bind(&wallet_ids)
    .fetch_all(&mut *db_tx)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    if rows.len() != wallet_ids.len() {
        return Err(ApiError::domain(DomainError::NotFound, loc));
    }

    let mut domain_wallets: Vec<Wallet> = rows
        .into_iter()
        .map(MutationWalletRow::into_domain)
        .collect();

    // 1. Reverse previous transaction impact on its original wallet
    if let Some(old_wallet) = domain_wallets
        .iter_mut()
        .find(|w| w.id == existing.source_wallet_id)
    {
        let prior_balance = old_wallet.balance;
        match old_tx_type {
            TransactionType::Income => old_wallet.balance -= existing.amount,
            TransactionType::Expense => old_wallet.balance += existing.amount,
            TransactionType::Handover => {}
        }
        if payload.source_wallet_id != existing.source_wallet_id
            && old_wallet.balance < Decimal::ZERO
        {
            return Err(ApiError::domain(
                DomainError::InsufficientCustodyBalance {
                    wallet: old_wallet.name.clone(),
                    available: prior_balance,
                    requested: existing.amount,
                },
                loc,
            ));
        }
    }

    let updated_tx = Transaction {
        id: existing.id,
        scope,
        source_wallet_id: payload.source_wallet_id,
        destination_wallet_id: None,
        tx_type: payload.tx_type,
        amount: payload.amount,
        currency: existing.currency,
        category: payload.category.trim().to_string(),
        description: payload
            .description
            .as_ref()
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty()),
        authorized_by: user.user_id,
        paid_to: None,
        tx_date: existing.tx_date,
        created_at: existing.created_at,
    };

    // 2. Validate & apply updated transaction on target wallet
    LedgerValidator::validate_and_apply_transaction(&updated_tx, actor_role, &mut domain_wallets)
        .map_err(|e| ApiError::domain(e, loc))?;

    for w in &domain_wallets {
        if w.balance < Decimal::ZERO {
            return Err(ApiError::domain(
                DomainError::InsufficientCustodyBalance {
                    wallet: w.name.clone(),
                    available: Decimal::ZERO,
                    requested: w.balance.abs(),
                },
                loc,
            ));
        }
    }

    let now = Utc::now();
    for w in &domain_wallets {
        sqlx::query("UPDATE wallets SET balance = $1, updated_at = $2 WHERE id = $3")
            .bind(w.balance)
            .bind(now)
            .bind(w.id)
            .execute(&mut *db_tx)
            .await
            .map_err(|e| ApiError::database(e, loc))?;
    }

    let new_type_str = match payload.tx_type {
        TransactionType::Income => "income",
        TransactionType::Expense => "expense",
        TransactionType::Handover => "custody_handover",
    };

    sqlx::query(
        r#"
        UPDATE transactions
        SET source_wallet_id = $1,
            tx_type = $2::transaction_type,
            amount = $3,
            category = $4,
            description = $5
        WHERE id = $6
        "#,
    )
    .bind(updated_tx.source_wallet_id)
    .bind(new_type_str)
    .bind(updated_tx.amount)
    .bind(&updated_tx.category)
    .bind(&updated_tx.description)
    .bind(updated_tx.id)
    .execute(&mut *db_tx)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    db_tx
        .commit()
        .await
        .map_err(|e| ApiError::database(e, loc))?;

    if let LedgerScope::Family { family_id } = updated_tx.scope {
        notify_family_activity(
            &data,
            family_id,
            user.user_id,
            "transaction_updated",
            &updated_tx.category,
            None,
        )
        .await;
    }

    let src_balance = domain_wallets
        .iter()
        .find(|w| w.id == updated_tx.source_wallet_id)
        .map(|w| w.balance)
        .unwrap_or(Decimal::ZERO);

    Ok(HttpResponse::Ok().json(TransactionExecutionResult {
        transaction: updated_tx,
        source_wallet_balance: src_balance,
        destination_wallet_balance: None,
    }))
}

/// Remove an income or expense entry created by the authenticated user and reverse its wallet impact
#[utoipa::path(
    delete,
    path = "/api/v1/transactions/{id}",
    tag = "Transactions",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "Transaction UUID")
    ),
    responses(
        (status = 200, description = "Transaction deleted and wallet balance restored", body = DeleteTransactionResponse),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Not entry author", body = LocalizedErrorResponse),
        (status = 404, description = "Transaction not found", body = LocalizedErrorResponse),
        (status = 409, description = "Reversal would make wallet balance negative", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn delete_transaction(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    path: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    let loc = user.locale;
    let tx_id = path.into_inner();

    let mut db_tx = data
        .db
        .begin()
        .await
        .map_err(|e| ApiError::database(e, loc))?;

    set_current_user_context(&mut db_tx, user.user_id)
        .await
        .map_err(|e| ApiError::database(e, loc))?;

    let existing = sqlx::query_as::<_, LockedTxRow>(
        r#"
        SELECT id, scope::TEXT as scope, user_id, family_id, source_wallet_id,
               tx_type::TEXT as tx_type, amount, currency, category, tx_date, created_at
        FROM transactions
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(tx_id)
    .fetch_optional(&mut *db_tx)
    .await
    .map_err(|e| ApiError::database(e, loc))?
    .ok_or_else(|| ApiError::not_found(loc))?;

    if existing.user_id != user.user_id {
        let msg = t(loc, "money_page.only_own_entry_error");
        return Err(ApiError::forbidden(msg, loc));
    }

    let Some(old_tx_type) = parse_money_tx_type(&existing.tx_type) else {
        return Err(ApiError::domain(DomainError::UnauthorizedRole, loc));
    };

    if existing.scope.eq_ignore_ascii_case("family")
        && let Some(fid) = existing.family_id
    {
        require_family_membership(&data.db, user.user_id, fid, loc).await?;
    }

    let wallet_row = sqlx::query_as::<_, MutationWalletRow>(
        r#"
        SELECT id, scope::TEXT as scope, user_id, family_id, wallet_type::TEXT as wallet_type,
               name, account_number, currency, balance, custodian_id, is_active, created_at, updated_at
        FROM wallets
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(existing.source_wallet_id)
    .fetch_optional(&mut *db_tx)
    .await
    .map_err(|e| ApiError::database(e, loc))?
    .ok_or_else(|| ApiError::domain(DomainError::NotFound, loc))?;

    let mut wallet = wallet_row.into_domain();
    match old_tx_type {
        TransactionType::Income => {
            if wallet.balance < existing.amount {
                return Err(ApiError::domain(
                    DomainError::InsufficientCustodyBalance {
                        wallet: wallet.name.clone(),
                        available: wallet.balance,
                        requested: existing.amount,
                    },
                    loc,
                ));
            }
            wallet.balance -= existing.amount;
        }
        TransactionType::Expense => {
            wallet.balance += existing.amount;
        }
        TransactionType::Handover => {}
    }

    let now = Utc::now();
    sqlx::query("UPDATE wallets SET balance = $1, updated_at = $2 WHERE id = $3")
        .bind(wallet.balance)
        .bind(now)
        .bind(wallet.id)
        .execute(&mut *db_tx)
        .await
        .map_err(|e| ApiError::database(e, loc))?;

    sqlx::query("DELETE FROM transactions WHERE id = $1")
        .bind(tx_id)
        .execute(&mut *db_tx)
        .await
        .map_err(|e| ApiError::database(e, loc))?;

    db_tx
        .commit()
        .await
        .map_err(|e| ApiError::database(e, loc))?;

    if existing.scope.eq_ignore_ascii_case("family")
        && let Some(fid) = existing.family_id
    {
        notify_family_activity(
            &data,
            fid,
            user.user_id,
            "transaction_deleted",
            &existing.category,
            None,
        )
        .await;
    }

    Ok(HttpResponse::Ok().json(DeleteTransactionResponse {
        deleted_id: tx_id,
        wallet_id: wallet.id,
        wallet_balance: wallet.balance,
    }))
}
