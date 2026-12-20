use actix_cors::Cors;
use actix_web::{App, HttpServer, middleware::from_fn, web};
use sqlx::postgres::PgPoolOptions;
use std::env;
use std::time::Duration;
use tracing_actix_web::TracingLogger;
use umuryango_api_server::{
    AppState, birthday_notifications::sync_birthday_notifications_all, configure_app,
    middleware::request_log, run_migrations,
};

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    dotenvy::dotenv_override().ok();
    tracing_subscriber::fmt::init();

    let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = env::var("PORT")
        .unwrap_or_else(|_| "4433".to_string())
        .parse::<u16>()
        .unwrap_or(4433);

    let database_url = env::var("DATABASE_URL").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "DATABASE_URL must be configured",
        )
    })?;

    let jwt_secret = env::var("JWT_SECRET").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "JWT_SECRET must be configured",
        )
    })?;
    if jwt_secret.trim().len() < 32 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "JWT_SECRET must be at least 32 bytes",
        ));
    }

    let public_web_url =
        env::var("PUBLIC_WEB_URL").unwrap_or_else(|_| "http://localhost:3000".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect_lazy(&database_url)
        .map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "DATABASE_URL is invalid")
        })?;

    run_migrations(&pool).await.map_err(|err| {
        tracing::error!(error = %err, "Database migrations failed");
        std::io::Error::other("Database migrations failed")
    })?;

    let app_state = AppState::new(pool, jwt_secret, public_web_url);

    let birthday_state = app_state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(3600));
        loop {
            interval.tick().await;
            sync_birthday_notifications_all(&birthday_state).await;
        }
    });

    println!("[Familion] API server starting on http://{}:{}", host, port);
    println!(
        "[Familion] Swagger UI documentation available at http://{}:{}/swagger-ui/",
        host, port
    );

    HttpServer::new(move || {
        let cors = Cors::permissive();

        App::new()
            .wrap(from_fn(request_log::request_log))
            .wrap(cors)
            .wrap(TracingLogger::default())
            .app_data(web::Data::new(app_state.clone()))
            .configure(configure_app)
    })
    .bind((host.as_str(), port))?
    .run()
    .await
}
