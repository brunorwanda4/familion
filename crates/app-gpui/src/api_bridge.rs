//! Async bridge between GPUI's UI executor and the native Tokio/reqwest API client.
//!
//! On native targets, HTTP calls run on a dedicated Tokio multi-threaded runtime
//! and resolve back to GPUI via `tokio::sync::oneshot`, avoiding both UI thread
//! blocking and Tokio reactor panics inside GPUI's executor.

use std::collections::HashMap;
use umuryango_core_domain::models::{
    FamilyJoinRequestView, FamilyMemberView, FamilyWithRole, FuturePlan, Loan, MoneyCategory,
    PendingFamilyInvite, Project, Transaction, User, UserNotificationView, Wallet,
};
use umuryango_core_domain::scope::LedgerScope;
use umuryango_i18n::Locale;
use uuid::Uuid;

#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex};
#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::{ApiClient, ApiClientError};
#[cfg(not(target_arch = "wasm32"))]
use umuryango_storage_local::{
    CacheRepository, FamilyCacheRepository, LocalDatabase, ProjectRepository, SyncQueueRepository,
    SyncWorker, sync_reconcile,
};

/// Full authoritative snapshot fetched from PostgreSQL for a single scope.
#[derive(Debug, Clone)]
pub struct ScopeSnapshot {
    pub scope: LedgerScope,
    pub current_user: Option<User>,
    pub wallets: Vec<Wallet>,
    pub custodian_names: HashMap<Uuid, String>,
    pub categories: Vec<MoneyCategory>,
    pub transactions: Vec<Transaction>,
    pub projects: Vec<Project>,
    pub loans: Vec<Loan>,
    pub future_plans: Vec<FuturePlan>,
    pub members: Vec<FamilyMemberView>,
    pub families: Vec<FamilyWithRole>,
    pub pending_invites: Vec<PendingFamilyInvite>,
    pub family_join_requests: Vec<FamilyJoinRequestView>,
    pub my_join_requests: Vec<FamilyJoinRequestView>,
    pub notifications: Vec<UserNotificationView>,
    pub pending_sync_count: usize,
}

fn non_empty_env_var(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn non_empty_opt(val: Option<&'static str>) -> Option<String> {
    val.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

/// Returns `true` when `url` points at a local loopback address (`127.0.0.1` / `localhost` / `::1`).
pub(crate) fn is_loopback_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    let without_scheme = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let host_port = without_scheme.split('/').next().unwrap_or("");
    let host = if let Some(bracketed) = host_port.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    matches!(host, "127.0.0.1" | "localhost" | "0.0.0.0" | "::1")
}

/// Normalizes a raw API base URL into `(http_base_url, websocket_url)`.
pub(crate) fn build_api_urls(raw: Option<&str>) -> (String, String) {
    let candidate = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("http://127.0.0.1:4433");

    let trimmed = candidate.trim_end_matches('/');
    let base = trimmed
        .strip_suffix("/api/v1")
        .unwrap_or(trimmed)
        .trim_end_matches('/')
        .to_string();

    let ws = if let Some(rest) = base.strip_prefix("https://") {
        format!("wss://{rest}/api/v1/ws")
    } else if let Some(rest) = base.strip_prefix("http://") {
        format!("ws://{rest}/api/v1/ws")
    } else {
        format!("ws://{base}/api/v1/ws")
    };

    (base, ws)
}

/// Resolves the API HTTP and WebSocket URLs from runtime/compile-time env vars or defaults.
pub fn resolve_api_urls() -> (String, String) {
    let raw = non_empty_env_var("FAMILION_API_URL")
        .or_else(|| non_empty_env_var("UMURYANGO_API_URL"))
        .or_else(|| non_empty_env_var("API_URL"))
        .or_else(|| non_empty_env_var("NEXT_PUBLIC_API_URL"))
        .or_else(|| non_empty_env_var("PUBLIC_BASE_URL"))
        .or_else(|| non_empty_opt(option_env!("FAMILION_API_URL")))
        .or_else(|| non_empty_opt(option_env!("UMURYANGO_API_URL")))
        .or_else(|| non_empty_opt(option_env!("API_URL")))
        .or_else(|| non_empty_opt(option_env!("NEXT_PUBLIC_API_URL")))
        .or_else(|| non_empty_opt(option_env!("PUBLIC_BASE_URL")));

    build_api_urls(raw.as_deref())
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
pub struct ApiBridge {
    pub client: ApiClient,
    runtime: Arc<tokio::runtime::Runtime>,
}

#[cfg(not(target_arch = "wasm32"))]
impl ApiBridge {
    pub fn new(locale: Locale) -> Self {
        let (base_url, ws_url) = resolve_api_urls();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .thread_name("familion-api")
            .build()
            .expect("Failed to initialize Tokio runtime for API client");

        Self {
            client: ApiClient::new(base_url, ws_url, locale),
            runtime: Arc::new(runtime),
        }
    }

    pub fn base_url(&self) -> String {
        self.client.base_url().to_string()
    }

    /// Runs a Tokio-dependent future on the dedicated Tokio runtime and returns
    /// an executor-agnostic future that can be awaited inside GPUI's `cx.spawn`.
    pub fn run<T, F>(&self, fut: F) -> impl std::future::Future<Output = T> + Send + 'static
    where
        T: Send + 'static,
        F: std::future::Future<Output = T> + Send + 'static,
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.runtime.spawn(async move {
            let res = fut.await;
            let _ = tx.send(res);
        });
        async move { rx.await.expect("API runtime task terminated unexpectedly") }
    }

    /// Flushes pending offline mutations (if any) and pulls fresh authoritative state
    /// from PostgreSQL for the given scope, updating the local SQLite cache.
    pub async fn fetch_scope_snapshot(
        client: ApiClient,
        scope: LedgerScope,
        db: Option<Arc<Mutex<LocalDatabase>>>,
    ) -> Result<ScopeSnapshot, ApiClientError> {
        if let Some(ref db_arc) = db {
            let _ = SyncWorker::flush_pending_mutations(db_arc, &client).await;
        }

        let current_user = client.get_me().await.ok();
        let detailed_wallets = client.list_wallets_detailed(&scope).await?;
        let mut wallets = Vec::with_capacity(detailed_wallets.len());
        let mut custodian_names = HashMap::new();
        for view in detailed_wallets {
            let wid = view.id;
            let (wallet, cname) = view.into_wallet();
            if let Some(name) = cname {
                custodian_names.insert(wid, name);
            }
            wallets.push(wallet);
        }

        let categories_res = client.list_categories(&scope).await;
        let categories_ok = categories_res.is_ok();
        let categories = categories_res.unwrap_or_default();
        let transactions = client.list_transactions(&scope).await?;
        let projects = client.list_projects(&scope).await?;
        let loans = client.list_loans(&scope).await?;
        let future_plans = client.list_plans(&scope).await?;
        let families_res = client.list_families().await;
        let families_ok = families_res.is_ok();
        let families = families_res.unwrap_or_default();
        let pending_invites = client.list_pending_invites().await.unwrap_or_default();
        let my_join_requests = client.list_my_join_requests().await.unwrap_or_default();
        let notifications_res = client.list_notifications().await;
        let notifications_ok = notifications_res.is_ok();
        let notifications = notifications_res.unwrap_or_default();

        let (members, family_join_requests, join_requests_ok) = match scope {
            LedgerScope::Family { family_id } => {
                let m = client.list_family_members(family_id).await?;
                let r_res = client.list_family_join_requests(family_id).await;
                let r_ok = r_res.is_ok();
                let r = r_res.unwrap_or_default();
                (m, r, r_ok)
            }
            LedgerScope::Personal { .. } => (Vec::new(), Vec::new(), false),
        };

        let mut pending_sync_count = 0;
        if let Some(ref db_arc) = db
            && let Ok(locked) = db_arc.lock()
        {
            let repo = CacheRepository::new(&locked);
            let project_repo = ProjectRepository::new(&locked);
            let fam_repo = FamilyCacheRepository::new(&locked);
            for w in &wallets {
                let _ = repo.upsert_wallet(w);
            }
            for cat in &categories {
                let _ = repo.upsert_money_category(cat);
            }
            for tx in &transactions {
                let _ = repo.save_transaction(tx);
            }
            for p in &projects {
                let _ = project_repo.save_project(p);
            }
            for l in &loans {
                let _ = repo.save_loan(l);
            }
            for pl in &future_plans {
                let _ = repo.save_future_plan(pl);
            }

            let _ = fam_repo.replace_wallet_custodian_names(&scope, &custodian_names);
            if let Some(ref user) = current_user {
                if families_ok {
                    let _ = fam_repo.replace_families_for_user(user.id, &families);
                }
                if notifications_ok {
                    let _ = fam_repo.replace_notifications(user.id, &notifications);
                }
            }
            if let LedgerScope::Family { family_id } = scope {
                let _ = fam_repo.replace_family_members(family_id, &members);
                if join_requests_ok {
                    let _ = fam_repo.replace_join_requests(family_id, &family_join_requests);
                }
            }

            let q = SyncQueueRepository::new(&locked);
            pending_sync_count = q.pending_count().unwrap_or(0);
            if pending_sync_count == 0 {
                let wallet_ids: Vec<Uuid> = wallets.iter().map(|w| w.id).collect();
                let category_ids: Vec<Uuid> = if categories_ok {
                    categories.iter().map(|c| c.id).collect()
                } else {
                    repo.list_money_categories(&scope)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|c| c.id)
                        .collect()
                };
                let transaction_ids: Vec<Uuid> = transactions.iter().map(|t| t.id).collect();
                let oldest_fetched_tx = if transactions.len() >= 100 {
                    transactions.iter().map(|t| t.tx_date).min()
                } else {
                    None
                };
                let project_ids: Vec<Uuid> = projects.iter().map(|p| p.id).collect();
                let loan_ids: Vec<Uuid> = loans.iter().map(|l| l.id).collect();
                let plan_ids: Vec<Uuid> = future_plans.iter().map(|pl| pl.id).collect();
                let synced_ids = sync_reconcile::ScopeSyncedIds {
                    wallet_ids: &wallet_ids,
                    category_ids: &category_ids,
                    transaction_ids: &transaction_ids,
                    oldest_fetched_tx,
                    project_ids: &project_ids,
                    loan_ids: &loan_ids,
                    plan_ids: &plan_ids,
                };
                let _ = sync_reconcile::prune_scope_caches_not_in(&locked, &scope, &synced_ids);
            }
        }

        if let Some(ref db_arc) = db {
            let urls = crate::image_prefetch::collect_remote_avatar_urls(
                current_user.as_ref(),
                &members,
                &family_join_requests,
                &notifications,
            );
            if !urls.is_empty() {
                let db_prefetch = Arc::clone(db_arc);
                tokio::spawn(async move {
                    crate::image_prefetch::prefetch_urls_into_db(db_prefetch, urls).await;
                });
            }
        }

        Ok(ScopeSnapshot {
            scope,
            current_user,
            wallets,
            custodian_names,
            categories,
            transactions,
            projects,
            loans,
            future_plans,
            members,
            families,
            pending_invites,
            family_join_requests,
            my_join_requests,
            notifications,
            pending_sync_count,
        })
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone)]
pub struct ApiBridge {
    base_url: String,
}

#[cfg(target_arch = "wasm32")]
impl ApiBridge {
    pub fn new(_locale: Locale) -> Self {
        let (base_url, _) = resolve_api_urls();
        Self { base_url }
    }

    pub fn base_url(&self) -> String {
        self.base_url.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_api_urls_handles_https_production_origin() {
        assert_eq!(
            build_api_urls(Some(" https://familion-api.onrender.com/api/v1/ ")),
            (
                "https://familion-api.onrender.com".to_string(),
                "wss://familion-api.onrender.com/api/v1/ws".to_string()
            )
        );
    }

    #[test]
    fn build_api_urls_falls_back_to_local_loopback() {
        assert_eq!(
            build_api_urls(None),
            (
                "http://127.0.0.1:4433".to_string(),
                "ws://127.0.0.1:4433/api/v1/ws".to_string()
            )
        );
    }
}
