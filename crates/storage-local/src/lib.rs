pub mod cache_repo;
pub mod db;
pub mod project_repo;
pub mod recurring_repo;
pub mod sync_queue;
pub mod sync_worker;

pub use cache_repo::{CacheRepository, UserThemePrefs};
pub use db::LocalDatabase;
pub use project_repo::ProjectRepository;
pub use recurring_repo::RecurringRepository;
pub use sync_queue::{QueuedMutation, SyncMutation, SyncQueueRepository, SyncStatus};
pub use sync_worker::{SyncWorker, SyncWorkerHandle};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, Utc};
    use rust_decimal::Decimal;
    use umuryango_core_domain::models::{
        CategoryKind, FuturePlan, Loan, LoanDirection, LoanStatus, MoneyCategory, Project,
        ProjectItemKind, ProjectStatus, Transaction, TransactionType, Wallet, WalletChannel,
    };
    use umuryango_core_domain::scope::LedgerScope;
    use uuid::Uuid;

    #[test]
    fn test_local_db_schema_initialization() {
        let db = LocalDatabase::open_in_memory().expect("failed to open in-memory db");
        let repo = CacheRepository::new(&db);
        let user_id = Uuid::new_v4();
        let scope = LedgerScope::Personal { user_id };

        let wallets = repo.list_wallets(&scope).expect("list wallets failed");
        assert_eq!(wallets.len(), 0);
    }

    #[test]
    fn test_money_categories_persistence_and_sync_queue() {
        let db = LocalDatabase::open_in_memory().expect("failed to open db");
        let repo = CacheRepository::new(&db);
        let queue = SyncQueueRepository::new(&db);

        let family_id = Uuid::new_v4();
        let scope = LedgerScope::Family { family_id };
        let creator_id = Uuid::new_v4();
        let income_cat = MoneyCategory {
            id: Uuid::new_v4(),
            scope,
            kind: CategoryKind::Income,
            name: "Coffee Harvest".to_string(),
            created_by: Some(creator_id),
            is_active: true,
            created_at: Utc::now(),
        };
        let expense_cat = MoneyCategory {
            id: Uuid::new_v4(),
            scope,
            kind: CategoryKind::Expense,
            name: "School Fees".to_string(),
            created_by: Some(creator_id),
            is_active: false,
            created_at: Utc::now(),
        };

        repo.upsert_money_category(&income_cat)
            .expect("upsert income category");
        repo.upsert_money_category(&expense_cat)
            .expect("upsert expense category");

        let loaded = repo
            .list_money_categories(&scope)
            .expect("list money categories");
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].name, "Coffee Harvest");
        assert_eq!(loaded[0].kind, CategoryKind::Income);
        assert_eq!(loaded[1].name, "School Fees");
        assert_eq!(loaded[1].kind, CategoryKind::Expense);

        let qid = queue
            .enqueue(&SyncMutation::CreateCategory {
                idempotency_key: expense_cat.id,
                scope: "family".to_string(),
                family_id: Some(family_id),
                kind: CategoryKind::Expense,
                name: "School Fees".to_string(),
            })
            .expect("enqueue create_category");
        let item = queue.get(qid).expect("get queued").expect("exists");
        assert_eq!(item.action, "create_category");
    }

    #[test]
    fn test_offline_wallet_and_transaction_cache() {
        let db = LocalDatabase::open_in_memory().expect("failed to open db");
        let repo = CacheRepository::new(&db);

        let family_id = Uuid::new_v4();
        let scope = LedgerScope::Family { family_id };
        let wallet_id = Uuid::new_v4();
        let custodian_id = Uuid::new_v4();

        let wallet = Wallet {
            id: wallet_id,
            scope,
            channel: WalletChannel::MobileMoney,
            name: "Family MoMo".to_string(),
            account_number: Some("0788123456".to_string()),
            currency: "RWF".to_string(),
            balance: Decimal::new(250000, 0),
            custodian_id: Some(custodian_id),
            is_active: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        repo.upsert_wallet(&wallet).expect("upsert wallet failed");
        let fetched = repo
            .get_wallet(wallet_id)
            .expect("get wallet failed")
            .expect("wallet should exist");
        assert_eq!(fetched.name, "Family MoMo");
        assert_eq!(fetched.balance, Decimal::new(250000, 0));

        let tx = Transaction {
            id: Uuid::new_v4(),
            scope,
            source_wallet_id: wallet_id,
            destination_wallet_id: None,
            tx_type: TransactionType::Income,
            amount: Decimal::new(50000, 0),
            currency: "RWF".to_string(),
            category: "Salary".to_string(),
            description: Some("Monthly Contribution".to_string()),
            authorized_by: custodian_id,
            paid_to: None,
            tx_date: Utc::now(),
            created_at: Utc::now(),
        };

        repo.save_transaction(&tx).expect("save transaction failed");
        let txs = repo
            .list_transactions(&scope, 10)
            .expect("list transactions failed");
        assert_eq!(txs.len(), 1);
        assert_eq!(txs[0].category, "Salary");
    }

    #[test]
    fn test_projects_loans_and_future_plans_cache() {
        let db = LocalDatabase::open_in_memory().expect("failed to open db");
        let repo = CacheRepository::new(&db);
        let project_repo = ProjectRepository::new(&db);

        let family_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let family_scope = LedgerScope::Family { family_id };
        let personal_scope = LedgerScope::Personal { user_id };

        let project = Project {
            id: Uuid::new_v4(),
            scope: family_scope,
            name: "Solar Installation".to_string(),
            description: Some("Solar panels for roof".to_string()),
            item_kind: ProjectItemKind::Savings,
            connect_to_savings: true,
            linked_wallet_id: Some(Uuid::new_v4()),
            assigned_to: Some(user_id),
            is_completed: false,
            target_amount: Decimal::new(1200000, 0),
            allocated_amount: Decimal::new(300000, 0),
            status: ProjectStatus::InProgress,
            start_date: Some(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()),
            target_end_date: Some(NaiveDate::from_ymd_opt(2026, 6, 30).unwrap()),
            target_time: None,
            created_by: user_id,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        project_repo
            .save_project(&project)
            .expect("save project failed");
        let projects = project_repo
            .list_projects(&family_scope)
            .expect("list projects failed");
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].name, "Solar Installation");
        assert_eq!(projects[0].item_kind, ProjectItemKind::Savings);

        let task = Project {
            id: Uuid::new_v4(),
            scope: personal_scope,
            name: "Clean the house & compound".to_string(),
            description: None,
            item_kind: ProjectItemKind::Task,
            connect_to_savings: false,
            linked_wallet_id: None,
            assigned_to: None,
            is_completed: false,
            target_amount: Decimal::ZERO,
            allocated_amount: Decimal::ZERO,
            status: ProjectStatus::Planning,
            start_date: None,
            target_end_date: Some(NaiveDate::from_ymd_opt(2026, 12, 11).unwrap()),
            target_time: Some("14:30".to_string()),
            created_by: user_id,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        project_repo
            .save_project(&task)
            .expect("save personal task failed");
        project_repo
            .set_project_completed(task.id, true)
            .expect("toggle personal task");
        let personal_projects = project_repo
            .list_projects(&personal_scope)
            .expect("list personal projects");
        assert_eq!(personal_projects.len(), 1);
        assert!(personal_projects[0].is_completed);
        assert_eq!(personal_projects[0].item_kind, ProjectItemKind::Task);
        assert_eq!(personal_projects[0].target_time.as_deref(), Some("14:30"));

        let loan = Loan {
            id: Uuid::new_v4(),
            scope: family_scope,
            counterparty_name: "Tontine Ibina".to_string(),
            direction: LoanDirection::Borrowed,
            principal_amount: Decimal::new(500000, 0),
            balance_remaining: Decimal::new(200000, 0),
            interest_rate: Decimal::new(5, 0),
            status: LoanStatus::Active,
            due_date: Some(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()),
            notes: Some("Monthly repayment 50k".to_string()),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        repo.save_loan(&loan).expect("save loan failed");
        let loans = repo.list_loans(&family_scope).expect("list loans failed");
        assert_eq!(loans.len(), 1);
        assert_eq!(loans[0].balance_remaining, Decimal::new(200000, 0));

        let plan = FuturePlan {
            id: Uuid::new_v4(),
            scope: family_scope,
            title: "Family Trip to Rubavu".to_string(),
            description: Some("Weekend getaway".to_string()),
            estimated_cost: Decimal::new(350000, 0),
            target_date: Some(NaiveDate::from_ymd_opt(2026, 8, 15).unwrap()),
            is_achieved: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        repo.save_future_plan(&plan).expect("save plan failed");
        let plans = repo
            .list_future_plans(&family_scope)
            .expect("list plans failed");
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].title, "Family Trip to Rubavu");
    }

    #[test]
    fn test_sync_queue_lifecycle() {
        let db = LocalDatabase::open_in_memory().expect("failed to open db");
        let queue = SyncQueueRepository::new(&db);

        let mutation = SyncMutation::CreateTransaction {
            idempotency_key: Uuid::new_v4(),
            scope: "personal".to_string(),
            family_id: None,
            source_wallet_id: Uuid::new_v4(),
            destination_wallet_id: None,
            tx_type: TransactionType::Expense,
            amount: Decimal::new(12500, 0),
            category: "Groceries".to_string(),
            description: Some("Kimironko market".to_string()),
            paid_to: Some("Vendor".to_string()),
            receipt_url: None,
            tx_date: Some(Utc::now()),
            authorized_by: None,
        };

        let queue_id = queue.enqueue(&mutation).expect("enqueue failed");
        assert_eq!(queue.pending_count().unwrap(), 1);
        assert_eq!(queue.sync_status(true).unwrap(), SyncStatus::PendingSync(1));

        let pending = queue.list_pending(10).expect("list pending failed");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].action, "create_transaction");

        queue.mark_in_flight(queue_id).expect("mark in flight");
        queue.mark_synced(queue_id).expect("mark synced");
        assert_eq!(queue.pending_count().unwrap(), 0);
        assert_eq!(queue.sync_status(true).unwrap(), SyncStatus::Synced);
    }

    #[test]
    fn test_user_theme_preferences_persistence() {
        let db = LocalDatabase::open_in_memory().expect("failed to open db");
        let repo = CacheRepository::new(&db);
        let user_id = Uuid::new_v4();

        let prefs = UserThemePrefs {
            theme_mode: "dark".to_string(),
            primary: "#ba181b".to_string(),
            primary_hover: "#e5383b".to_string(),
            primary_pressed: "#a4161a".to_string(),
            primary_deep: "#660708".to_string(),
            dark_canvas: "#0b090a".to_string(),
            dark_surface: "#161a1d".to_string(),
            text_muted: "#b1a7a6".to_string(),
            light_border: "#d3d3d3".to_string(),
            light_canvas: "#f5f3f4".to_string(),
            light_surface: "#ffffff".to_string(),
        };

        repo.save_theme_prefs(user_id, &prefs)
            .expect("save prefs failed");
        let loaded = repo
            .get_theme_prefs(user_id)
            .expect("get prefs failed")
            .expect("prefs should exist");

        assert_eq!(loaded.theme_mode, "dark");
        assert_eq!(loaded.primary, "#ba181b");
        assert_eq!(loaded.dark_canvas, "#0b090a");
    }

    #[test]
    fn test_legacy_projects_table_upgrade_preserves_app_config_and_creates_scope_index() {
        let temp_path =
            std::env::temp_dir().join(format!("umuryango_legacy_upgrade_{}.db", Uuid::new_v4()));

        // Seed a legacy SQLite DB whose `projects` table predates `scope_type`, `item_kind`, and `target_time`
        {
            let conn = rusqlite::Connection::open(&temp_path).expect("open legacy sqlite");
            conn.execute_batch(
                r#"
                CREATE TABLE projects (
                    id TEXT PRIMARY KEY,
                    family_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    description TEXT,
                    target_amount TEXT NOT NULL,
                    allocated_amount TEXT NOT NULL DEFAULT '0',
                    status TEXT NOT NULL DEFAULT 'planning',
                    start_date TEXT,
                    target_end_date TEXT,
                    created_by TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                CREATE INDEX idx_projects_family ON projects(family_id);
                CREATE TABLE app_config (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                "#,
            )
            .expect("seed legacy schema");

            let pid = Uuid::new_v4().to_string();
            let fid = Uuid::new_v4().to_string();
            let uid = Uuid::new_v4().to_string();
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "INSERT INTO projects (id, family_id, name, target_amount, allocated_amount, status, created_by, created_at, updated_at)
                 VALUES (?1, ?2, 'Roof Repair', '500000', '100000', 'planning', ?3, ?4, ?4)",
                rusqlite::params![pid, fid, uid, now],
            )
            .expect("insert legacy project");
            conn.execute(
                "INSERT INTO app_config (key, value, updated_at) VALUES ('session.token', 'jwt-legacy', ?1), ('nav.current_screen', 'plans', ?1)",
                rusqlite::params![now],
            )
            .expect("insert app_config");
        }

        let db = LocalDatabase::open(&temp_path).expect("upgrade legacy db without error");
        assert_eq!(
            db.get_config("session.token").unwrap().as_deref(),
            Some("jwt-legacy")
        );
        assert_eq!(
            db.get_config("nav.current_screen").unwrap().as_deref(),
            Some("plans")
        );

        let scope_index_exists: i64 = db
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = 'idx_projects_scope'",
                [],
                |row| row.get(0),
            )
            .expect("query idx_projects_scope");
        assert_eq!(scope_index_exists, 1);

        let (scope_type, item_kind): (String, String) = db
            .conn()
            .query_row(
                "SELECT scope_type, item_kind FROM projects WHERE name = 'Roof Repair'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("query migrated project");
        assert_eq!(scope_type, "family");
        assert_eq!(item_kind, "savings");

        let _ = std::fs::remove_file(&temp_path);
        let _ = std::fs::remove_file(format!("{}-wal", temp_path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", temp_path.display()));
    }
}
