use actix_web::{HttpResponse, web};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use umuryango_core_domain::RealtimeEvent;
use umuryango_core_domain::models::{Family, FamilyRole, UpdateFamilyRequest};
use umuryango_i18n::Locale;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::{ApiError, LocalizedErrorResponse};
use crate::handlers::notifications_helper::{
    fetch_actor_profile_pool, notify_family_activity, persist_and_send_to_user,
};
use crate::middleware::{AuthenticatedUser, require_family_membership, require_role};
use crate::state::AppState;

/// Pure guard checking whether an admin may demote or remove `target_user_id`
/// inside a family created by `family_created_by`.
pub(crate) fn validate_creator_protection(
    target_user_id: Uuid,
    family_created_by: Uuid,
    is_removal: bool,
    locale: Locale,
) -> Result<(), ApiError> {
    if target_user_id == family_created_by {
        let key = if is_removal {
            "errors.cannot_remove_family_creator"
        } else {
            "errors.cannot_demote_family_creator"
        };
        return Err(ApiError::forbidden(umuryango_i18n::t(locale, key), locale));
    }
    Ok(())
}

/// Update family name & description (Head / Family Admin only)
#[utoipa::path(
    patch,
    path = "/api/v1/families/{family_id}",
    tag = "Families",
    security(("bearer_auth" = [])),
    params(
        ("family_id" = Uuid, Path, description = "Family UUID"),
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    request_body = UpdateFamilyRequest,
    responses(
        (status = 200, description = "Updated family details", body = Family),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Forbidden (requires Head role)", body = LocalizedErrorResponse),
        (status = 404, description = "Family not found", body = LocalizedErrorResponse),
        (status = 409, description = "Invalid family name", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn update_family(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    path: web::Path<Uuid>,
    payload: web::Json<UpdateFamilyRequest>,
) -> Result<HttpResponse, ApiError> {
    let family_id = path.into_inner();
    let caller = require_family_membership(&data.db, user.user_id, family_id, user.locale).await?;
    require_role(&caller, &[FamilyRole::Head], user.locale)?;

    let family_name = payload.name.trim();
    if family_name.is_empty() {
        return Err(ApiError::conflict(
            umuryango_i18n::t(user.locale, "onboarding.family_name_required"),
            user.locale,
        ));
    }
    let description = payload
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    #[derive(sqlx::FromRow)]
    struct FamilyRow {
        id: Uuid,
        name: String,
        description: Option<String>,
        currency: String,
        invite_code: Option<String>,
        created_by: Uuid,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    }

    let row = sqlx::query_as::<_, FamilyRow>(
        r#"
        UPDATE families
        SET name = $1,
            description = $2,
            updated_at = NOW()
        WHERE id = $3
        RETURNING id, name, description, currency, invite_code, created_by, created_at, updated_at
        "#,
    )
    .bind(family_name)
    .bind(description)
    .bind(family_id)
    .fetch_optional(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?
    .ok_or_else(|| ApiError::not_found(user.locale))?;

    notify_family_activity(
        &data,
        family_id,
        user.user_id,
        "family_updated",
        &row.name,
        None,
    )
    .await;

    Ok(HttpResponse::Ok().json(Family {
        id: row.id,
        name: row.name,
        description: row.description,
        currency: row.currency,
        invite_code: row.invite_code,
        created_by: row.created_by,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }))
}

/// Remove a family leader or member (Head only; strictly forbids removing the family creator)
#[utoipa::path(
    delete,
    path = "/api/v1/families/{family_id}/members/{member_id}",
    tag = "Families",
    security(("bearer_auth" = [])),
    params(
        ("family_id" = Uuid, Path, description = "Family UUID"),
        ("member_id" = Uuid, Path, description = "Family Member UUID"),
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Family member removed"),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Forbidden (requires Head role or attempted to remove family creator)", body = LocalizedErrorResponse),
        (status = 404, description = "Member or family not found", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn remove_family_member(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    path: web::Path<(Uuid, Uuid)>,
) -> Result<HttpResponse, ApiError> {
    let (family_id, member_id) = path.into_inner();
    let caller = require_family_membership(&data.db, user.user_id, family_id, user.locale).await?;
    require_role(&caller, &[FamilyRole::Head], user.locale)?;

    #[derive(sqlx::FromRow)]
    struct TargetRow {
        user_id: Uuid,
        created_by: Uuid,
        member_name: String,
        family_name: String,
    }

    let target = sqlx::query_as::<_, TargetRow>(
        r#"
        SELECT fm.user_id, f.created_by, u.full_name AS member_name, f.name AS family_name
        FROM family_members fm
        JOIN families f ON f.id = fm.family_id
        JOIN users u ON u.id = fm.user_id
        WHERE fm.id = $1 AND fm.family_id = $2 AND fm.is_active = TRUE
        "#,
    )
    .bind(member_id)
    .bind(family_id)
    .fetch_optional(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?
    .ok_or_else(|| ApiError::not_found(user.locale))?;

    validate_creator_protection(target.user_id, target.created_by, true, user.locale)?;

    let res = sqlx::query(
        r#"
        UPDATE family_members
        SET is_active = FALSE,
            updated_at = NOW()
        WHERE id = $1 AND family_id = $2 AND is_active = TRUE
        "#,
    )
    .bind(member_id)
    .bind(family_id)
    .execute(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    if res.rows_affected() == 0 {
        return Err(ApiError::not_found(user.locale));
    }

    let actor = fetch_actor_profile_pool(&data.db, user.user_id).await;
    notify_family_activity(
        &data,
        family_id,
        user.user_id,
        "member_removed",
        &target.member_name,
        Some(target.user_id),
    )
    .await;
    persist_and_send_to_user(
        &data,
        target.user_id,
        RealtimeEvent::FamilyActivity {
            family_id,
            activity_kind: "member_removed".to_string(),
            target_name: target.family_name,
            actor_name: actor.full_name,
            actor_avatar_url: actor.avatar_url,
        },
    )
    .await;

    Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "removed" })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creator_protection_blocks_removing_or_demoting_creator() {
        let creator_id = Uuid::new_v4();
        let other_id = Uuid::new_v4();

        assert!(validate_creator_protection(creator_id, creator_id, true, Locale::En).is_err());
        assert!(validate_creator_protection(creator_id, creator_id, false, Locale::Rw).is_err());
        assert!(validate_creator_protection(other_id, creator_id, true, Locale::En).is_ok());
        assert!(validate_creator_protection(other_id, creator_id, false, Locale::Rw).is_ok());
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateMemberRoleRequest {
    pub role: FamilyRole,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UpdateMemberRoleResponse {
    #[schema(example = "updated")]
    pub status: String,
    pub role: FamilyRole,
}

/// Update member authorization role within a family (Head only)
#[utoipa::path(
    patch,
    path = "/api/v1/families/{family_id}/members/{member_id}/role",
    tag = "Families",
    security(("bearer_auth" = [])),
    params(
        ("family_id" = Uuid, Path, description = "Family UUID"),
        ("member_id" = Uuid, Path, description = "Family Member UUID"),
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    request_body = UpdateMemberRoleRequest,
    responses(
        (status = 200, description = "Member role updated successfully", body = UpdateMemberRoleResponse),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Forbidden (requires Head role or attempted to demote creator)", body = LocalizedErrorResponse),
        (status = 404, description = "Member or family not found", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn update_member_role(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    path: web::Path<(Uuid, Uuid)>,
    payload: web::Json<UpdateMemberRoleRequest>,
) -> Result<HttpResponse, ApiError> {
    let (family_id, member_id) = path.into_inner();

    // Verify caller is HEAD of this family
    let caller_member =
        require_family_membership(&data.db, user.user_id, family_id, user.locale).await?;
    require_role(&caller_member, &[FamilyRole::Head], user.locale)?;

    #[derive(sqlx::FromRow)]
    struct TargetRow {
        user_id: Uuid,
        created_by: Uuid,
        member_name: String,
    }

    let target = sqlx::query_as::<_, TargetRow>(
        r#"
        SELECT fm.user_id, f.created_by, u.full_name AS member_name
        FROM family_members fm
        JOIN families f ON f.id = fm.family_id
        JOIN users u ON u.id = fm.user_id
        WHERE fm.id = $1 AND fm.family_id = $2 AND fm.is_active = TRUE
        "#,
    )
    .bind(member_id)
    .bind(family_id)
    .fetch_optional(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?
    .ok_or_else(|| ApiError::not_found(user.locale))?;

    if payload.role != FamilyRole::Head {
        validate_creator_protection(target.user_id, target.created_by, false, user.locale)?;
    }

    let role_str = match payload.role {
        FamilyRole::Head => "head",
        FamilyRole::Custodian => "treasurer",
        FamilyRole::Member => "contributor",
    };

    let result = sqlx::query(
        r#"
        UPDATE family_members
        SET role = $1::family_role, updated_at = NOW()
        WHERE id = $2 AND family_id = $3 AND is_active = TRUE
        "#,
    )
    .bind(role_str)
    .bind(member_id)
    .bind(family_id)
    .execute(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    if result.rows_affected() == 0 {
        return Err(ApiError::not_found(user.locale));
    }

    crate::handlers::notifications_helper::notify_family_activity(
        &data,
        family_id,
        user.user_id,
        "member_role_updated",
        &target.member_name,
        None,
    )
    .await;

    Ok(HttpResponse::Ok().json(UpdateMemberRoleResponse {
        status: "updated".to_string(),
        role: payload.role,
    }))
}
