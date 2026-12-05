pub mod auth;
pub mod client;
pub mod dto;
pub mod endpoints;
pub mod family_requests;
pub mod realtime;
pub mod settings;

pub use auth::{
    AuthSession, CheckPhoneRequest, CheckPhoneResponse, GooglePollResponse, GoogleProfilePrefill,
    GoogleStartRequest, GoogleStartResponse,
};
pub use client::{ApiClient, ApiClientError, FamilionApiClient};
pub use dto::{
    AuthResponse, CreateCategoryRequest, CreateFamilyRequest, CreateFamilyResponse,
    CreateLoanRequest, CreatePlanRequest, CreateProjectRequest, CreateTransactionRequest,
    CreateWalletRequest, CustodyWalletView, DeleteTransactionResponse, JoinFamilyRequest,
    JoinFamilyResponse, LoginRequest, RegisterRequest, ShareLinkResponse,
    TransactionExecutionResult, UpdateCategoryRequest, UpdateTransactionRequest,
};
pub use endpoints::ApiEndpoints;
pub use realtime::{RealtimeClient, RealtimeEvent, RealtimeHandle};
