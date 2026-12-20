use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::time::sleep;
use tracing::{info, warn};
use umuryango_api_client::{
    ApiClient, ApiClientError, CreateCategoryRequest, CreateLoanRequest, CreatePlanRequest,
    CreateProjectRequest, CreateTransactionRequest, CreateWalletRequest, UpdateCategoryRequest,
    UpdateTransactionRequest,
};
use umuryango_core_domain::models::{FuturePlan, Loan, TransactionType};
use umuryango_core_domain::scope::LedgerScope;

use crate::cache_repo::CacheRepository;
use crate::db::LocalDatabase;
use crate::project_repo::ProjectRepository;
use crate::sync_queue::{QueuedMutation, SyncMutation, SyncQueueRepository};
use crate::sync_reconcile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FlushReport {
    pub synced_count: usize,
    pub remaining_pending: usize,
    pub is_offline: bool,
    pub remapped_ids: bool,
    pub unauthorized: bool,
}

struct MutationOutcome {
    synced: bool,
    is_offline: bool,
    remapped: bool,
    unauthorized: bool,
}

impl MutationOutcome {
    fn synced(remapped: bool) -> Self {
        Self {
            synced: true,
            is_offline: false,
            remapped,
            unauthorized: false,
        }
    }

    fn failed(flags: (bool, bool)) -> Self {
        Self {
            synced: false,
            is_offline: flags.0,
            remapped: false,
            unauthorized: flags.1,
        }
    }
}

pub struct SyncWorkerHandle {
    is_running: Arc<AtomicBool>,
}

impl SyncWorkerHandle {
    pub fn stop(&self) {
        self.is_running.store(false, Ordering::SeqCst);
    }

    pub fn is_active(&self) -> bool {
        self.is_running.load(Ordering::SeqCst)
    }
}

pub struct SyncWorker;

impl SyncWorker {
    /// Starts a background synchronization worker that flushes queued offline mutations
    /// and periodically pulls fresh remote data from the Actix-web server.
    pub fn start(
        db: Arc<std::sync::Mutex<LocalDatabase>>,
        client: ApiClient,
        scope: LedgerScope,
        poll_interval: Duration,
    ) -> SyncWorkerHandle {
        let is_running = Arc::new(AtomicBool::new(true));
        let running_clone = is_running.clone();

        tokio::spawn(async move {
            info!("SyncWorker started with poll interval {:?}", poll_interval);

            while running_clone.load(Ordering::SeqCst) {
                let report = Self::flush_pending_mutations_detailed(&db, &client).await;

                if !report.is_offline && client.get_token().await.is_some() {
                    Self::pull_remote_state(&db, &client, &scope).await;
                }

                sleep(poll_interval).await;
            }

            info!("SyncWorker stopped.");
        });

        SyncWorkerHandle { is_running }
    }

    /// Synchronously flushes all pending and retryable mutations in the queue and returns synced count.
    pub async fn flush_pending_mutations(
        db: &Arc<std::sync::Mutex<LocalDatabase>>,
        client: &ApiClient,
    ) -> usize {
        Self::flush_pending_mutations_detailed(db, client)
            .await
            .synced_count
    }

    /// Flushes queued offline mutations sequentially, reloading each queued item from SQLite
    /// right before execution so child mutations see remapped server IDs from parent creations.
    pub async fn flush_pending_mutations_detailed(
        db: &Arc<std::sync::Mutex<LocalDatabase>>,
        client: &ApiClient,
    ) -> FlushReport {
        let pending_ids: Vec<uuid::Uuid> = {
            let locked = db.lock().unwrap();
            let queue_repo = SyncQueueRepository::new(&locked);
            let _ = queue_repo.recover_in_flight();
            queue_repo
                .list_pending(100)
                .unwrap_or_default()
                .into_iter()
                .map(|m| m.id)
                .collect()
        };

        let mut report = FlushReport::default();
        for item_id in pending_ids {
            let item = {
                let locked = db.lock().unwrap();
                SyncQueueRepository::new(&locked)
                    .get(item_id)
                    .ok()
                    .flatten()
            };
            let Some(item) = item else {
                continue;
            };
            if item.status != "pending" && item.status != "failed" {
                continue;
            }

            let outcome = Self::process_mutation_outcome(db, client, &item).await;
            if outcome.synced {
                report.synced_count += 1;
            }
            if outcome.remapped {
                report.remapped_ids = true;
            }
            if outcome.unauthorized {
                report.unauthorized = true;
                break;
            }
            if outcome.is_offline {
                report.is_offline = true;
                break;
            }
        }

        report.remaining_pending = {
            let locked = db.lock().unwrap();
            SyncQueueRepository::new(&locked)
                .pending_count()
                .unwrap_or(0)
        };
        report
    }

    fn record_sync_error(
        db: &Arc<std::sync::Mutex<LocalDatabase>>,
        item_id: uuid::Uuid,
        e: &ApiClientError,
    ) -> (bool, bool) {
        let locked = db.lock().unwrap();
        let q_repo = SyncQueueRepository::new(&locked);
        match e {
            ApiClientError::Reqwest(req_err) => {
                let _ = q_repo.reset_to_pending_offline(item_id, &req_err.to_string());
                (true, false)
            }
            ApiClientError::ServerError {
                status,
                code,
                message,
            } if *status >= 502 => {
                let _ = q_repo.reset_to_pending_offline(item_id, &format!("{code}: {message}"));
                (true, false)
            }
            ApiClientError::ServerError {
                status: 401,
                code,
                message,
            } => {
                let _ = q_repo.reset_to_pending_offline(item_id, &format!("{code}: {message}"));
                (false, true)
            }
            ApiClientError::ServerError { code, message, .. } => {
                let _ = q_repo.mark_failed(item_id, &format!("{code}: {message}"));
                (false, false)
            }
            _ => {
                let _ = q_repo.mark_failed(item_id, &e.to_string());
                (false, false)
            }
        }
    }

    pub async fn process_mutation(
        db: &Arc<std::sync::Mutex<LocalDatabase>>,
        client: &ApiClient,
        item: &QueuedMutation,
    ) {
        let _ = Self::process_mutation_outcome(db, client, item).await;
    }

    async fn process_mutation_outcome(
        db: &Arc<std::sync::Mutex<LocalDatabase>>,
        client: &ApiClient,
        item: &QueuedMutation,
    ) -> MutationOutcome {
        {
            let locked = db.lock().unwrap();
            let repo = SyncQueueRepository::new(&locked);
            let _ = repo.mark_in_flight(item.id);
        }

        match &item.mutation {
            SyncMutation::CreateWallet {
                local_wallet_id,
                scope,
                family_id,
                name,
                channel,
                currency,
                account_number,
                custodian_id,
            } => {
                let req = CreateWalletRequest {
                    name: name.clone(),
                    channel: *channel,
                    currency: currency.clone(),
                    account_number: account_number.clone(),
                    custodian_id: *custodian_id,
                    scope: scope.clone(),
                    family_id: *family_id,
                };
                match client.create_wallet(&req).await {
                    Ok(server_wallet) => {
                        let remapped = server_wallet.id != *local_wallet_id;
                        let locked = db.lock().unwrap();
                        let _ = sync_reconcile::reconcile_wallet_id(
                            &locked,
                            *local_wallet_id,
                            &server_wallet,
                        );
                        let _ = SyncQueueRepository::new(&locked).mark_synced(item.id);
                        MutationOutcome::synced(remapped)
                    }
                    Err(e) => {
                        warn!("Offline wallet creation {} failed: {:?}", item.id, e);
                        MutationOutcome::failed(Self::record_sync_error(db, item.id, &e))
                    }
                }
            }
            SyncMutation::CreateCategory {
                idempotency_key,
                scope,
                family_id,
                kind,
                name,
            } => {
                let req = CreateCategoryRequest {
                    scope: scope.clone(),
                    family_id: *family_id,
                    kind: *kind,
                    name: name.clone(),
                    idempotency_key: Some(*idempotency_key),
                };

                match client.create_category(&req).await {
                    Ok(cat) => {
                        let locked = db.lock().unwrap();
                        let q_repo = SyncQueueRepository::new(&locked);
                        let cache_repo = CacheRepository::new(&locked);
                        let _ = q_repo.mark_synced(item.id);
                        let _ = cache_repo.upsert_money_category(&cat);
                        MutationOutcome::synced(false)
                    }
                    Err(ApiClientError::ServerError { status: 409, .. }) => {
                        let locked = db.lock().unwrap();
                        let q_repo = SyncQueueRepository::new(&locked);
                        let _ = q_repo.mark_synced(item.id);
                        MutationOutcome::synced(false)
                    }
                    Err(e) => {
                        warn!("Offline category mutation {} failed: {:?}", item.id, e);
                        MutationOutcome::failed(Self::record_sync_error(db, item.id, &e))
                    }
                }
            }
            SyncMutation::UpdateCategory {
                category_id,
                kind,
                name,
                is_active,
            } => {
                let req = UpdateCategoryRequest {
                    kind: *kind,
                    name: name.clone(),
                    is_active: *is_active,
                };
                match client.update_category(*category_id, &req).await {
                    Ok(cat) => {
                        let locked = db.lock().unwrap();
                        let q_repo = SyncQueueRepository::new(&locked);
                        let cache_repo = CacheRepository::new(&locked);
                        let _ = q_repo.mark_synced(item.id);
                        let _ = cache_repo.upsert_money_category(&cat);
                        MutationOutcome::synced(false)
                    }
                    Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
                }
            }
            SyncMutation::DeleteCategory { category_id } => {
                match client.delete_category(*category_id).await {
                    Ok(()) | Err(ApiClientError::ServerError { status: 404, .. }) => {
                        let locked = db.lock().unwrap();
                        let q_repo = SyncQueueRepository::new(&locked);
                        let _ = q_repo.mark_synced(item.id);
                        MutationOutcome::synced(false)
                    }
                    Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
                }
            }
            SyncMutation::CreateTransaction {
                idempotency_key,
                scope,
                family_id,
                source_wallet_id,
                destination_wallet_id,
                tx_type,
                amount,
                category,
                description,
                paid_to,
                receipt_url,
                tx_date,
                authorized_by,
            } => {
                let req = CreateTransactionRequest {
                    scope: scope.clone(),
                    family_id: *family_id,
                    source_wallet_id: *source_wallet_id,
                    destination_wallet_id: *destination_wallet_id,
                    tx_type: *tx_type,
                    amount: *amount,
                    category: category.clone(),
                    description: description.clone(),
                    paid_to: paid_to.clone(),
                    receipt_url: receipt_url.clone(),
                    tx_date: *tx_date,
                    idempotency_key: Some(*idempotency_key),
                    authorized_by: *authorized_by,
                };

                match client.create_transaction(&req).await {
                    Ok(result) => {
                        let remapped = result.transaction.id != *idempotency_key;
                        let locked = db.lock().unwrap();
                        let q_repo = SyncQueueRepository::new(&locked);
                        let cache_repo = CacheRepository::new(&locked);

                        if remapped {
                            let _ = cache_repo.delete_transaction(*idempotency_key);
                            let _ = q_repo.remap_entity_id(*idempotency_key, result.transaction.id);
                        }
                        let _ = cache_repo.save_transaction(&result.transaction);
                        let _ = q_repo.mark_synced(item.id);
                        let _ = cache_repo
                            .update_wallet_balance(*source_wallet_id, result.source_wallet_balance);
                        if let (Some(did), Some(dbal)) =
                            (*destination_wallet_id, result.destination_wallet_balance)
                        {
                            let _ = cache_repo.update_wallet_balance(did, dbal);
                        }
                        MutationOutcome::synced(remapped)
                    }
                    Err(e) => {
                        warn!("Offline mutation {} failed: {:?}", item.id, e);
                        MutationOutcome::failed(Self::record_sync_error(db, item.id, &e))
                    }
                }
            }
            SyncMutation::UpdateTransaction {
                transaction_id,
                source_wallet_id,
                tx_type,
                amount,
                category,
                description,
            } => {
                let req = UpdateTransactionRequest {
                    source_wallet_id: *source_wallet_id,
                    tx_type: *tx_type,
                    amount: *amount,
                    category: category.clone(),
                    description: description.clone(),
                };
                match client.update_transaction(*transaction_id, &req).await {
                    Ok(result) => {
                        let locked = db.lock().unwrap();
                        let q_repo = SyncQueueRepository::new(&locked);
                        let cache_repo = CacheRepository::new(&locked);
                        let _ = q_repo.mark_synced(item.id);
                        let _ = cache_repo.save_transaction(&result.transaction);
                        let _ = cache_repo
                            .update_wallet_balance(*source_wallet_id, result.source_wallet_balance);
                        MutationOutcome::synced(false)
                    }
                    Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
                }
            }
            SyncMutation::DeleteTransaction { transaction_id } => {
                match client.delete_transaction(*transaction_id).await {
                    Ok(res) => {
                        let locked = db.lock().unwrap();
                        let q_repo = SyncQueueRepository::new(&locked);
                        let cache_repo = CacheRepository::new(&locked);
                        let _ = q_repo.mark_synced(item.id);
                        let _ = cache_repo.delete_transaction(res.deleted_id);
                        let _ = cache_repo.update_wallet_balance(res.wallet_id, res.wallet_balance);
                        MutationOutcome::synced(false)
                    }
                    Err(ApiClientError::ServerError { status: 404, .. }) => {
                        let locked = db.lock().unwrap();
                        let q_repo = SyncQueueRepository::new(&locked);
                        let _ = q_repo.mark_synced(item.id);
                        MutationOutcome::synced(false)
                    }
                    Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
                }
            }
            SyncMutation::CreateHandover {
                idempotency_key,
                family_id,
                source_wallet_id,
                destination_wallet_id,
                amount,
                notes,
            } => {
                let req = CreateTransactionRequest {
                    scope: "family".to_string(),
                    family_id: Some(*family_id),
                    source_wallet_id: *source_wallet_id,
                    destination_wallet_id: Some(*destination_wallet_id),
                    tx_type: TransactionType::Handover,
                    amount: *amount,
                    category: "Handover".to_string(),
                    description: notes.clone(),
                    paid_to: None,
                    receipt_url: None,
                    tx_date: None,
                    idempotency_key: Some(*idempotency_key),
                    authorized_by: None,
                };

                match client.create_transaction(&req).await {
                    Ok(result) => {
                        let remapped = result.transaction.id != *idempotency_key;
                        let locked = db.lock().unwrap();
                        let q_repo = SyncQueueRepository::new(&locked);
                        let cache_repo = CacheRepository::new(&locked);

                        if remapped {
                            let _ = cache_repo.delete_transaction(*idempotency_key);
                            let _ = q_repo.remap_entity_id(*idempotency_key, result.transaction.id);
                        }
                        let _ = cache_repo.save_transaction(&result.transaction);
                        let _ = q_repo.mark_synced(item.id);
                        let _ = cache_repo
                            .update_wallet_balance(*source_wallet_id, result.source_wallet_balance);
                        if let Some(dbal) = result.destination_wallet_balance {
                            let _ = cache_repo.update_wallet_balance(*destination_wallet_id, dbal);
                        }
                        MutationOutcome::synced(remapped)
                    }
                    Err(e) => {
                        warn!("Offline handover {} failed: {:?}", item.id, e);
                        MutationOutcome::failed(Self::record_sync_error(db, item.id, &e))
                    }
                }
            }
            SyncMutation::CreateProject {
                local_project_id,
                scope,
                family_id,
                item_kind,
                connect_to_savings,
                linked_wallet_id,
                assigned_to,
                name,
                description,
                target_amount,
                start_date,
                target_end_date,
                target_time,
            } => {
                let req = CreateProjectRequest {
                    scope: scope.clone(),
                    family_id: *family_id,
                    item_kind: *item_kind,
                    connect_to_savings: *connect_to_savings,
                    linked_wallet_id: *linked_wallet_id,
                    assigned_to: *assigned_to,
                    name: name.clone(),
                    description: description.clone(),
                    target_amount: *target_amount,
                    start_date: *start_date,
                    target_end_date: *target_end_date,
                    target_time: target_time.clone(),
                };
                match client.create_project(&req).await {
                    Ok(server_project) => {
                        let remapped = server_project.id != *local_project_id;
                        let locked = db.lock().unwrap();
                        let _ = sync_reconcile::reconcile_project_id(
                            &locked,
                            *local_project_id,
                            &server_project,
                        );
                        let _ = SyncQueueRepository::new(&locked).mark_synced(item.id);
                        MutationOutcome::synced(remapped)
                    }
                    Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
                }
            }
            SyncMutation::ToggleProjectComplete {
                project_id,
                is_completed,
            } => match client
                .toggle_project_complete(*project_id, *is_completed)
                .await
            {
                Ok(server_project) => {
                    let locked = db.lock().unwrap();
                    let _ = ProjectRepository::new(&locked).save_project(&server_project);
                    let _ = SyncQueueRepository::new(&locked).mark_synced(item.id);
                    MutationOutcome::synced(false)
                }
                Err(ApiClientError::ServerError { status: 404, .. }) => {
                    let locked = db.lock().unwrap();
                    let _ = SyncQueueRepository::new(&locked).mark_synced(item.id);
                    MutationOutcome::synced(false)
                }
                Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
            },
            SyncMutation::AllocateProject { project_id, amount } => {
                match client.allocate_project(*project_id, *amount).await {
                    Ok(server_project) => {
                        let locked = db.lock().unwrap();
                        let _ = ProjectRepository::new(&locked).save_project(&server_project);
                        let _ = SyncQueueRepository::new(&locked).mark_synced(item.id);
                        MutationOutcome::synced(false)
                    }
                    Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
                }
            }
            SyncMutation::CreateLoan {
                local_loan_id,
                scope,
                family_id,
                counterparty_name,
                principal_amount,
                interest_rate,
                due_date,
                direction,
                notes,
            } => {
                let req = CreateLoanRequest {
                    scope: scope.clone(),
                    family_id: *family_id,
                    counterparty_name: counterparty_name.clone(),
                    principal_amount: *principal_amount,
                    interest_rate: *interest_rate,
                    due_date: *due_date,
                    direction: *direction,
                    notes: notes.clone(),
                };
                match client.create_loan(&req).await {
                    Ok(server_loan) => {
                        let remapped = server_loan.id != *local_loan_id;
                        let locked = db.lock().unwrap();
                        let _ = sync_reconcile::reconcile_loan_id(
                            &locked,
                            *local_loan_id,
                            &server_loan,
                        );
                        let _ = SyncQueueRepository::new(&locked).mark_synced(item.id);
                        MutationOutcome::synced(remapped)
                    }
                    Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
                }
            }
            SyncMutation::RepayLoan {
                loan_id, amount, ..
            } => match client.repay_loan(*loan_id, *amount).await {
                Ok(val) => {
                    let locked = db.lock().unwrap();
                    if let Ok(loan) = serde_json::from_value::<Loan>(val) {
                        let _ = CacheRepository::new(&locked).save_loan(&loan);
                    }
                    let _ = SyncQueueRepository::new(&locked).mark_synced(item.id);
                    MutationOutcome::synced(false)
                }
                Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
            },
            SyncMutation::CreatePlan {
                local_plan_id,
                scope,
                family_id,
                title,
                description,
                estimated_cost,
                target_date,
            } => {
                let req = CreatePlanRequest {
                    scope: scope.clone(),
                    family_id: *family_id,
                    title: title.clone(),
                    description: description.clone(),
                    estimated_cost: *estimated_cost,
                    target_date: *target_date,
                };
                match client.create_plan(&req).await {
                    Ok(server_plan) => {
                        let remapped = server_plan.id != *local_plan_id;
                        let locked = db.lock().unwrap();
                        let _ = sync_reconcile::reconcile_plan_id(
                            &locked,
                            *local_plan_id,
                            &server_plan,
                        );
                        let _ = SyncQueueRepository::new(&locked).mark_synced(item.id);
                        MutationOutcome::synced(remapped)
                    }
                    Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
                }
            }
            SyncMutation::AllocatePlan {
                plan_id, amount, ..
            } => match client.allocate_plan(*plan_id, *amount).await {
                Ok(val) => {
                    let locked = db.lock().unwrap();
                    if let Ok(plan) = serde_json::from_value::<FuturePlan>(val) {
                        let _ = CacheRepository::new(&locked).save_future_plan(&plan);
                    }
                    let _ = SyncQueueRepository::new(&locked).mark_synced(item.id);
                    MutationOutcome::synced(false)
                }
                Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
            },
            SyncMutation::MarkNotificationsRead => match client.mark_all_notifications_read().await
            {
                Ok(()) => {
                    let locked = db.lock().unwrap();
                    let _ = SyncQueueRepository::new(&locked).mark_synced(item.id);
                    MutationOutcome::synced(false)
                }
                Err(e) => MutationOutcome::failed(Self::record_sync_error(db, item.id, &e)),
            },
        }
    }

    pub async fn pull_remote_state(
        db: &Arc<std::sync::Mutex<LocalDatabase>>,
        client: &ApiClient,
        scope: &LedgerScope,
    ) {
        if let Ok(wallets) = client.list_wallets(scope).await {
            let locked = db.lock().unwrap();
            let repo = CacheRepository::new(&locked);
            for w in wallets {
                let _ = repo.upsert_wallet(&w);
            }
        }

        if let Ok(categories) = client.list_categories(scope).await {
            let locked = db.lock().unwrap();
            let repo = CacheRepository::new(&locked);
            for cat in categories {
                let _ = repo.upsert_money_category(&cat);
            }
        }

        if let Ok(txs) = client.list_transactions(scope).await {
            let locked = db.lock().unwrap();
            let repo = CacheRepository::new(&locked);
            for t in txs {
                let _ = repo.save_transaction(&t);
            }
        }

        if let Ok(projects) = client.list_projects(scope).await {
            let locked = db.lock().unwrap();
            let repo = ProjectRepository::new(&locked);
            for p in projects {
                let _ = repo.save_project(&p);
            }
        }

        if let Ok(loans) = client.list_loans(scope).await {
            let locked = db.lock().unwrap();
            let repo = CacheRepository::new(&locked);
            for l in loans {
                let _ = repo.save_loan(&l);
            }
        }

        if let Ok(plans) = client.list_future_plans(scope).await {
            let locked = db.lock().unwrap();
            let repo = CacheRepository::new(&locked);
            for pl in plans {
                let _ = repo.save_future_plan(&pl);
            }
        }
    }
}
