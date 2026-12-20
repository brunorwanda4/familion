use actix_web::{HttpResponse, web};
use chrono::{DateTime, Utc};
use serde::Serialize;
use umuryango_core_domain::RealtimeEvent;
use umuryango_core_domain::models::{
    Family, FamilyJoinRequestView, FamilyRole, UserNotificationView,
};
use umuryango_i18n::Locale;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::birthday_notifications::sync_birthday_notifications_for_user;
use crate::error::{ApiError, LocalizedErrorResponse};
use crate::handlers::auth::normalize_phone;
use crate::handlers::families::{JoinFamilyResponse, TargetFamilyRow};
use crate::handlers::notifications_helper::{
    fetch_actor_profile_pool, fetch_actor_profile_tx, persist_family_event_in_tx,
    persist_user_notification_in_tx,
};
use crate::middleware::{AuthenticatedUser, require_family_membership, require_role};
use crate::services::push::PushTrigger;
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
pub struct JoinRequestActionResponse {
    pub status: String,
    pub request_id: Uuid,
}

fn parse_family_role(raw: &str) -> FamilyRole {
    match raw.to_lowercase().as_str() {
        "head" => FamilyRole::Head,
        "custodian" | "treasurer" => FamilyRole::Custodian,
        _ => FamilyRole::Member,
    }
}

/// Handle entering a 4-character family invite code:
/// returns immediate "joined" if already an active member, otherwise creates/reopens a PENDING join request.
pub(crate) async fn handle_invite_code_join(
    data: &AppState,
    user: &AuthenticatedUser,
    family: TargetFamilyRow,
    relationship_role: Option<&'static str>,
) -> Result<HttpResponse, ApiError> {
    let full_family = Family {
        id: family.id,
        name: family.name.clone(),
        description: family.description.clone(),
        currency: family.currency.clone(),
        invite_code: family.invite_code.clone(),
        created_by: family.created_by,
        created_at: family.created_at,
        updated_at: family.updated_at,
    };

    let existing_role = sqlx::query_scalar::<_, String>(
        r#"
        SELECT role::TEXT
        FROM family_members
        WHERE family_id = $1 AND user_id = $2 AND is_active = TRUE
        "#,
    )
    .bind(family.id)
    .bind(user.user_id)
    .fetch_optional(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    if let Some(role_str) = existing_role {
        return Ok(HttpResponse::Ok().json(JoinFamilyResponse {
            status: "joined".to_string(),
            family_id: family.id,
            family_name: family.name,
            role: parse_family_role(&role_str),
            family: full_family,
        }));
    }

    let now = Utc::now();
    let mut tx = data
        .db
        .begin()
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;

    let request_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO family_join_requests (
            id, family_id, user_id, relationship_role, status, reviewed_by_user_id, reviewed_at, created_at
        )
        VALUES ($1, $2, $3, $4, 'PENDING', NULL, NULL, $5)
        ON CONFLICT (family_id, user_id) DO UPDATE SET
            relationship_role = COALESCE(excluded.relationship_role, family_join_requests.relationship_role),
            status = 'PENDING',
            reviewed_by_user_id = NULL,
            reviewed_at = NULL,
            created_at = excluded.created_at
        RETURNING id
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(family.id)
    .bind(user.user_id)
    .bind(relationship_role)
    .bind(now)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    let requester = fetch_actor_profile_tx(&mut tx, user.user_id).await;
    let requester_name_for_push = requester.full_name.clone();
    let event = RealtimeEvent::FamilyJoinRequested {
        family_id: family.id,
        family_name: family.name.clone(),
        requester_name: requester.full_name,
        requester_avatar_url: requester.avatar_url,
        relationship_role: relationship_role.map(str::to_string),
    };
    persist_family_event_in_tx(&mut tx, family.id, &event, None, now, user.locale).await?;

    tx.commit()
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;

    data.family_hub.broadcast(family.id, event);

    if data.push_service.is_enabled() {
        let head_ids: Vec<Uuid> = sqlx::query_scalar(
            r#"
            SELECT user_id
            FROM family_members
            WHERE family_id = $1
              AND is_active = TRUE
              AND LOWER(role::TEXT) = 'head'
              AND user_id <> $2
            "#,
        )
        .bind(family.id)
        .bind(user.user_id)
        .fetch_all(&data.db)
        .await
        .unwrap_or_default();

        if !head_ids.is_empty() {
            let trigger = PushTrigger::JoinRequestSubmitted {
                family_name: family.name.clone(),
                requester_name: requester_name_for_push,
                request_id: Some(request_id),
            };
            let push = data.push_service.clone();
            let db = data.db.clone();
            let http = data.http_client.clone();
            tokio::spawn(async move {
                push.dispatch_to_users(&db, &http, &head_ids, &trigger)
                    .await;
            });
        }
    }

    Ok(HttpResponse::Ok().json(JoinFamilyResponse {
        status: "requested".to_string(),
        family_id: family.id,
        family_name: family.name,
        role: FamilyRole::Member,
        family: full_family,
    }))
}

#[derive(sqlx::FromRow)]
struct JoinRequestRow {
    id: Uuid,
    family_id: Uuid,
    family_name: String,
    user_id: Uuid,
    full_name: String,
    avatar_url: Option<String>,
    phone: String,
    gender: String,
    relationship_role: Option<String>,
    status: String,
    created_at: DateTime<Utc>,
}

impl From<JoinRequestRow> for FamilyJoinRequestView {
    fn from(r: JoinRequestRow) -> Self {
        Self {
            id: r.id,
            family_id: r.family_id,
            family_name: r.family_name,
            user_id: r.user_id,
            full_name: r.full_name,
            avatar_url: r.avatar_url,
            phone: r.phone,
            gender: r.gender,
            relationship_role: r.relationship_role,
            status: r.status,
            created_at: r.created_at,
        }
    }
}

/// List outgoing pending join requests submitted by the authenticated user
#[utoipa::path(
    get,
    path = "/api/v1/families/join-requests",
    tag = "Families",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "User's outgoing pending join requests", body = Vec<FamilyJoinRequestView>),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn list_my_join_requests(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
) -> Result<HttpResponse, ApiError> {
    let rows = sqlx::query_as::<_, JoinRequestRow>(
        r#"
        SELECT
            fjr.id,
            fjr.family_id,
            f.name AS family_name,
            fjr.user_id,
            u.full_name,
            u.avatar_url,
            COALESCE(u.phone, '') AS phone,
            COALESCE(u.gender, 'OTHER') AS gender,
            fjr.relationship_role,
            fjr.status,
            fjr.created_at
        FROM family_join_requests fjr
        JOIN families f ON f.id = fjr.family_id
        JOIN users u ON u.id = fjr.user_id
        WHERE fjr.user_id = $1 AND fjr.status = 'PENDING'
        ORDER BY fjr.created_at DESC
        "#,
    )
    .bind(user.user_id)
    .fetch_all(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    let items: Vec<FamilyJoinRequestView> = rows.into_iter().map(Into::into).collect();
    Ok(HttpResponse::Ok().json(items))
}

/// List pending join requests for a family (visible to active family members)
#[utoipa::path(
    get,
    path = "/api/v1/families/{family_id}/join-requests",
    tag = "Families",
    security(("bearer_auth" = [])),
    params(("family_id" = Uuid, Path, description = "Family UUID")),
    responses(
        (status = 200, description = "Pending join requests for the family", body = Vec<FamilyJoinRequestView>),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Forbidden", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn list_family_join_requests(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    path: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    let family_id = path.into_inner();
    require_family_membership(&data.db, user.user_id, family_id, user.locale).await?;

    let rows = sqlx::query_as::<_, JoinRequestRow>(
        r#"
        SELECT
            fjr.id,
            fjr.family_id,
            f.name AS family_name,
            fjr.user_id,
            u.full_name,
            u.avatar_url,
            COALESCE(u.phone, '') AS phone,
            COALESCE(u.gender, 'OTHER') AS gender,
            fjr.relationship_role,
            fjr.status,
            fjr.created_at
        FROM family_join_requests fjr
        JOIN families f ON f.id = fjr.family_id
        JOIN users u ON u.id = fjr.user_id
        WHERE fjr.family_id = $1 AND fjr.status = 'PENDING'
        ORDER BY fjr.created_at DESC
        "#,
    )
    .bind(family_id)
    .fetch_all(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    let items: Vec<FamilyJoinRequestView> = rows.into_iter().map(Into::into).collect();
    Ok(HttpResponse::Ok().json(items))
}

#[derive(sqlx::FromRow)]
struct PendingJoinTargetRow {
    id: Uuid,
    family_id: Uuid,
    family_name: String,
    user_id: Uuid,
    relationship_role: Option<String>,
    status: String,
}

async fn load_target_join_request(
    db: &sqlx::PgPool,
    family_id: Uuid,
    request_id: Uuid,
    locale: Locale,
) -> Result<PendingJoinTargetRow, ApiError> {
    let row = sqlx::query_as::<_, PendingJoinTargetRow>(
        r#"
        SELECT
            fjr.id,
            fjr.family_id,
            f.name AS family_name,
            fjr.user_id,
            fjr.relationship_role,
            fjr.status
        FROM family_join_requests fjr
        JOIN families f ON f.id = fjr.family_id
        WHERE fjr.id = $1 AND fjr.family_id = $2
        "#,
    )
    .bind(request_id)
    .bind(family_id)
    .fetch_optional(db)
    .await
    .map_err(|e| ApiError::database(e, locale))?
    .ok_or_else(|| ApiError::not_found(locale))?;

    if row.status != "PENDING" {
        let msg = if locale == Locale::Rw {
            "Ubu busabe bwo kwinjira bwamaze gusuzumwa."
        } else {
            "This join request has already been reviewed."
        };
        return Err(ApiError::conflict(msg, locale));
    }
    Ok(row)
}

/// Accept a pending family join request (Head only)
#[utoipa::path(
    post,
    path = "/api/v1/families/{family_id}/join-requests/{request_id}/accept",
    tag = "Families",
    security(("bearer_auth" = [])),
    params(
        ("family_id" = Uuid, Path, description = "Family UUID"),
        ("request_id" = Uuid, Path, description = "Join Request UUID")
    ),
    responses(
        (status = 200, description = "Join request accepted", body = JoinRequestActionResponse),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Forbidden (requires Head role)", body = LocalizedErrorResponse),
        (status = 404, description = "Join request not found", body = LocalizedErrorResponse)
    )
)]
pub async fn accept_join_request(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    path: web::Path<(Uuid, Uuid)>,
) -> Result<HttpResponse, ApiError> {
    let (family_id, request_id) = path.into_inner();
    let caller = require_family_membership(&data.db, user.user_id, family_id, user.locale).await?;
    require_role(&caller, &[FamilyRole::Head], user.locale)?;

    let req = load_target_join_request(&data.db, family_id, request_id, user.locale).await?;
    let actor = fetch_actor_profile_pool(&data.db, user.user_id).await;
    let requester = fetch_actor_profile_pool(&data.db, req.user_id).await;

    let now = Utc::now();
    let mut tx = data
        .db
        .begin()
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;

    sqlx::query(
        r#"
        INSERT INTO family_members (id, family_id, user_id, role, relationship_role, is_active, joined_at, updated_at)
        VALUES ($1, $2, $3, 'contributor'::family_role, $4, TRUE, $5, $5)
        ON CONFLICT (family_id, user_id) DO UPDATE SET
            is_active = TRUE,
            relationship_role = COALESCE(excluded.relationship_role, family_members.relationship_role),
            updated_at = excluded.updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(req.family_id)
    .bind(req.user_id)
    .bind(&req.relationship_role)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    sqlx::query(
        r#"
        UPDATE family_join_requests
        SET status = 'ACCEPTED', reviewed_by_user_id = $1, reviewed_at = $2
        WHERE id = $3
        "#,
    )
    .bind(user.user_id)
    .bind(now)
    .bind(req.id)
    .execute(&mut *tx)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    if let Some(req_phone) =
        sqlx::query_scalar::<_, String>("SELECT phone FROM users WHERE id = $1")
            .bind(req.user_id)
            .fetch_optional(&mut *tx)
            .await
            .ok()
            .flatten()
            .filter(|p| !p.trim().is_empty())
    {
        let clean_phone = normalize_phone(&req_phone);
        let _ = sqlx::query(
            r#"
            UPDATE family_phone_invites
            SET status = 'ACCEPTED'
            WHERE family_id = $1
              AND status = 'PENDING'
              AND (invited_phone = $2 OR invited_phone = $3)
            "#,
        )
        .bind(req.family_id)
        .bind(&req_phone)
        .bind(&clean_phone)
        .execute(&mut *tx)
        .await;
    }

    let actor_name_for_push = actor.full_name.clone();
    let approved_event = RealtimeEvent::FamilyJoinApproved {
        family_id: req.family_id,
        family_name: req.family_name.clone(),
        actor_name: actor.full_name,
        actor_avatar_url: actor.avatar_url,
    };
    persist_user_notification_in_tx(&mut tx, req.user_id, &approved_event, now, user.locale)
        .await?;

    let joined_event = RealtimeEvent::FamilyActivity {
        family_id: req.family_id,
        activity_kind: "member_joined".to_string(),
        target_name: req.family_name.clone(),
        actor_name: requester.full_name,
        actor_avatar_url: requester.avatar_url,
    };
    persist_family_event_in_tx(
        &mut tx,
        req.family_id,
        &joined_event,
        Some(req.user_id),
        now,
        user.locale,
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;

    data.family_hub.send_to_user(req.user_id, approved_event);
    data.family_hub.broadcast(req.family_id, joined_event);
    sync_birthday_notifications_for_user(&data, req.user_id).await;

    if data.push_service.is_enabled() {
        let trigger = PushTrigger::JoinRequestApproved {
            family_name: req.family_name.clone(),
            actor_name: actor_name_for_push,
            family_id: req.family_id,
        };
        let push = data.push_service.clone();
        let db = data.db.clone();
        let http = data.http_client.clone();
        let recipient = req.user_id;
        tokio::spawn(async move {
            push.dispatch_to_users(&db, &http, &[recipient], &trigger)
                .await;
        });
    }

    Ok(HttpResponse::Ok().json(JoinRequestActionResponse {
        status: "accepted".to_string(),
        request_id: req.id,
    }))
}

/// Decline a pending family join request (Head only)
#[utoipa::path(
    post,
    path = "/api/v1/families/{family_id}/join-requests/{request_id}/decline",
    tag = "Families",
    security(("bearer_auth" = [])),
    params(
        ("family_id" = Uuid, Path, description = "Family UUID"),
        ("request_id" = Uuid, Path, description = "Join Request UUID")
    ),
    responses(
        (status = 200, description = "Join request declined", body = JoinRequestActionResponse),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Forbidden (requires Head role)", body = LocalizedErrorResponse),
        (status = 404, description = "Join request not found", body = LocalizedErrorResponse)
    )
)]
pub async fn decline_join_request(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    path: web::Path<(Uuid, Uuid)>,
) -> Result<HttpResponse, ApiError> {
    let (family_id, request_id) = path.into_inner();
    let caller = require_family_membership(&data.db, user.user_id, family_id, user.locale).await?;
    require_role(&caller, &[FamilyRole::Head], user.locale)?;

    let req = load_target_join_request(&data.db, family_id, request_id, user.locale).await?;
    let actor = fetch_actor_profile_pool(&data.db, user.user_id).await;
    let requester = fetch_actor_profile_pool(&data.db, req.user_id).await;

    let now = Utc::now();
    let mut tx = data
        .db
        .begin()
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;

    sqlx::query(
        r#"
        UPDATE family_join_requests
        SET status = 'DECLINED', reviewed_by_user_id = $1, reviewed_at = $2
        WHERE id = $3
        "#,
    )
    .bind(user.user_id)
    .bind(now)
    .bind(req.id)
    .execute(&mut *tx)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    let actor_name_for_push = actor.full_name.clone();
    let declined_event = RealtimeEvent::FamilyJoinDeclined {
        family_id: req.family_id,
        family_name: req.family_name.clone(),
        actor_name: actor.full_name.clone(),
        actor_avatar_url: actor.avatar_url.clone(),
    };
    persist_user_notification_in_tx(&mut tx, req.user_id, &declined_event, now, user.locale)
        .await?;

    let activity_event = RealtimeEvent::FamilyActivity {
        family_id: req.family_id,
        activity_kind: "join_declined".to_string(),
        target_name: requester.full_name,
        actor_name: actor.full_name,
        actor_avatar_url: actor.avatar_url,
    };
    persist_family_event_in_tx(
        &mut tx,
        req.family_id,
        &activity_event,
        Some(req.user_id),
        now,
        user.locale,
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;

    data.family_hub.send_to_user(req.user_id, declined_event);
    data.family_hub.broadcast(req.family_id, activity_event);

    if data.push_service.is_enabled() {
        let trigger = PushTrigger::JoinRequestDeclined {
            family_name: req.family_name.clone(),
            actor_name: actor_name_for_push,
            family_id: req.family_id,
        };
        let push = data.push_service.clone();
        let db = data.db.clone();
        let http = data.http_client.clone();
        let recipient = req.user_id;
        tokio::spawn(async move {
            push.dispatch_to_users(&db, &http, &[recipient], &trigger)
                .await;
        });
    }

    Ok(HttpResponse::Ok().json(JoinRequestActionResponse {
        status: "declined".to_string(),
        request_id: req.id,
    }))
}

#[derive(sqlx::FromRow)]
struct UserNotificationRow {
    id: Uuid,
    event_json: serde_json::Value,
    is_read: bool,
    created_at: DateTime<Utc>,
}

/// List persisted notifications for the authenticated user
#[utoipa::path(
    get,
    path = "/api/v1/families/notifications",
    tag = "Families",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "User notifications", body = Vec<UserNotificationView>),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse)
    )
)]
pub async fn list_user_notifications(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
) -> Result<HttpResponse, ApiError> {
    sync_birthday_notifications_for_user(&data, user.user_id).await;

    let rows = sqlx::query_as::<_, UserNotificationRow>(
        r#"
        SELECT id, event_json, is_read, created_at
        FROM user_notifications
        WHERE user_id = $1
        ORDER BY created_at DESC
        LIMIT 50
        "#,
    )
    .bind(user.user_id)
    .fetch_all(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    let items: Vec<UserNotificationView> = rows
        .into_iter()
        .filter_map(|r| {
            serde_json::from_value::<RealtimeEvent>(r.event_json)
                .ok()
                .map(|event| UserNotificationView {
                    id: r.id,
                    event,
                    is_read: r.is_read,
                    created_at: r.created_at,
                })
        })
        .collect();

    Ok(HttpResponse::Ok().json(items))
}

/// Mark all persisted notifications for the authenticated user as read
#[utoipa::path(
    post,
    path = "/api/v1/families/notifications/read-all",
    tag = "Families",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Notifications marked as read"),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse)
    )
)]
pub async fn mark_notifications_read(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
) -> Result<HttpResponse, ApiError> {
    sqlx::query(
        r#"
        UPDATE user_notifications
        SET is_read = TRUE
        WHERE user_id = $1 AND is_read = FALSE
        "#,
    )
    .bind(user.user_id)
    .execute(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "ok" })))
}
