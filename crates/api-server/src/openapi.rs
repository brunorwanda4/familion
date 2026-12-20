use utoipa::{
    Modify, OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme},
};

use crate::error::LocalizedErrorResponse;
use crate::handlers::{
    auth::{self, AuthResponse, LoginPayload, RegisterPayload, UpdateLocalePayload},
    auth_google_mobile::{self, GoogleMobileAuthPayload, GoogleMobileConfigResponse},
    auth_oauth::{
        self, CheckPhonePayload, CheckPhoneResponse, GooglePollResponse, GoogleStartPayload,
        GoogleStartResponse,
    },
    categories::{
        self, CreateCategoryPayload, DeleteCategoryResponse, ListCategoriesQuery,
        UpdateCategoryPayload,
    },
    devices,
    families::{
        self, CreateFamilyRequest, CreateFamilyResponse, FamilyMemberView, FamilyWithRole,
        InviteMemberRequest, JoinFamilyRequest, JoinFamilyResponse,
    },
    family_admin::{self, UpdateMemberRoleRequest, UpdateMemberRoleResponse},
    family_requests::{self, JoinRequestActionResponse},
    profile,
    project_board::{
        self, AllocateProjectRequest, CreateProjectRequest, ListProjectsQuery, ToggleProjectRequest,
    },
    projects::{
        self, AllocatePlanRequest, AllocatePlanResponse, CreateLoanRequest, CreatePlanRequest,
        ListLoansQuery, ListPlansQuery, RepayLoanRequest, RepayLoanResponse,
    },
    push_tokens,
    releases::{
        self, CheckReleaseQuery, CheckReleaseResponse, LatestReleaseQuery, LatestReleaseResponse,
        OtaBundleResponse, PublishOtaPayload, PublishOtaResponse, PublishReleasePayload,
        PublishReleaseResponse, ReleaseMetadata,
    },
    reports::{
        self, CreateShareLinkPayload, ReportSummaryQuery, ShareLinkResponse, SummaryReportResponse,
    },
    transaction_mutations::{self, DeleteTransactionResponse, UpdateTransactionPayload},
    transactions::{
        self, CreateTransactionPayload, ListTransactionsQuery, TransactionExecutionResult,
    },
    wallets::{self, CreateWalletRequest, CustodyWalletView, ListWalletsQuery},
};
use crate::state::GoogleProfilePrefill;
use umuryango_core_domain::models::{
    CategoryKind, DeletePushTokenRequest, Family, FamilyJoinRequestView, FamilyMember, FamilyRole,
    FuturePlan, Loan, LoanDirection, LoanStatus, MoneyCategory, PendingFamilyInvite, Project,
    ProjectItemKind, ProjectStatus, PushTokenStatusResponse, RegisterDeviceRequest,
    RegisterPushTokenRequest, Transaction, TransactionType, UpdateFamilyRequest,
    UpdateProfileRequest, User, UserDeviceView, UserNotificationView, Wallet, WalletChannel,
};
use umuryango_core_domain::reporting::{CustodianWalletSummary, MothersReport};
use umuryango_core_domain::scope::LedgerScope;
use umuryango_i18n::Locale;

pub struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .description(Some("Enter your JWT token: Bearer <token>"))
                        .build(),
                ),
            );
            components.add_security_scheme(
                "admin_key",
                SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::new("X-Admin-Key"))),
            );
            components.add_security_scheme(
                "release_token",
                SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::new("X-Release-Token"))),
            );
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    paths(
        auth::register,
        auth::login,
        auth::get_me,
        auth::update_locale,
        profile::update_profile,
        profile::google_link_start,
        devices::list_devices,
        devices::register_device,
        devices::revoke_device,
        push_tokens::register_push_token,
        push_tokens::delete_push_token,
        auth_oauth::check_phone,
        auth_oauth::google_start,
        auth_oauth::google_callback,
        auth_oauth::google_poll,
        auth_google_mobile::google_mobile_config,
        auth_google_mobile::google_mobile_auth,
        auth_google_mobile::google_mobile_link,
        families::list_families,
        families::list_family_members,
        families::invite_member_by_phone,
        families::list_pending_invites,
        families::create_family,
        families::join_family,
        family_admin::update_member_role,
        family_admin::update_family,
        family_admin::remove_family_member,
        family_requests::list_my_join_requests,
        family_requests::list_family_join_requests,
        family_requests::accept_join_request,
        family_requests::decline_join_request,
        family_requests::list_user_notifications,
        family_requests::mark_notifications_read,
        wallets::list_wallets,
        wallets::create_wallet,
        categories::list_categories,
        categories::create_category,
        categories::update_category,
        categories::delete_category,
        transactions::create_transaction,
        transactions::list_transactions,
        transaction_mutations::update_transaction,
        transaction_mutations::delete_transaction,
        project_board::list_projects,
        project_board::create_project,
        project_board::allocate_project,
        project_board::toggle_project_complete,
        projects::list_loans,
        projects::create_loan,
        projects::repay_loan,
        projects::list_plans,
        projects::create_plan,
        projects::allocate_plan,
        reports::get_summary_report,
        reports::create_share_link,
        reports::get_public_report,
        releases::get_latest_release,
        releases::get_ota_bundle,
        releases::check_release,
        releases::publish_release,
        releases::publish_ota_bundle,
        releases::download_artifact,
    ),
    components(
        schemas(
            Locale,
            LocalizedErrorResponse,
            LedgerScope,
            FamilyRole,
            WalletChannel,
            CategoryKind,
            MoneyCategory,
            TransactionType,
            ProjectItemKind,
            ProjectStatus,
            LoanDirection,
            LoanStatus,
            User,
            UpdateProfileRequest,
            UpdateFamilyRequest,
            RegisterDeviceRequest,
            RegisterPushTokenRequest,
            DeletePushTokenRequest,
            PushTokenStatusResponse,
            UserDeviceView,
            Family,
            FamilyMember,
            FamilyMemberView,
            FamilyJoinRequestView,
            PendingFamilyInvite,
            UserNotificationView,
            JoinRequestActionResponse,
            Wallet,
            Transaction,
            Project,
            Loan,
            FuturePlan,
            CustodianWalletSummary,
            MothersReport,
            RegisterPayload,
            LoginPayload,
            UpdateLocalePayload,
            CheckPhonePayload,
            CheckPhoneResponse,
            GoogleStartPayload,
            GoogleStartResponse,
            GoogleProfilePrefill,
            GooglePollResponse,
            GoogleMobileConfigResponse,
            GoogleMobileAuthPayload,
            AuthResponse,
            CreateFamilyRequest,
            CreateFamilyResponse,
            InviteMemberRequest,
            JoinFamilyRequest,
            JoinFamilyResponse,
            UpdateMemberRoleRequest,
            UpdateMemberRoleResponse,
            FamilyWithRole,
            ListWalletsQuery,
            CreateWalletRequest,
            CustodyWalletView,
            ListCategoriesQuery,
            CreateCategoryPayload,
            UpdateCategoryPayload,
            DeleteCategoryResponse,
            CreateTransactionPayload,
            UpdateTransactionPayload,
            DeleteTransactionResponse,
            ListTransactionsQuery,
            TransactionExecutionResult,
            ListProjectsQuery,
            CreateProjectRequest,
            AllocateProjectRequest,
            ToggleProjectRequest,
            ListLoansQuery,
            CreateLoanRequest,
            RepayLoanRequest,
            RepayLoanResponse,
            ListPlansQuery,
            CreatePlanRequest,
            AllocatePlanRequest,
            AllocatePlanResponse,
            ReportSummaryQuery,
            CreateShareLinkPayload,
            SummaryReportResponse,
            ShareLinkResponse,
            LatestReleaseQuery,
            ReleaseMetadata,
            LatestReleaseResponse,
            CheckReleaseQuery,
            CheckReleaseResponse,
            PublishReleasePayload,
            PublishReleaseResponse,
            PublishOtaPayload,
            PublishOtaResponse,
            OtaBundleResponse,
        )
    ),
    modifiers(&SecurityAddon),
    tags(
        (name = "Auth", description = "Authentication, registration, and user locale endpoints"),
        (name = "Families", description = "Family group management, invitations, and role assignments"),
        (name = "Wallets", description = "Personal and family multi-channel custody wallets"),
        (name = "Categories", description = "Custom income and expense money categories"),
        (name = "Transactions", description = "Idempotent double-entry transactions and handovers"),
        (name = "Projects", description = "Savings projects, upcoming events/birthdays, and household tasks"),
        (name = "Loans", description = "Zero-embarrassment personal and family lending ledger"),
        (name = "Plans", description = "Future financial plans and goals"),
        (name = "Reports", description = "Mother's Reports and magic links with WhatsApp summaries"),
        (name = "Releases", description = "Over-the-Air updates, binary releases, and runtime bundles")
    ),
    info(
        title = "Familion API",
        version = "1.0.0",
        description = "Bilingual (Kinyarwanda & English) Double-Entry Custody Accounting Ledger for Rwandan Families and Diaspora."
    )
)]
pub struct ApiDoc;
