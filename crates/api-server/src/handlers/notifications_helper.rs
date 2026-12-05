use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use tracing::warn;
use umuryango_core_domain::RealtimeEvent;
use umuryango_i18n::Locale;
use uuid::Uuid;

use crate::error::ApiError;
use crate::state::AppState;

#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct ActorProfile {
    pub full_name: String,
    pub avatar_url: Option<String>,
}

impl Default for ActorProfile {
    fn default() -> Self {
        Self {
            full_name: "Family Member".to_string(),
            avatar_url: None,
        }
    }
}

pub(crate) async fn fetch_actor_profile_pool(db: &PgPool, user_id: Uuid) -> ActorProfile {
    sqlx::query_as::<_, ActorProfile>("SELECT full_name, avatar_url FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub(crate) async fn fetch_actor_profile_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> ActorProfile {
    sqlx::query_as::<_, ActorProfile>("SELECT full_name, avatar_url FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub(crate) async fn persist_user_notification_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    event: &RealtimeEvent,
    now: DateTime<Utc>,
    locale: Locale,
) -> Result<(), ApiError> {
    let event_json = serde_json::to_value(event)
        .map_err(|e| ApiError::internal(format!("Notification serialize error: {e}"), locale))?;

    sqlx::query(
        r#"
        INSERT INTO user_notifications (id, user_id, event_json, is_read, created_at)
        VALUES ($1, $2, $3, FALSE, $4)
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(event_json)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(|e| ApiError::database(e, locale))?;

    Ok(())
}

pub(crate) async fn persist_family_event_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    family_id: Uuid,
    event: &RealtimeEvent,
    exclude_user_id: Option<Uuid>,
    now: DateTime<Utc>,
    locale: Locale,
) -> Result<(), ApiError> {
    let member_ids: Vec<Uuid> = sqlx::query_scalar(
        r#"
        SELECT user_id
        FROM family_members
        WHERE family_id = $1
          AND is_active = TRUE
          AND ($2::uuid IS NULL OR user_id <> $2)
        "#,
    )
    .bind(family_id)
    .bind(exclude_user_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| ApiError::database(e, locale))?;

    if member_ids.is_empty() {
        return Ok(());
    }

    let event_json = serde_json::to_value(event)
        .map_err(|e| ApiError::internal(format!("Notification serialize error: {e}"), locale))?;
    let notif_ids: Vec<Uuid> = member_ids.iter().map(|_| Uuid::new_v4()).collect();

    sqlx::query(
        r#"
        INSERT INTO user_notifications (id, user_id, event_json, is_read, created_at)
        SELECT id, user_id, $3, FALSE, $4
        FROM UNNEST($1::uuid[], $2::uuid[]) AS t(id, user_id)
        "#,
    )
    .bind(&notif_ids)
    .bind(&member_ids)
    .bind(event_json)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(|e| ApiError::database(e, locale))?;

    Ok(())
}

async fn persist_family_event_best_effort(
    db: &PgPool,
    family_id: Uuid,
    event: &RealtimeEvent,
    exclude_user_id: Option<Uuid>,
) {
    let Ok(event_json) = serde_json::to_value(event) else {
        warn!("Failed to serialize family notification event");
        return;
    };
    let member_ids: Vec<Uuid> = match sqlx::query_scalar(
        r#"
        SELECT user_id
        FROM family_members
        WHERE family_id = $1
          AND is_active = TRUE
          AND ($2::uuid IS NULL OR user_id <> $2)
        "#,
    )
    .bind(family_id)
    .bind(exclude_user_id)
    .fetch_all(db)
    .await
    {
        Ok(ids) => ids,
        Err(err) => {
            warn!("Failed to query active family members for notification: {err}");
            return;
        }
    };

    if member_ids.is_empty() {
        return;
    }

    let notif_ids: Vec<Uuid> = member_ids.iter().map(|_| Uuid::new_v4()).collect();
    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO user_notifications (id, user_id, event_json, is_read, created_at)
        SELECT id, user_id, $3, FALSE, $4
        FROM UNNEST($1::uuid[], $2::uuid[]) AS t(id, user_id)
        "#,
    )
    .bind(&notif_ids)
    .bind(&member_ids)
    .bind(event_json)
    .bind(Utc::now())
    .execute(db)
    .await
    {
        warn!("Failed to persist family user_notifications rows: {err}");
    }
}

pub(crate) async fn notify_family_event(
    data: &AppState,
    family_id: Uuid,
    event: RealtimeEvent,
    exclude_user_id: Option<Uuid>,
) {
    persist_family_event_best_effort(&data.db, family_id, &event, exclude_user_id).await;
    data.family_hub.broadcast(family_id, event);
}

pub(crate) async fn notify_family_activity(
    data: &AppState,
    family_id: Uuid,
    actor_user_id: Uuid,
    activity_kind: &str,
    target_name: impl Into<String>,
    exclude_user_id: Option<Uuid>,
) {
    let actor = fetch_actor_profile_pool(&data.db, actor_user_id).await;
    let event = RealtimeEvent::FamilyActivity {
        family_id,
        activity_kind: activity_kind.to_string(),
        target_name: target_name.into(),
        actor_name: actor.full_name,
        actor_avatar_url: actor.avatar_url,
    };
    notify_family_event(data, family_id, event, exclude_user_id).await;
}

pub(crate) async fn persist_and_send_to_user(data: &AppState, user_id: Uuid, event: RealtimeEvent) {
    if let Ok(event_json) = serde_json::to_value(&event) {
        if let Err(err) = sqlx::query(
            r#"
            INSERT INTO user_notifications (id, user_id, event_json, is_read, created_at)
            VALUES ($1, $2, $3, FALSE, $4)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(event_json)
        .bind(Utc::now())
        .execute(&data.db)
        .await
        {
            warn!("Failed to persist targeted user notification: {err}");
        }
    }
    data.family_hub.send_to_user(user_id, event);
}
