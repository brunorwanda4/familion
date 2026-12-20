pub struct ApiEndpoints;

impl ApiEndpoints {
    pub const LOGIN: &'static str = "/api/v1/auth/login";
    pub const REGISTER: &'static str = "/api/v1/auth/register";
    pub const ME: &'static str = "/api/v1/auth/me";
    pub const PROFILE: &'static str = "/api/v1/auth/profile";
    pub const DEVICES: &'static str = "/api/v1/auth/devices";
    pub const DEVICE_PUSH_TOKEN: &'static str = "/api/v1/devices/push-token";
    pub const CHECK_PHONE: &'static str = "/api/v1/auth/check-phone";
    pub const GOOGLE_START: &'static str = "/api/v1/auth/google/start";
    pub const GOOGLE_LINK_START: &'static str = "/api/v1/auth/google/link/start";
    pub const GOOGLE_POLL: &'static str = "/api/v1/auth/google/poll";
    pub const GOOGLE_MOBILE_CONFIG: &'static str = "/api/v1/auth/google/mobile/config";
    pub const GOOGLE_MOBILE: &'static str = "/api/v1/auth/google/mobile";
    pub const GOOGLE_MOBILE_LINK: &'static str = "/api/v1/auth/google/mobile/link";
    pub const FAMILIES: &'static str = "/api/v1/families";
    pub const WALLETS: &'static str = "/api/v1/wallets";
    pub const CATEGORIES: &'static str = "/api/v1/categories";
    pub const TRANSACTIONS: &'static str = "/api/v1/transactions";
    pub const HANDOVERS: &'static str = "/api/v1/transactions/handovers";
    pub const PROJECTS: &'static str = "/api/v1/projects";
    pub const LOANS: &'static str = "/api/v1/loans";
    pub const PLANS: &'static str = "/api/v1/plans";
    pub const REPORTS_SUMMARY: &'static str = "/api/v1/reports/summary";
    pub const ZERO_LOGIN_REPORT: &'static str = "/api/v1/reports/zero-login";
}
