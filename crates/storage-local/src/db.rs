use rusqlite::{Connection, Result};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct LocalDatabase {
    conn: Connection,
}

impl LocalDatabase {
    /// Opens an in-memory SQLite database (ideal for tests and temporary sessions).
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let _ = conn.busy_timeout(Duration::from_secs(5));
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    /// Opens or creates the SQLite database at the specified file path.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let conn = Connection::open(path)?;
        let _ = conn.busy_timeout(Duration::from_secs(5));
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    /// Opens or creates the default offline database (`umuryango_offline.db`).
    pub fn open_default() -> Result<Self> {
        let path = Self::default_db_path();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        Self::open(path)
    }

    /// Returns the standard path for the local SQLite database inside the OS
    /// application data directory (`%APPDATA%\familion-app.vercel.app\familion\data\umuryango_offline.db` on Windows).
    pub fn default_db_path() -> PathBuf {
        #[cfg(not(target_os = "android"))]
        if let Some(proj_dirs) =
            directories::ProjectDirs::from("app", "familion-app.vercel.app", "familion")
        {
            return proj_dirs.data_dir().join("umuryango_offline.db");
        }
        PathBuf::from("umuryango_offline.db")
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    pub fn set_config(&self, key: &str, value: &str) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO app_config (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            rusqlite::params![key, value, now],
        )?;
        Ok(())
    }

    pub fn get_config(&self, key: &str) -> Result<Option<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT value FROM app_config WHERE key = ?1")?;
        let mut rows = stmt.query(rusqlite::params![key])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    fn init_schema(&self) -> Result<()> {
        let has_old_theme = self
            .conn
            .prepare("SELECT crimson_deep FROM user_theme_prefs LIMIT 1")
            .is_ok();
        if has_old_theme {
            let _ = self.conn.execute("DROP TABLE user_theme_prefs", []);
        }

        self.conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            -- Cached Wallets (both Personal and Family Custody)
            CREATE TABLE IF NOT EXISTS wallets (
                id TEXT PRIMARY KEY,
                scope_type TEXT NOT NULL, -- 'personal' or 'family'
                family_id TEXT,
                user_id TEXT,
                channel TEXT NOT NULL, -- 'bank', 'momo', 'cash'
                name TEXT NOT NULL,
                account_number TEXT,
                currency TEXT NOT NULL DEFAULT 'RWF',
                balance TEXT NOT NULL DEFAULT '0',
                custodian_id TEXT,
                is_active INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_wallets_scope ON wallets(scope_type, family_id, user_id);

            -- Cached Custom Money Categories (Income & Expense)
            CREATE TABLE IF NOT EXISTS money_categories (
                id TEXT PRIMARY KEY,
                scope_type TEXT NOT NULL, -- 'personal' or 'family'
                family_id TEXT,
                user_id TEXT,
                kind TEXT NOT NULL, -- 'income' or 'expense'
                name TEXT NOT NULL,
                is_active INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_money_categories_scope
                ON money_categories(scope_type, family_id, user_id);

            -- Cached Transactions & Handovers
            CREATE TABLE IF NOT EXISTS transactions (
                id TEXT PRIMARY KEY,
                scope_type TEXT NOT NULL,
                family_id TEXT,
                user_id TEXT NOT NULL,
                source_wallet_id TEXT NOT NULL,
                destination_wallet_id TEXT,
                tx_type TEXT NOT NULL, -- 'income', 'expense', 'handover'
                amount TEXT NOT NULL,
                currency TEXT NOT NULL DEFAULT 'RWF',
                category TEXT NOT NULL,
                description TEXT,
                authorized_by TEXT NOT NULL,
                paid_to TEXT,
                receipt_url TEXT,
                tx_date TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_transactions_scope ON transactions(scope_type, family_id, user_id);
            CREATE INDEX IF NOT EXISTS idx_transactions_date ON transactions(tx_date DESC);

            -- Cached Projects, Events & Household Tasks (Personal and Family)
            CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                scope_type TEXT NOT NULL DEFAULT 'family',
                family_id TEXT,
                user_id TEXT NOT NULL DEFAULT '',
                name TEXT NOT NULL,
                description TEXT,
                item_kind TEXT NOT NULL DEFAULT 'savings',
                connect_to_savings INTEGER NOT NULL DEFAULT 1,
                linked_wallet_id TEXT,
                assigned_to TEXT,
                is_completed INTEGER NOT NULL DEFAULT 0,
                target_amount TEXT NOT NULL DEFAULT '0',
                allocated_amount TEXT NOT NULL DEFAULT '0',
                status TEXT NOT NULL DEFAULT 'planning',
                start_date TEXT,
                target_end_date TEXT,
                target_time TEXT,
                created_by TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            -- Cached Loans
            CREATE TABLE IF NOT EXISTS loans (
                id TEXT PRIMARY KEY,
                scope_type TEXT NOT NULL,
                family_id TEXT,
                user_id TEXT NOT NULL,
                counterparty_name TEXT NOT NULL,
                principal_amount TEXT NOT NULL,
                balance_remaining TEXT NOT NULL,
                interest_rate TEXT NOT NULL DEFAULT '0',
                due_date TEXT,
                direction TEXT NOT NULL, -- 'lent', 'borrowed'
                status TEXT NOT NULL DEFAULT 'active',
                notes TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_loans_scope ON loans(scope_type, family_id, user_id);

            -- Cached Future Plans
            CREATE TABLE IF NOT EXISTS future_plans (
                id TEXT PRIMARY KEY,
                scope_type TEXT NOT NULL,
                family_id TEXT,
                user_id TEXT NOT NULL,
                title TEXT NOT NULL,
                description TEXT,
                estimated_cost TEXT NOT NULL,
                target_date TEXT,
                is_achieved INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_plans_scope ON future_plans(scope_type, family_id, user_id);

            -- Local & Scheduled Recurring Income/Expense Rules
            CREATE TABLE IF NOT EXISTS recurring_rules (
                id TEXT PRIMARY KEY,
                scope_type TEXT NOT NULL,
                family_id TEXT,
                user_id TEXT,
                tx_type TEXT NOT NULL, -- 'income' or 'expense'
                title TEXT NOT NULL,
                amount TEXT NOT NULL,
                frequency TEXT NOT NULL, -- 'weekly', 'monthly', 'quarterly', 'yearly'
                next_due_date TEXT NOT NULL,
                wallet_id TEXT,
                category TEXT NOT NULL,
                recipient_member_id TEXT,
                recipient_name TEXT,
                recipient_wallet_id TEXT,
                recipient_wallet_name TEXT,
                is_active INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_recurring_rules_scope ON recurring_rules(scope_type, family_id, user_id);

            -- Recurring Payment Execution History (Early / On-Time / Late tracking)
            CREATE TABLE IF NOT EXISTS recurring_payments (
                id TEXT PRIMARY KEY,
                recurring_rule_id TEXT NOT NULL,
                scope_type TEXT NOT NULL,
                family_id TEXT,
                user_id TEXT,
                transaction_id TEXT,
                tx_type TEXT NOT NULL,
                amount TEXT NOT NULL,
                scheduled_due_date TEXT NOT NULL,
                paid_date TEXT NOT NULL,
                wallet_id TEXT,
                wallet_name TEXT,
                recipient_member_id TEXT,
                recipient_name TEXT,
                recipient_wallet_id TEXT,
                recipient_wallet_name TEXT,
                note TEXT,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_recurring_payments_rule
                ON recurring_payments(recurring_rule_id, paid_date DESC, created_at DESC);
            CREATE INDEX IF NOT EXISTS idx_recurring_payments_scope
                ON recurring_payments(scope_type, family_id, user_id);

            -- Cached Remote Avatars & Images (for seamless offline rendering)
            CREATE TABLE IF NOT EXISTS cached_images (
                url TEXT PRIMARY KEY,
                content_type TEXT,
                status INTEGER NOT NULL DEFAULT 200,
                body BLOB NOT NULL,
                updated_at TEXT NOT NULL
            );

            -- Cached Family Memberships, Members, Join Requests, Wallet Custodians & Notifications
            CREATE TABLE IF NOT EXISTS families_cache (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                payload TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_families_cache_user ON families_cache(user_id);

            CREATE TABLE IF NOT EXISTS family_members_cache (
                id TEXT PRIMARY KEY,
                family_id TEXT NOT NULL,
                user_id TEXT NOT NULL,
                payload TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_family_members_cache_family ON family_members_cache(family_id);

            CREATE TABLE IF NOT EXISTS family_join_requests_cache (
                id TEXT PRIMARY KEY,
                family_id TEXT NOT NULL,
                payload TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_join_requests_cache_family ON family_join_requests_cache(family_id);

            CREATE TABLE IF NOT EXISTS wallet_custodians_cache (
                wallet_id TEXT PRIMARY KEY,
                scope_type TEXT NOT NULL,
                family_id TEXT,
                user_id TEXT,
                custodian_name TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_wallet_custodians_scope ON wallet_custodians_cache(scope_type, family_id, user_id);

            CREATE TABLE IF NOT EXISTS notifications_cache (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                created_at TEXT NOT NULL,
                payload TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_notifications_cache_user ON notifications_cache(user_id, created_at DESC);

            -- User Theme Preferences (10-Color Red Primary Palette)
            CREATE TABLE IF NOT EXISTS user_theme_prefs (
                user_id TEXT PRIMARY KEY,
                theme_mode TEXT NOT NULL DEFAULT 'light',
                primary_color TEXT NOT NULL DEFAULT '#ba181b',
                primary_hover TEXT NOT NULL DEFAULT '#e5383b',
                primary_pressed TEXT NOT NULL DEFAULT '#a4161a',
                primary_deep TEXT NOT NULL DEFAULT '#660708',
                dark_canvas TEXT NOT NULL DEFAULT '#0b090a',
                dark_surface TEXT NOT NULL DEFAULT '#161a1d',
                text_muted TEXT NOT NULL DEFAULT '#b1a7a6',
                light_border TEXT NOT NULL DEFAULT '#d3d3d3',
                light_canvas TEXT NOT NULL DEFAULT '#f5f3f4',
                light_surface TEXT NOT NULL DEFAULT '#ffffff',
                updated_at TEXT NOT NULL
            );

            -- App Config Key-Value Store
            CREATE TABLE IF NOT EXISTS app_config (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            -- Auto-captured MoMo & Bank SMS Inbox
            CREATE TABLE IF NOT EXISTS sms_captures (
                fingerprint TEXT PRIMARY KEY,
                sender TEXT NOT NULL,
                provider TEXT NOT NULL,
                kind TEXT NOT NULL,
                transfer_to TEXT,
                amount TEXT NOT NULL,
                fee TEXT,
                counterparty TEXT,
                counterparty_code TEXT,
                reference TEXT,
                account_hint TEXT,
                category_hint TEXT,
                received_at TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                tx_id TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_sms_captures_status
                ON sms_captures(status, received_at DESC);

            -- Sync Queue for offline mutations
            CREATE TABLE IF NOT EXISTS sync_queue (
                id TEXT PRIMARY KEY,
                action TEXT NOT NULL,
                payload TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                error_message TEXT,
                retry_count INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_sync_queue_status ON sync_queue(status, created_at ASC);
            "#,
        )?;

        // Safe upgrade for existing local SQLite databases created prior to is_active on money_categories
        if self
            .conn
            .prepare("SELECT is_active FROM money_categories LIMIT 1")
            .is_err()
        {
            let _ = self.conn.execute(
                "ALTER TABLE money_categories ADD COLUMN is_active INTEGER NOT NULL DEFAULT 1",
                [],
            );
        }

        // Safe upgrade for existing local SQLite databases created prior to dual-scope planning board projects
        if self
            .conn
            .prepare("SELECT scope_type, item_kind FROM projects LIMIT 1")
            .is_err()
        {
            self.conn.execute_batch(
                r#"
                ALTER TABLE projects RENAME TO projects_old;
                CREATE TABLE projects (
                    id TEXT PRIMARY KEY,
                    scope_type TEXT NOT NULL DEFAULT 'family',
                    family_id TEXT,
                    user_id TEXT NOT NULL DEFAULT '',
                    name TEXT NOT NULL,
                    description TEXT,
                    item_kind TEXT NOT NULL DEFAULT 'savings',
                    connect_to_savings INTEGER NOT NULL DEFAULT 1,
                    linked_wallet_id TEXT,
                    assigned_to TEXT,
                    is_completed INTEGER NOT NULL DEFAULT 0,
                    target_amount TEXT NOT NULL DEFAULT '0',
                    allocated_amount TEXT NOT NULL DEFAULT '0',
                    status TEXT NOT NULL DEFAULT 'planning',
                    start_date TEXT,
                    target_end_date TEXT,
                    target_time TEXT,
                    created_by TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                INSERT INTO projects (
                    id, scope_type, family_id, user_id, name, description,
                    item_kind, connect_to_savings, linked_wallet_id, assigned_to, is_completed,
                    target_amount, allocated_amount, status, start_date, target_end_date,
                    created_by, created_at, updated_at
                )
                SELECT
                    id, 'family', family_id, created_by, name, description,
                    'savings', 1, NULL, NULL,
                    CASE WHEN status = 'completed' THEN 1 ELSE 0 END,
                    target_amount, allocated_amount, status, start_date, target_end_date,
                    created_by, created_at, updated_at
                FROM projects_old;
                DROP TABLE projects_old;
                "#,
            )?;
        }

        // Safe upgrade for local SQLite databases created prior to target_time on projects
        if self
            .conn
            .prepare("SELECT target_time FROM projects LIMIT 1")
            .is_err()
        {
            let _ = self
                .conn
                .execute("ALTER TABLE projects ADD COLUMN target_time TEXT", []);
        }

        // Safe upgrade for existing local SQLite databases created prior to recipient metadata on recurring_rules
        for col in [
            "recipient_member_id",
            "recipient_name",
            "recipient_wallet_id",
            "recipient_wallet_name",
        ] {
            let check_sql = format!("SELECT {col} FROM recurring_rules LIMIT 1");
            if self.conn.prepare(&check_sql).is_err() {
                let alter_sql = format!("ALTER TABLE recurring_rules ADD COLUMN {col} TEXT");
                let _ = self.conn.execute(&alter_sql, []);
            }
        }

        // Create scope index only after legacy projects upgrades have ensured `scope_type` & `user_id` exist.
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_projects_scope ON projects(scope_type, family_id, user_id)",
            [],
        )?;

        Ok(())
    }
}
