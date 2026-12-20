use actix_web::{HttpResponse, Responder, web};
use sqlx::PgPool;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

pub mod avatar;
pub mod birthday_notifications;
pub mod error;
pub mod handlers;
pub mod middleware;
pub mod openapi;
pub mod realtime;
pub mod seed;
pub mod services;
pub mod state;

pub use error::ApiError;
pub use openapi::ApiDoc;
pub use realtime::{FamilyHub, RealtimeEvent};
pub use state::AppState;

/// Applies all pending SQLx PostgreSQL migrations from the workspace `migrations/` directory.
pub async fn run_migrations(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("../../migrations").run(pool).await
}

pub async fn health_check() -> impl Responder {
    HttpResponse::Ok().json(serde_json::json!({
        "status": "ok",
        "service": "umuryango-api-server",
        "version": env!("CARGO_PKG_VERSION")
    }))
}

async fn redirect_to_api_docs() -> HttpResponse {
    HttpResponse::MovedPermanently()
        .insert_header((actix_web::http::header::LOCATION, "/api/docs/"))
        .finish()
}

pub fn configure_app(cfg: &mut web::ServiceConfig) {
    cfg.service(
        SwaggerUi::new("/api/docs/{_:.*}").url("/api-docs/openapi.json", ApiDoc::openapi()),
    )
    .route("/api/docs", web::get().to(redirect_to_api_docs))
    .route("/swagger-ui", web::get().to(redirect_to_api_docs))
    .route("/health", web::get().to(health_check))
    .route(
        "/releases/artifacts/{filename}",
        web::get().to(handlers::releases::download_artifact),
    )
    .service(
        web::scope("/api/v1")
            .route("/health", web::get().to(health_check))
            .route("/ws", web::get().to(realtime::ws_handler))
            .service(
                web::scope("/devices")
                    .route(
                        "/push-token",
                        web::post().to(handlers::push_tokens::register_push_token),
                    )
                    .route(
                        "/push-token",
                        web::delete().to(handlers::push_tokens::delete_push_token),
                    ),
            )
            .service(
                web::scope("/auth")
                    .route("/register", web::post().to(handlers::auth::register))
                    .route("/login", web::post().to(handlers::auth::login))
                    .route("/me", web::get().to(handlers::auth::get_me))
                    .route(
                        "/profile",
                        web::patch().to(handlers::profile::update_profile),
                    )
                    .route("/locale", web::patch().to(handlers::auth::update_locale))
                    .route("/devices", web::get().to(handlers::devices::list_devices))
                    .route(
                        "/devices",
                        web::post().to(handlers::devices::register_device),
                    )
                    .route(
                        "/devices/{device_id}",
                        web::delete().to(handlers::devices::revoke_device),
                    )
                    .route(
                        "/check-phone",
                        web::post().to(handlers::auth_oauth::check_phone),
                    )
                    .route(
                        "/google/start",
                        web::post().to(handlers::auth_oauth::google_start),
                    )
                    .route(
                        "/google/link/start",
                        web::post().to(handlers::profile::google_link_start),
                    )
                    .route(
                        "/google/callback",
                        web::get().to(handlers::auth_oauth::google_callback),
                    )
                    .route(
                        "/google/poll",
                        web::get().to(handlers::auth_oauth::google_poll),
                    )
                    .route(
                        "/google/mobile/config",
                        web::get().to(handlers::auth_google_mobile::google_mobile_config),
                    )
                    .route(
                        "/google/mobile",
                        web::post().to(handlers::auth_google_mobile::google_mobile_auth),
                    )
                    .route(
                        "/google/mobile/link",
                        web::post().to(handlers::auth_google_mobile::google_mobile_link),
                    ),
            )
            .service(
                web::scope("/families")
                    .route("", web::get().to(handlers::families::list_families))
                    .route("", web::post().to(handlers::families::create_family))
                    .route(
                        "/pending-invites",
                        web::get().to(handlers::families::list_pending_invites),
                    )
                    .route(
                        "/join-requests",
                        web::get().to(handlers::family_requests::list_my_join_requests),
                    )
                    .route(
                        "/notifications",
                        web::get().to(handlers::family_requests::list_user_notifications),
                    )
                    .route(
                        "/notifications/read-all",
                        web::post().to(handlers::family_requests::mark_notifications_read),
                    )
                    .route("/join", web::post().to(handlers::families::join_family))
                    .route(
                        "/{family_id}",
                        web::patch().to(handlers::family_admin::update_family),
                    )
                    .route(
                        "/{family_id}/members",
                        web::get().to(handlers::families::list_family_members),
                    )
                    .route(
                        "/{family_id}/join-requests",
                        web::get().to(handlers::family_requests::list_family_join_requests),
                    )
                    .route(
                        "/{family_id}/join-requests/{request_id}/accept",
                        web::post().to(handlers::family_requests::accept_join_request),
                    )
                    .route(
                        "/{family_id}/join-requests/{request_id}/decline",
                        web::post().to(handlers::family_requests::decline_join_request),
                    )
                    .route(
                        "/{family_id}/invites",
                        web::post().to(handlers::families::invite_member_by_phone),
                    )
                    .route(
                        "/{family_id}/members/{member_id}/role",
                        web::patch().to(handlers::family_admin::update_member_role),
                    )
                    .route(
                        "/{family_id}/members/{member_id}",
                        web::delete().to(handlers::family_admin::remove_family_member),
                    ),
            )
            .service(
                web::scope("/wallets")
                    .route("", web::get().to(handlers::wallets::list_wallets))
                    .route("", web::post().to(handlers::wallets::create_wallet)),
            )
            .service(
                web::scope("/categories")
                    .route("", web::get().to(handlers::categories::list_categories))
                    .route("", web::post().to(handlers::categories::create_category))
                    .route(
                        "/{id}",
                        web::put().to(handlers::categories::update_category),
                    )
                    .route(
                        "/{id}",
                        web::delete().to(handlers::categories::delete_category),
                    ),
            )
            .service(
                web::scope("/transactions")
                    .route("", web::get().to(handlers::transactions::list_transactions))
                    .route(
                        "",
                        web::post().to(handlers::transactions::create_transaction),
                    )
                    .route(
                        "/{id}",
                        web::put().to(handlers::transaction_mutations::update_transaction),
                    )
                    .route(
                        "/{id}",
                        web::delete().to(handlers::transaction_mutations::delete_transaction),
                    ),
            )
            .service(
                web::scope("/projects")
                    .route("", web::get().to(handlers::project_board::list_projects))
                    .route("", web::post().to(handlers::project_board::create_project))
                    .route(
                        "/{id}/allocate",
                        web::post().to(handlers::project_board::allocate_project),
                    )
                    .route(
                        "/{id}/toggle",
                        web::post().to(handlers::project_board::toggle_project_complete),
                    ),
            )
            .service(
                web::scope("/loans")
                    .route("", web::get().to(handlers::projects::list_loans))
                    .route("", web::post().to(handlers::projects::create_loan))
                    .route(
                        "/{id}/repay",
                        web::post().to(handlers::projects::repay_loan),
                    ),
            )
            .service(
                web::scope("/plans")
                    .route("", web::get().to(handlers::projects::list_plans))
                    .route("", web::post().to(handlers::projects::create_plan))
                    .route(
                        "/{id}/allocate",
                        web::post().to(handlers::projects::allocate_plan),
                    ),
            )
            .service(
                web::scope("/reports")
                    .route(
                        "/summary",
                        web::get().to(handlers::reports::get_summary_report),
                    )
                    .route(
                        "/share",
                        web::post().to(handlers::reports::create_share_link),
                    )
                    .route(
                        "/public/{token}",
                        web::get().to(handlers::reports::get_public_report),
                    )
                    .route(
                        "/shared/{token}",
                        web::get().to(handlers::reports::get_public_report),
                    ),
            )
            .service(
                web::scope("/releases")
                    .route(
                        "/latest",
                        web::get().to(handlers::releases::get_latest_release),
                    )
                    .route(
                        "/ota-bundle",
                        web::get().to(handlers::releases::get_ota_bundle),
                    )
                    .route("/check", web::get().to(handlers::releases::check_release))
                    .route(
                        "/publish",
                        web::post().to(handlers::releases::publish_release),
                    )
                    .route(
                        "/artifacts/{filename}",
                        web::get().to(handlers::releases::download_artifact),
                    ),
            )
            .service(
                web::scope("/ota")
                    .route("/bundle", web::get().to(handlers::releases::get_ota_bundle))
                    .route(
                        "/publish",
                        web::post().to(handlers::releases::publish_ota_bundle),
                    ),
            ),
    );
}

#[cfg(test)]
mod tests {
    use super::configure_app;
    use actix_web::{App, http::StatusCode, test};

    #[actix_web::test]
    async fn api_docs_route_redirects_to_ui_and_legacy_path() {
        let app = test::init_service(App::new().configure(configure_app)).await;
        for path in ["/api/docs", "/swagger-ui"] {
            let request = test::TestRequest::get().uri(path).to_request();
            let response = test::call_service(&app, request).await;

            assert_eq!(response.status(), StatusCode::MOVED_PERMANENTLY);
            assert_eq!(
                response
                    .headers()
                    .get(actix_web::http::header::LOCATION)
                    .unwrap(),
                "/api/docs/"
            );
        }

        let request = test::TestRequest::get().uri("/api/docs/").to_request();
        let response = test::call_service(&app, request).await;
        assert_eq!(response.status(), StatusCode::OK);
    }
}
