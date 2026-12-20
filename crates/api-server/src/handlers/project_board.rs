use actix_web::{HttpResponse, web};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use umuryango_core_domain::models::{
    Project, ProjectItemKind, ProjectStatus, normalize_target_time,
};
use umuryango_core_domain::scope::LedgerScope;
use umuryango_i18n::t;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::error::{ApiError, LocalizedErrorResponse};
use crate::handlers::notifications_helper::notify_family_activity;
use crate::middleware::{AuthenticatedUser, require_family_membership};
use crate::state::AppState;

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, IntoParams, ToSchema)]
pub struct ListProjectsQuery {
    #[schema(example = "family")]
    pub scope: Option<String>,
    #[schema(value_type = Option<String>, format = "uuid", example = "550e8400-e29b-41d4-a716-446655440000")]
    pub family_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateProjectRequest {
    #[schema(example = "family")]
    pub scope: Option<String>,
    #[schema(value_type = Option<String>, format = "uuid", example = "550e8400-e29b-41d4-a716-446655440000")]
    pub family_id: Option<Uuid>,
    #[serde(default)]
    pub item_kind: ProjectItemKind,
    #[serde(default = "default_true")]
    pub connect_to_savings: bool,
    #[serde(default)]
    #[schema(value_type = Option<String>, format = "uuid")]
    pub linked_wallet_id: Option<Uuid>,
    #[serde(default)]
    #[schema(value_type = Option<String>, format = "uuid")]
    pub assigned_to: Option<Uuid>,
    #[schema(example = "Sister's Wedding")]
    pub name: String,
    #[schema(example = "Joint family contribution and venue reserve")]
    pub description: Option<String>,
    #[serde(default)]
    #[schema(value_type = String, example = "1500000.00")]
    pub target_amount: Decimal,
    pub start_date: Option<NaiveDate>,
    pub target_end_date: Option<NaiveDate>,
    #[serde(default)]
    #[schema(example = "09:30")]
    pub target_time: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AllocateProjectRequest {
    #[schema(value_type = String, example = "150000.00")]
    pub amount: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ToggleProjectRequest {
    pub is_completed: Option<bool>,
}

#[derive(sqlx::FromRow)]
struct ProjectRow {
    id: Uuid,
    scope: String,
    family_id: Option<Uuid>,
    user_id: Uuid,
    name: String,
    description: Option<String>,
    item_kind: String,
    connect_to_savings: bool,
    linked_wallet_id: Option<Uuid>,
    assigned_to: Option<Uuid>,
    is_completed: bool,
    target_amount: Decimal,
    allocated_amount: Decimal,
    status: String,
    start_date: Option<NaiveDate>,
    target_end_date: Option<NaiveDate>,
    target_time: Option<String>,
    created_by: Uuid,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl ProjectRow {
    fn into_domain(self) -> Project {
        let scope = if self.scope.eq_ignore_ascii_case("family") {
            LedgerScope::Family {
                family_id: self.family_id.unwrap_or_default(),
            }
        } else {
            LedgerScope::Personal {
                user_id: self.user_id,
            }
        };
        Project {
            id: self.id,
            scope,
            name: self.name,
            description: self.description,
            item_kind: ProjectItemKind::from_str_lossy(&self.item_kind),
            connect_to_savings: self.connect_to_savings,
            linked_wallet_id: self.linked_wallet_id,
            assigned_to: self.assigned_to,
            is_completed: self.is_completed,
            target_amount: self.target_amount,
            allocated_amount: self.allocated_amount,
            status: ProjectStatus::from_str_lossy(&self.status),
            start_date: self.start_date,
            target_end_date: self.target_end_date,
            target_time: self.target_time,
            created_by: self.created_by,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

const PROJECT_SELECT_COLS: &str = r#"
    id, scope::TEXT as scope, family_id, user_id, name, description,
    item_kind::TEXT as item_kind, connect_to_savings, linked_wallet_id,
    assigned_to, is_completed, target_amount, allocated_amount,
    status::TEXT as status, start_date, target_end_date, target_time, created_by,
    created_at, updated_at
"#;

/// List personal or family projects, upcoming events, and household tasks
#[utoipa::path(
    get,
    path = "/api/v1/projects",
    tag = "Projects",
    security(
        ("bearer_auth" = [])
    ),
    params(
        ListProjectsQuery,
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "List of projects retrieved", body = Vec<Project>),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Forbidden (not a family member)", body = LocalizedErrorResponse),
        (status = 409, description = "Missing family_id parameter", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn list_projects(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    query: web::Query<ListProjectsQuery>,
) -> Result<HttpResponse, ApiError> {
    let is_family = match query.scope.as_deref() {
        Some(raw) => raw.eq_ignore_ascii_case("family"),
        None => query.family_id.is_some(),
    };

    if is_family {
        let Some(fid) = query.family_id else {
            return Err(ApiError::conflict(
                t(user.locale, "errors.family_id_required"),
                user.locale,
            ));
        };
        require_family_membership(&data.db, user.user_id, fid, user.locale).await?;
    }

    let sql = format!(
        r#"
        SELECT {PROJECT_SELECT_COLS}
        FROM projects
        WHERE ($1 = TRUE AND scope = 'family' AND family_id = $2)
           OR ($1 = FALSE AND scope = 'personal' AND user_id = $3)
        ORDER BY is_completed ASC, target_end_date ASC NULLS LAST, target_time ASC NULLS LAST, created_at DESC
        "#
    );

    let rows = sqlx::query_as::<_, ProjectRow>(&sql)
        .bind(is_family)
        .bind(query.family_id)
        .bind(user.user_id)
        .fetch_all(&data.db)
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;

    let projects: Vec<Project> = rows.into_iter().map(ProjectRow::into_domain).collect();
    Ok(HttpResponse::Ok().json(projects))
}

/// Create a savings project, upcoming event/birthday, or zero-cost task
#[utoipa::path(
    post,
    path = "/api/v1/projects",
    tag = "Projects",
    security(
        ("bearer_auth" = [])
    ),
    request_body = CreateProjectRequest,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 201, description = "Project created successfully", body = Project),
        (status = 422, description = "Validation error", body = LocalizedErrorResponse),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Forbidden (not a family member)", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn create_project(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    payload: web::Json<CreateProjectRequest>,
) -> Result<HttpResponse, ApiError> {
    let trimmed_name = payload.name.trim().to_string();
    if trimmed_name.is_empty() {
        return Err(ApiError::validation(
            t(user.locale, "errors.project_name_required"),
            user.locale,
        ));
    }

    let is_family = match payload.scope.as_deref() {
        Some(raw) => raw.trim().eq_ignore_ascii_case("family"),
        None => payload.family_id.is_some(),
    };

    let (scope_db, fid_opt) = if is_family {
        let Some(fid) = payload.family_id else {
            return Err(ApiError::conflict(
                t(user.locale, "errors.family_id_required"),
                user.locale,
            ));
        };
        require_family_membership(&data.db, user.user_id, fid, user.locale).await?;
        ("family", Some(fid))
    } else {
        ("personal", None)
    };

    let (connect_to_savings, target_amount, linked_wallet_id) = match payload.item_kind {
        ProjectItemKind::Task => (false, Decimal::ZERO, None),
        ProjectItemKind::Savings => {
            if payload.target_amount <= Decimal::ZERO {
                return Err(ApiError::validation(
                    t(user.locale, "errors.target_amount_positive"),
                    user.locale,
                ));
            }
            (true, payload.target_amount, payload.linked_wallet_id)
        }
        ProjectItemKind::Event => {
            if payload.connect_to_savings {
                if payload.target_amount <= Decimal::ZERO {
                    return Err(ApiError::validation(
                        t(user.locale, "errors.target_amount_positive"),
                        user.locale,
                    ));
                }
                (true, payload.target_amount, payload.linked_wallet_id)
            } else {
                (false, Decimal::ZERO, None)
            }
        }
    };

    let target_time = if payload.item_kind == ProjectItemKind::Task {
        match payload.target_time.as_deref() {
            Some(raw) => normalize_target_time(raw).map_err(|_| {
                ApiError::validation(t(user.locale, "errors.invalid_time_format"), user.locale)
            })?,
            None => None,
        }
    } else {
        None
    };

    if let Some(wid) = linked_wallet_id {
        let valid_wallet = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM wallets
                WHERE id = $1
                  AND (($2 = TRUE AND scope = 'family' AND family_id = $3)
                    OR ($2 = FALSE AND scope = 'personal' AND user_id = $4))
            )
            "#,
        )
        .bind(wid)
        .bind(is_family)
        .bind(fid_opt)
        .bind(user.user_id)
        .fetch_one(&data.db)
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;

        if !valid_wallet {
            return Err(ApiError::validation(
                t(user.locale, "errors.invalid_linked_wallet"),
                user.locale,
            ));
        }
    }

    let project_id = Uuid::new_v4();
    let now = Utc::now();
    let kind_str = payload.item_kind.as_str();

    sqlx::query(
        r#"
        INSERT INTO projects (
            id, scope, family_id, user_id, name, description,
            item_kind, connect_to_savings, linked_wallet_id, assigned_to, is_completed,
            target_amount, allocated_amount, status, start_date, target_end_date, target_time,
            created_by, created_at, updated_at
        )
        VALUES (
            $1, $2::financial_scope, $3, $4, $5, $6,
            $7::project_item_kind, $8, $9, $10, FALSE,
            $11, 0.0000, 'planning', $12, $13, $14,
            $4, $15, $15
        )
        "#,
    )
    .bind(project_id)
    .bind(scope_db)
    .bind(fid_opt)
    .bind(user.user_id)
    .bind(&trimmed_name)
    .bind(&payload.description)
    .bind(kind_str)
    .bind(connect_to_savings)
    .bind(linked_wallet_id)
    .bind(payload.assigned_to)
    .bind(target_amount)
    .bind(payload.start_date)
    .bind(payload.target_end_date)
    .bind(&target_time)
    .bind(now)
    .execute(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    if let Some(fid) = fid_opt {
        let activity_kind = match payload.item_kind {
            ProjectItemKind::Savings => "project_created",
            ProjectItemKind::Event => "event_created",
            ProjectItemKind::Task => "task_created",
        };
        notify_family_activity(&data, fid, user.user_id, activity_kind, &trimmed_name, None).await;
    }

    let scope = if let Some(fid) = fid_opt {
        LedgerScope::Family { family_id: fid }
    } else {
        LedgerScope::Personal {
            user_id: user.user_id,
        }
    };

    let project = Project {
        id: project_id,
        scope,
        name: trimmed_name,
        description: payload.description.clone(),
        item_kind: payload.item_kind,
        connect_to_savings,
        linked_wallet_id,
        assigned_to: payload.assigned_to,
        is_completed: false,
        target_amount,
        allocated_amount: Decimal::ZERO,
        status: ProjectStatus::Planning,
        start_date: payload.start_date,
        target_end_date: payload.target_end_date,
        target_time,
        created_by: user.user_id,
        created_at: now,
        updated_at: now,
    };

    Ok(HttpResponse::Created().json(project))
}

/// Allocate savings funds toward a project or funded event
#[utoipa::path(
    post,
    path = "/api/v1/projects/{id}/allocate",
    tag = "Projects",
    security(
        ("bearer_auth" = [])
    ),
    params(
        ("id" = Uuid, Path, description = "Project UUID"),
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    request_body = AllocateProjectRequest,
    responses(
        (status = 200, description = "Funds allocated toward project", body = Project),
        (status = 422, description = "Invalid amount", body = LocalizedErrorResponse),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Forbidden", body = LocalizedErrorResponse),
        (status = 404, description = "Project not found", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn allocate_project(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    path: web::Path<Uuid>,
    payload: web::Json<AllocateProjectRequest>,
) -> Result<HttpResponse, ApiError> {
    if payload.amount <= Decimal::ZERO {
        return Err(ApiError::validation(
            t(user.locale, "errors.allocation_amount_positive"),
            user.locale,
        ));
    }

    let project_id = path.into_inner();
    let row = fetch_and_authorize_project(&data.db, &user, project_id).await?;
    let new_allocated = row.allocated_amount + payload.amount;
    let is_completed = row.target_amount > Decimal::ZERO && new_allocated >= row.target_amount;
    let next_status = if is_completed {
        "completed"
    } else {
        "in_progress"
    };

    let update_sql = format!(
        r#"
        UPDATE projects
        SET allocated_amount = $1,
            is_completed = $2,
            status = $3::project_status,
            updated_at = NOW()
        WHERE id = $4
        RETURNING {PROJECT_SELECT_COLS}
        "#
    );

    let updated = sqlx::query_as::<_, ProjectRow>(&update_sql)
        .bind(new_allocated)
        .bind(is_completed)
        .bind(next_status)
        .bind(project_id)
        .fetch_one(&data.db)
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;

    if updated.scope.eq_ignore_ascii_case("family")
        && let Some(fid) = updated.family_id
    {
        notify_family_activity(
            &data,
            fid,
            user.user_id,
            "project_allocated",
            &updated.name,
            None,
        )
        .await;
    }

    Ok(HttpResponse::Ok().json(updated.into_domain()))
}

/// Toggle completion state of a task, event, or project
#[utoipa::path(
    post,
    path = "/api/v1/projects/{id}/toggle",
    tag = "Projects",
    security(
        ("bearer_auth" = [])
    ),
    params(
        ("id" = Uuid, Path, description = "Project UUID"),
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    request_body = ToggleProjectRequest,
    responses(
        (status = 200, description = "Project completion toggled", body = Project),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 403, description = "Forbidden", body = LocalizedErrorResponse),
        (status = 404, description = "Project not found", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn toggle_project_complete(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    path: web::Path<Uuid>,
    payload: web::Json<ToggleProjectRequest>,
) -> Result<HttpResponse, ApiError> {
    let project_id = path.into_inner();
    let row = fetch_and_authorize_project(&data.db, &user, project_id).await?;
    let next_done = payload.is_completed.unwrap_or(!row.is_completed);
    let next_status = if next_done {
        "completed"
    } else if row.allocated_amount > Decimal::ZERO {
        "in_progress"
    } else {
        "planning"
    };

    let update_sql = format!(
        r#"
        UPDATE projects
        SET is_completed = $1,
            status = $2::project_status,
            updated_at = NOW()
        WHERE id = $3
        RETURNING {PROJECT_SELECT_COLS}
        "#
    );

    let updated = sqlx::query_as::<_, ProjectRow>(&update_sql)
        .bind(next_done)
        .bind(next_status)
        .bind(project_id)
        .fetch_one(&data.db)
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;

    if next_done
        && updated.scope.eq_ignore_ascii_case("family")
        && let Some(fid) = updated.family_id
    {
        notify_family_activity(
            &data,
            fid,
            user.user_id,
            "project_completed",
            &updated.name,
            None,
        )
        .await;
    }

    Ok(HttpResponse::Ok().json(updated.into_domain()))
}

async fn fetch_and_authorize_project(
    pool: &sqlx::PgPool,
    user: &AuthenticatedUser,
    project_id: Uuid,
) -> Result<ProjectRow, ApiError> {
    let sql = format!("SELECT {PROJECT_SELECT_COLS} FROM projects WHERE id = $1");
    let found = sqlx::query_as::<_, ProjectRow>(&sql)
        .bind(project_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;

    let Some(row) = found else {
        return Err(ApiError::not_found(user.locale));
    };

    if row.scope.eq_ignore_ascii_case("family") {
        if let Some(fid) = row.family_id {
            require_family_membership(pool, user.user_id, fid, user.locale).await?;
        }
    } else if row.user_id != user.user_id {
        return Err(ApiError::forbidden(
            t(user.locale, "errors.unauthorized_role"),
            user.locale,
        ));
    }

    Ok(row)
}
