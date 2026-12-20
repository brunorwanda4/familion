use std::collections::HashSet;

use chrono::{DateTime, Utc};
use rusqlite::{Result, params};
use umuryango_core_domain::models::{FuturePlan, Loan, Project, Wallet};
use umuryango_core_domain::scope::LedgerScope;
use uuid::Uuid;

use crate::cache_repo::CacheRepository;
use crate::db::LocalDatabase;
use crate::project_repo::ProjectRepository;
use crate::sync_queue::SyncQueueRepository;

/// Authoritative server IDs for a scope used when pruning stale local SQLite rows.
pub struct ScopeSyncedIds<'a> {
    pub wallet_ids: &'a [Uuid],
    pub category_ids: &'a [Uuid],
    pub transaction_ids: &'a [Uuid],
    pub oldest_fetched_tx: Option<DateTime<Utc>>,
    pub project_ids: &'a [Uuid],
    pub loan_ids: &'a [Uuid],
    pub plan_ids: &'a [Uuid],
}

/// Replaces a temporary offline `local_id` with the authoritative server-assigned `Wallet`
/// across local SQLite caches and any pending/retryable mutations in `sync_queue`.
pub fn reconcile_wallet_id(
    db: &LocalDatabase,
    local_id: Uuid,
    server_wallet: &Wallet,
) -> Result<()> {
    if local_id == server_wallet.id {
        return CacheRepository::new(db).upsert_wallet(server_wallet);
    }

    let old_s = local_id.to_string();
    let new_s = server_wallet.id.to_string();
    let conn = db.conn();
    conn.execute("BEGIN IMMEDIATE", [])?;
    let res = (|| -> Result<()> {
        conn.execute(
            "UPDATE transactions SET source_wallet_id = ?1 WHERE source_wallet_id = ?2",
            params![&new_s, &old_s],
        )?;
        conn.execute(
            "UPDATE transactions SET destination_wallet_id = ?1 WHERE destination_wallet_id = ?2",
            params![&new_s, &old_s],
        )?;
        conn.execute(
            "UPDATE projects SET linked_wallet_id = ?1 WHERE linked_wallet_id = ?2",
            params![&new_s, &old_s],
        )?;
        conn.execute(
            "UPDATE recurring_rules SET wallet_id = ?1 WHERE wallet_id = ?2",
            params![&new_s, &old_s],
        )?;
        conn.execute(
            "UPDATE recurring_rules SET recipient_wallet_id = ?1 WHERE recipient_wallet_id = ?2",
            params![&new_s, &old_s],
        )?;
        conn.execute(
            "UPDATE recurring_payments SET wallet_id = ?1 WHERE wallet_id = ?2",
            params![&new_s, &old_s],
        )?;
        conn.execute(
            "UPDATE recurring_payments SET recipient_wallet_id = ?1 WHERE recipient_wallet_id = ?2",
            params![&new_s, &old_s],
        )?;
        conn.execute(
            "UPDATE wallet_custodians_cache SET wallet_id = ?1 WHERE wallet_id = ?2",
            params![&new_s, &old_s],
        )?;
        conn.execute("DELETE FROM wallets WHERE id = ?1", [&old_s])?;
        Ok(())
    })();
    match res {
        Ok(()) => {
            conn.execute("COMMIT", [])?;
        }
        Err(err) => {
            let _ = conn.execute("ROLLBACK", []);
            return Err(err);
        }
    }

    CacheRepository::new(db).upsert_wallet(server_wallet)?;
    SyncQueueRepository::new(db).remap_entity_id(local_id, server_wallet.id)?;
    Ok(())
}

/// Replaces a temporary offline `local_id` with the authoritative server `Project`
/// and remaps any queued `ToggleProjectComplete` / `AllocateProject` mutations.
pub fn reconcile_project_id(
    db: &LocalDatabase,
    local_id: Uuid,
    server_project: &Project,
) -> Result<()> {
    let project_repo = ProjectRepository::new(db);
    if local_id != server_project.id {
        project_repo.delete_project(local_id)?;
        SyncQueueRepository::new(db).remap_entity_id(local_id, server_project.id)?;
    }
    project_repo.save_project(server_project)?;
    Ok(())
}

/// Replaces a temporary offline `local_id` with the authoritative server `Loan`
/// and remaps any queued `RepayLoan` mutations.
pub fn reconcile_loan_id(db: &LocalDatabase, local_id: Uuid, server_loan: &Loan) -> Result<()> {
    if local_id != server_loan.id {
        db.conn()
            .execute("DELETE FROM loans WHERE id = ?1", [local_id.to_string()])?;
        SyncQueueRepository::new(db).remap_entity_id(local_id, server_loan.id)?;
    }
    CacheRepository::new(db).save_loan(server_loan)?;
    Ok(())
}

/// Replaces a temporary offline `local_id` with the authoritative server `FuturePlan`
/// and remaps any queued `AllocatePlan` mutations.
pub fn reconcile_plan_id(
    db: &LocalDatabase,
    local_id: Uuid,
    server_plan: &FuturePlan,
) -> Result<()> {
    if local_id != server_plan.id {
        db.conn().execute(
            "DELETE FROM future_plans WHERE id = ?1",
            [local_id.to_string()],
        )?;
        SyncQueueRepository::new(db).remap_entity_id(local_id, server_plan.id)?;
    }
    CacheRepository::new(db).save_future_plan(server_plan)?;
    Ok(())
}

fn scope_columns(scope: &LedgerScope) -> (&'static str, Option<String>, Option<String>) {
    match scope {
        LedgerScope::Personal { user_id } => ("personal", None, Some(user_id.to_string())),
        LedgerScope::Family { family_id } => ("family", Some(family_id.to_string()), None),
    }
}

fn prune_table_not_in(
    db: &LocalDatabase,
    table: &str,
    scope: &LedgerScope,
    keep_ids: &[Uuid],
) -> Result<()> {
    let (scope_type, fid_str, uid_str) = scope_columns(scope);
    let keep_set: HashSet<String> = keep_ids.iter().map(ToString::to_string).collect();
    let select_sql = format!(
        "SELECT id FROM {table} WHERE scope_type = ?1 AND (?2 IS NULL OR family_id = ?2) AND (?3 IS NULL OR user_id = ?3)"
    );
    let mut stmt = db.conn().prepare(&select_sql)?;
    let rows = stmt.query_map(params![scope_type, fid_str, uid_str], |r| {
        r.get::<_, String>(0)
    })?;
    let mut to_delete = Vec::new();
    for r in rows {
        let id = r?;
        if !keep_set.contains(&id) {
            to_delete.push(id);
        }
    }
    drop(stmt);

    if to_delete.is_empty() {
        return Ok(());
    }
    let delete_sql = format!("DELETE FROM {table} WHERE id = ?1");
    for id in to_delete {
        db.conn().execute(&delete_sql, [id])?;
    }
    Ok(())
}

/// Removes locally cached items for `scope` that no longer exist on the server.
/// Only call when `sync_queue` has no pending mutations so offline-created items are never pruned.
pub fn prune_scope_caches_not_in(
    db: &LocalDatabase,
    scope: &LedgerScope,
    ids: &ScopeSyncedIds<'_>,
) -> Result<()> {
    prune_table_not_in(db, "wallets", scope, ids.wallet_ids)?;
    prune_table_not_in(db, "money_categories", scope, ids.category_ids)?;
    prune_table_not_in(db, "projects", scope, ids.project_ids)?;
    prune_table_not_in(db, "loans", scope, ids.loan_ids)?;
    prune_table_not_in(db, "future_plans", scope, ids.plan_ids)?;

    // Backend list_transactions returns up to 100 recent transactions; preserve history older than
    // the oldest fetched timestamp when 100 items were returned.
    let (scope_type, fid_str, uid_str) = scope_columns(scope);
    let keep_txs: HashSet<String> = ids
        .transaction_ids
        .iter()
        .map(ToString::to_string)
        .collect();
    let mut stmt = db.conn().prepare(
        "SELECT id, tx_date FROM transactions
         WHERE scope_type = ?1
           AND (?2 IS NULL OR family_id = ?2)
           AND (?3 IS NULL OR user_id = ?3)",
    )?;
    let rows = stmt.query_map(params![scope_type, fid_str, uid_str], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    let mut tx_to_delete = Vec::new();
    for r in rows {
        let (id, tx_date_str) = r?;
        if keep_txs.contains(&id) {
            continue;
        }
        let within_window = match ids.oldest_fetched_tx {
            None => true,
            Some(cutoff) => DateTime::parse_from_rfc3339(&tx_date_str)
                .map(|dt| dt.with_timezone(&Utc) >= cutoff)
                .unwrap_or(true),
        };
        if within_window {
            tx_to_delete.push(id);
        }
    }
    drop(stmt);
    for id in tx_to_delete {
        db.conn()
            .execute("DELETE FROM transactions WHERE id = ?1", [id])?;
    }

    Ok(())
}
