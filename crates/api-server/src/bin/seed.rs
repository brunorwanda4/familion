use std::env;
use std::process::ExitCode;

use sqlx::postgres::PgPoolOptions;
use umuryango_api_server::run_migrations;
use umuryango_api_server::seed::{
    DEMO_PASSWORD, SHARE_TOKEN_HUY2_RW, SHARE_TOKEN_KGL1_EN, SHARE_TOKEN_KGL1_RW, SeedOptions,
    ZERO_TOKEN_HUY2, ZERO_TOKEN_KGL1, run_seed,
};

#[tokio::main]
async fn main() -> ExitCode {
    dotenvy::dotenv_override().ok();

    let reset = env::args().any(|arg| arg == "--reset");

    let Ok(database_url) = env::var("DATABASE_URL") else {
        eprintln!("Error: DATABASE_URL must be configured in environment or .env");
        return ExitCode::FAILURE;
    };

    let pool = match PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
    {
        Ok(pool) => pool,
        Err(err) => {
            eprintln!("Error: failed to connect to PostgreSQL: {err}");
            return ExitCode::FAILURE;
        }
    };

    if let Err(err) = run_migrations(&pool).await {
        eprintln!("Error: failed to run database migrations: {err}");
        return ExitCode::FAILURE;
    }

    match run_seed(&pool, SeedOptions { reset }).await {
        Ok(report) => {
            println!("Familion database seed completed (reset={reset}).");
            println!("------------------------------------------------------------");
            println!("users:                          {}", report.users);
            println!("families:                       {}", report.families);
            println!("family_members:                 {}", report.family_members);
            println!(
                "family_phone_invites:           {}",
                report.family_phone_invites
            );
            println!(
                "family_join_requests:           {}",
                report.family_join_requests
            );
            println!("wallets:                        {}", report.wallets);
            println!(
                "money_categories:               {}",
                report.money_categories
            );
            println!("transactions:                   {}", report.transactions);
            println!(
                "custody_handovers:              {}",
                report.custody_handovers
            );
            println!("projects:                       {}", report.projects);
            println!("loans:                          {}", report.loans);
            println!("future_plans:                   {}", report.future_plans);
            println!(
                "user_notifications:             {}",
                report.user_notifications
            );
            println!(
                "birthday_notification_dispatches: {}",
                report.birthday_notification_dispatches
            );
            println!("user_devices:                   {}", report.user_devices);
            println!(
                "report_share_links:             {}",
                report.report_share_links
            );
            println!(
                "zero_login_reports:             {}",
                report.zero_login_reports
            );
            println!("app_releases:                   {}", report.app_releases);
            println!("ota_bundles:                    {}", report.ota_bundles);
            println!("------------------------------------------------------------");
            println!("Demo Password (all accounts):   {DEMO_PASSWORD}");
            println!("Family Invite Codes:            KGL1 (Abahire Kigali), HUY2 (Amahoro Huye)");
            println!(
                "Share Report Tokens:            {SHARE_TOKEN_KGL1_RW}, {SHARE_TOKEN_KGL1_EN}, {SHARE_TOKEN_HUY2_RW}"
            );
            println!("Zero-Login Report Tokens:       {ZERO_TOKEN_KGL1}, {ZERO_TOKEN_HUY2}");
            println!("------------------------------------------------------------");
            for acc in &report.accounts {
                println!(
                    "  {} | phone: {} | email: {} | locale: {} | {}",
                    acc.full_name, acc.phone, acc.email, acc.locale, acc.role_summary
                );
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("Error: database seed failed: {err}");
            ExitCode::FAILURE
        }
    }
}
