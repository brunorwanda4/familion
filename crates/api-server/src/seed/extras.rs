use chrono::{DateTime, Duration, Utc};
use rust_decimal::Decimal;
use sqlx::{Postgres, Transaction};
use umuryango_core_domain::RealtimeEvent;
use umuryango_core_domain::birthdays::BirthdayReminderStage;
use uuid::Uuid;

use crate::handlers::releases::models::{
    compute_ota_bundle_hash, default_validation_rules, embedded_defaults, sha256_hex,
};

use super::users_families::{DemoBirthdayInfo, DemoUserSpec};
use super::wallets_categories::WALLET_F1_MOMO;
use super::{
    FAMILY_ABAHIRE, FAMILY_AMAHORO, KIND_BDAY_DISPATCH, KIND_DEVICE, KIND_NOTIF, KIND_OTA,
    KIND_RELEASE, SHARE_TOKEN_HUY2_RW, SHARE_TOKEN_KGL1_EN, SHARE_TOKEN_KGL1_RW, SeedError,
    USER_BOSCO, USER_CLARISSE, USER_DIANE, USER_ERIC, USER_PATRICK, ZERO_TOKEN_HUY2,
    ZERO_TOKEN_KGL1, demo_id,
};

#[derive(Debug, Default)]
pub(crate) struct ExtrasSeedCounts {
    pub user_notifications: usize,
    pub birthday_dispatches: usize,
    pub user_devices: usize,
    pub report_share_links: usize,
    pub zero_login_reports: usize,
    pub app_releases: usize,
    pub ota_bundles: usize,
}

pub(crate) fn build_demo_notifications(
    now: DateTime<Utc>,
    users: &[DemoUserSpec],
    birthday: &DemoBirthdayInfo,
) -> Vec<(Uuid, Uuid, RealtimeEvent, bool, i64)> {
    let avatar_for = |uid: Uuid| -> Option<String> {
        users
            .iter()
            .find(|u| u.id == uid)
            .and_then(|u| u.avatar_url.clone())
    };
    let bday_event = |uid: Uuid, seq: u128| {
        (
            demo_id(KIND_NOTIF, seq),
            uid,
            RealtimeEvent::BirthdayReminder {
                family_id: FAMILY_ABAHIRE,
                member_user_id: birthday.celebrant_user_id,
                member_name: birthday.celebrant_name.to_string(),
                member_avatar_url: avatar_for(birthday.celebrant_user_id),
                birthday_date: birthday.next_birthday,
                stage: birthday.stage,
                turning_age: Some(birthday.turning_age),
            },
            false,
            18,
        )
    };

    vec![
        (
            demo_id(KIND_NOTIF, 1),
            USER_BOSCO,
            RealtimeEvent::FamilyJoinRequested {
                family_id: FAMILY_ABAHIRE,
                family_name: "Umuryango w'Abahire (Kigali)".to_string(),
                requester_name: "Patrick Mugisha".to_string(),
                requester_avatar_url: avatar_for(USER_PATRICK),
                relationship_role: Some("brother".to_string()),
            },
            false,
            14,
        ),
        bday_event(USER_BOSCO, 2),
        bday_event(USER_ERIC, 3),
        bday_event(USER_CLARISSE, 4),
        (
            demo_id(KIND_NOTIF, 5),
            USER_BOSCO,
            RealtimeEvent::IncomeAdded {
                family_id: FAMILY_ABAHIRE,
                wallet_id: WALLET_F1_MOMO,
                wallet_name: "MTN MoMo (Mama Diane)".to_string(),
                amount: Decimal::new(145_000, 0),
                currency: "RWF".to_string(),
                added_by_name: "Diane Mukamana".to_string(),
                added_by_avatar_url: avatar_for(USER_DIANE),
                source_description: "Poultry egg sales week 1".to_string(),
                new_wallet_balance: Decimal::new(590_000, 0),
                occurred_at: now - Duration::days(1),
            },
            false,
            24,
        ),
        (
            demo_id(KIND_NOTIF, 6),
            USER_DIANE,
            RealtimeEvent::HandoverCompleted {
                family_id: FAMILY_ABAHIRE,
                from_wallet_name: "Diaspora Transfer Escrow".to_string(),
                to_wallet_name: "MTN MoMo (Mama Diane)".to_string(),
                amount: Decimal::new(320_000, 0),
                currency: "RWF".to_string(),
                initiated_by_name: "Eric Niyonzima".to_string(),
                initiated_by_avatar_url: avatar_for(USER_ERIC),
                occurred_at: now - Duration::days(23),
            },
            true,
            550,
        ),
        (
            demo_id(KIND_NOTIF, 7),
            USER_BOSCO,
            RealtimeEvent::ExpenseLogged {
                family_id: FAMILY_ABAHIRE,
                wallet_id: WALLET_F1_MOMO,
                wallet_name: "MTN MoMo (Mama Diane)".to_string(),
                amount: Decimal::new(95_000, 0),
                currency: "RWF".to_string(),
                logged_by_name: "Clarisse Uwase".to_string(),
                logged_by_avatar_url: avatar_for(USER_CLARISSE),
                category: "Family Events".to_string(),
                new_wallet_balance: Decimal::new(445_000, 0),
                occurred_at: now - Duration::days(2),
            },
            true,
            48,
        ),
        (
            demo_id(KIND_NOTIF, 8),
            USER_ERIC,
            RealtimeEvent::FamilyActivity {
                family_id: FAMILY_ABAHIRE,
                activity_kind: "project_allocated".to_string(),
                target_name: "Kigali Roof Renovation".to_string(),
                actor_name: "Jean Bosco Habimana".to_string(),
                actor_avatar_url: avatar_for(USER_BOSCO),
            },
            true,
            72,
        ),
        (
            demo_id(KIND_NOTIF, 9),
            USER_CLARISSE,
            RealtimeEvent::FamilyJoinApproved {
                family_id: FAMILY_ABAHIRE,
                family_name: "Umuryango w'Abahire (Kigali)".to_string(),
                actor_name: "Jean Bosco Habimana".to_string(),
                actor_avatar_url: avatar_for(USER_BOSCO),
            },
            true,
            1500,
        ),
        (
            demo_id(KIND_NOTIF, 10),
            USER_BOSCO,
            RealtimeEvent::AppUpdateAvailable {
                version: "0.1.1".to_string(),
                platform: "windows".to_string(),
                is_mandatory: false,
            },
            true,
            120,
        ),
    ]
}

pub(crate) async fn seed_extras(
    tx: &mut Transaction<'_, Postgres>,
    now: DateTime<Utc>,
    users: &[DemoUserSpec],
    birthday: &DemoBirthdayInfo,
) -> Result<ExtrasSeedCounts, SeedError> {
    let mut counts = ExtrasSeedCounts::default();

    for (id, user_id, event, is_read, hours_ago) in build_demo_notifications(now, users, birthday) {
        let event_json = serde_json::to_value(&event)?;
        sqlx::query(
            r#"
            INSERT INTO user_notifications (id, user_id, event_json, is_read, created_at)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (id) DO UPDATE SET
                user_id = EXCLUDED.user_id,
                event_json = EXCLUDED.event_json,
                is_read = EXCLUDED.is_read
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(event_json)
        .bind(is_read)
        .bind(now - Duration::hours(hours_ago))
        .execute(&mut **tx)
        .await?;
        counts.user_notifications += 1;
    }

    for (seq, stage, days_ago) in [
        (1u128, BirthdayReminderStage::TwoWeeks, 10i64),
        (2u128, birthday.stage, 1i64),
    ] {
        sqlx::query(
            r#"
            INSERT INTO birthday_notification_dispatches (
                id, family_id, celebrant_user_id, target_year, stage, dispatched_at
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (family_id, celebrant_user_id, target_year, stage) DO UPDATE SET
                dispatched_at = EXCLUDED.dispatched_at
            "#,
        )
        .bind(demo_id(KIND_BDAY_DISPATCH, seq))
        .bind(FAMILY_ABAHIRE)
        .bind(birthday.celebrant_user_id)
        .bind(birthday.target_year)
        .bind(stage.as_str())
        .bind(now - Duration::days(days_ago))
        .execute(&mut **tx)
        .await?;
        counts.birthday_dispatches += 1;
    }

    let devices = [
        (
            1u128,
            USER_BOSCO,
            "demo-win-bosco-thinkpad-x1",
            "Bosco ThinkPad X1",
            "windows",
            "0.1.1",
            0i64,
            None,
        ),
        (
            2,
            USER_BOSCO,
            "demo-android-bosco-camon30",
            "Tecno Camon 30",
            "android",
            "0.1.1",
            1,
            None,
        ),
        (
            3,
            USER_BOSCO,
            "demo-android-bosco-old-a32",
            "Galaxy A32 (Retired)",
            "android",
            "0.1.0",
            45,
            Some(now - Duration::days(40)),
        ),
        (
            4,
            USER_DIANE,
            "demo-android-diane-a54",
            "Samsung Galaxy A54",
            "android",
            "0.1.1",
            0,
            None,
        ),
        (
            5,
            USER_ERIC,
            "demo-web-eric-chrome",
            "Chrome Desktop WASM",
            "web",
            "0.1.1",
            2,
            None,
        ),
    ];
    for (seq, user_id, fingerprint, name, platform, version, seen_days_ago, revoked_at) in devices {
        sqlx::query(
            r#"
            INSERT INTO user_devices (
                id, user_id, device_fingerprint, device_name, platform,
                app_version, last_seen_at, created_at, revoked_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            ON CONFLICT (user_id, device_fingerprint) DO UPDATE SET
                device_name = EXCLUDED.device_name,
                platform = EXCLUDED.platform,
                app_version = EXCLUDED.app_version,
                last_seen_at = EXCLUDED.last_seen_at,
                revoked_at = EXCLUDED.revoked_at
            "#,
        )
        .bind(demo_id(KIND_DEVICE, seq))
        .bind(user_id)
        .bind(fingerprint)
        .bind(name)
        .bind(platform)
        .bind(version)
        .bind(now - Duration::days(seen_days_ago))
        .bind(now - Duration::days(60))
        .bind(revoked_at)
        .execute(&mut **tx)
        .await?;
        counts.user_devices += 1;
    }

    for (token, family_id, created_by, locale) in [
        (SHARE_TOKEN_KGL1_RW, FAMILY_ABAHIRE, USER_BOSCO, "rw"),
        (SHARE_TOKEN_KGL1_EN, FAMILY_ABAHIRE, USER_BOSCO, "en"),
        (SHARE_TOKEN_HUY2_RW, FAMILY_AMAHORO, USER_ERIC, "rw"),
    ] {
        sqlx::query(
            r#"
            INSERT INTO report_share_links (
                share_token, family_id, created_by, locale, expires_at, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (share_token) DO UPDATE SET
                family_id = EXCLUDED.family_id,
                created_by = EXCLUDED.created_by,
                locale = EXCLUDED.locale,
                expires_at = EXCLUDED.expires_at
            "#,
        )
        .bind(token)
        .bind(family_id)
        .bind(created_by)
        .bind(locale)
        .bind(now + Duration::days(365))
        .bind(now - Duration::days(2))
        .execute(&mut **tx)
        .await?;
        counts.report_share_links += 1;
    }

    for (token, family_id, created_by, title, max_views, view_count) in [
        (
            ZERO_TOKEN_KGL1,
            FAMILY_ABAHIRE,
            USER_BOSCO,
            "Raporo y'Umuryango w'Abahire (Kigali)",
            Some(100i32),
            4i32,
        ),
        (
            ZERO_TOKEN_HUY2,
            FAMILY_AMAHORO,
            USER_ERIC,
            "Urugo rw'Amahoro Monthly Summary",
            None::<i32>,
            2i32,
        ),
    ] {
        sqlx::query(
            r#"
            INSERT INTO zero_login_reports (
                token, family_id, created_by, title, expires_at,
                max_views, view_count, is_active, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, TRUE, $8)
            ON CONFLICT (token) DO UPDATE SET
                family_id = EXCLUDED.family_id,
                created_by = EXCLUDED.created_by,
                title = EXCLUDED.title,
                expires_at = EXCLUDED.expires_at,
                max_views = EXCLUDED.max_views,
                view_count = EXCLUDED.view_count,
                is_active = TRUE
            "#,
        )
        .bind(token)
        .bind(family_id)
        .bind(created_by)
        .bind(title)
        .bind(now + Duration::days(365))
        .bind(max_views)
        .bind(view_count)
        .bind(now - Duration::days(2))
        .execute(&mut **tx)
        .await?;
        counts.zero_login_reports += 1;
    }

    let releases = [
        (
            demo_id(KIND_RELEASE, 1),
            "windows",
            "0.1.1",
            1i32,
            sha256_hex(b"familion-windows-0.1.1-demo-artifact"),
            "http://localhost:4433/releases/artifacts/familion-windows-0.1.1.zip",
            "Initial Windows desktop release with offline SQLite sync and custody reports.",
            "Porogaramu ya Windows ikora nta murandasi kandi igatanga raporo z'umuryango.",
        ),
        (
            demo_id(KIND_RELEASE, 2),
            "android",
            "0.1.1",
            1i32,
            sha256_hex(b"familion-android-0.1.1-demo-artifact"),
            "http://localhost:4433/releases/artifacts/familion-android-0.1.1.apk",
            "Android mobile release with MoMo custody handover alerts and bilingual UI.",
            "Porogaramu ya Android ifite impuruza z'ihererekanya ry'amafaranga mu Kinyarwanda.",
        ),
    ];
    for (id, platform, version_name, build_number, sha256, download_url, notes_en, notes_rw) in
        releases
    {
        sqlx::query(
            r#"
            INSERT INTO app_releases (
                id, version, platform, download_url, sha256_checksum,
                release_notes_en, release_notes_rw, is_mandatory, published_at,
                version_name, build_number, sha256, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, FALSE, $8, $2, $9, $5, $8)
            ON CONFLICT (id) DO UPDATE SET
                version = EXCLUDED.version,
                platform = EXCLUDED.platform,
                download_url = EXCLUDED.download_url,
                sha256_checksum = EXCLUDED.sha256_checksum,
                release_notes_en = EXCLUDED.release_notes_en,
                release_notes_rw = EXCLUDED.release_notes_rw,
                version_name = EXCLUDED.version_name,
                build_number = EXCLUDED.build_number,
                sha256 = EXCLUDED.sha256
            "#,
        )
        .bind(id)
        .bind(version_name)
        .bind(platform)
        .bind(download_url)
        .bind(&sha256)
        .bind(notes_en)
        .bind(notes_rw)
        .bind(now - Duration::days(3))
        .bind(build_number)
        .execute(&mut **tx)
        .await?;
        counts.app_releases += 1;
    }

    let (en_full, rw_full) = embedded_defaults();
    let validation_rules = default_validation_rules();
    let feature_flags = serde_json::json!({
        "enable_birthday_reminders": true,
        "enable_mothers_report_share": true,
        "enable_custody_handovers": true
    });
    let bundle_hash =
        compute_ota_bundle_hash(&en_full, &rw_full, &validation_rules, &feature_flags);

    sqlx::query(
        r#"
        INSERT INTO ota_bundles (
            id, bundle_version, translations_en_json, translations_rw_json,
            feature_flags_json, updated_at, bundle_hash, validation_rules_json
        )
        VALUES ($1, 1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (bundle_version) DO UPDATE SET
            translations_en_json = EXCLUDED.translations_en_json,
            translations_rw_json = EXCLUDED.translations_rw_json,
            feature_flags_json = EXCLUDED.feature_flags_json,
            updated_at = EXCLUDED.updated_at,
            bundle_hash = EXCLUDED.bundle_hash,
            validation_rules_json = EXCLUDED.validation_rules_json
        "#,
    )
    .bind(demo_id(KIND_OTA, 1))
    .bind(serde_json::json!({}))
    .bind(serde_json::json!({}))
    .bind(feature_flags)
    .bind(now)
    .bind(bundle_hash)
    .bind(validation_rules)
    .execute(&mut **tx)
    .await?;
    counts.ota_bundles += 1;

    Ok(counts)
}
