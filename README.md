# Familion

> **Multi-tenant family & personal finance accountability platform** with native English and Kinyarwanda localization, custody management, offline sync, and zero-login reporting.

---

## Highlights

- **Dual Financial Scopes:** Strictly isolate private `PERSONAL` accounts from collaborative multi-tenant `FAMILY` ledgers.
- **Custody Management & Handovers:** Transparent tracking across Bank accounts, Mobile Money (`MoMo`), and Cash custodians. Supports formal Custodian-to-Custodian handovers with dual acknowledgment.
- **Bilingual By Design (`en` & `rw`):** Complete localization in English and Kinyarwanda across user interfaces, report summaries, and backend REST API error responses (via `Accept-Language: rw | en`).
- **Zero-Login Report Portal:** Secure, tokenized web links allowing non-technical family members (e.g., parents/elders) to review family financial health and project status without passwords.
- **Multi-Platform Architecture:**
  - **Backend:** High-performance Rust (`actix-web`, `sqlx`, PostgreSQL with RLS).
  - **Desktop / Mobile:** Rust `gpui` client with local SQLite offline cache and sync queue.
  - **Web & Zero-Login Portal:** Next.js 16 (App Router, React 19, Tailwind CSS v4) powered exclusively by **Bun** (`bun --bun`) + WebAssembly bridge (`wasm-bindgen`).

---

## Repository Structure

```text
familion/
├── AGENTS.md                               # Agent instructions & 8 core operating rules
├── Cargo.toml                              # Workspace manifest (edition = "2024", resolver = "3")
├── .env.example                            # Sample configuration variables
├── docker-compose.yml                      # PostgreSQL 16 + MinIO storage setup
├── README.md                               # Project documentation
│
├── locales/                                # Fluent i18n translation files
│   ├── en.ftl                              # English translations & error catalog
│   └── rw.ftl                              # Kinyarwanda translations & error catalog
│
├── migrations/                             # PostgreSQL schema migrations (SQLx)
│   ├── 2026112301_users_and_locales.sql
│   ├── 2026112302_families_and_members.sql
│   ├── 2026112303_wallets_personal_and_custody.sql
│   ├── 2026112304_transactions_and_handovers.sql
│   ├── 2026112305_projects_loans_future_plans.sql
│   └── 2026112306_enable_rls_policies.sql
│
├── crates/                                 # Rust modular crates
│   ├── i18n/                              # Fluent-based localized catalog & message resolution
│   ├── core-domain/                       # Financial models, double-entry validation, balance calculation
│   ├── storage-local/                     # SQLite offline storage & sync queue for clients
│   ├── api-client/                        # Cross-platform HTTP/WebSocket API client
│   ├── api-server/                        # Actix-web REST API server with RLS & bilingual error middleware
│   ├── wasm-bridge/                       # WebAssembly interface for browser-side calculations
│   └── app-gpui/                          # Native desktop/mobile app powered by Zed's GPUI
│
└── web/                                    # Next.js 16 App Router web app on Bun runtime
    ├── package.json                       # Scripts configured with bun --bun
    ├── bun.lock                           # Bun lockfile
    ├── next.config.ts                     # Turbopack & WebAssembly configuration
    ├── tsconfig.json                      # TypeScript configuration with @types/bun
    └── src/
        ├── app/[locale]/                  # Locale-routed pages (en/rw)
        ├── components/                    # Reusable primitives (MothersReportCard, ScopeSwitcher, etc.)
        └── lib/                           # LedgerContext, API client & WASM loader
```

---

## Getting Started

### 1. Prerequisites
- **Rust Toolchain:** `rustc 1.80+` / `cargo` (Rust Edition 2024)
- **Bun Runtime:** `bun 1.4+` (exclusive JS/TS runtime, package manager, and test runner)
- **Docker & Docker Compose** (for PostgreSQL & MinIO)

### 2. Environment Setup
```bash
cp .env.example .env
docker compose up -d
```

### 3. Database Migrations
Run the SQLx migrations:
```bash
cargo install sqlx-cli --no-default-features --features postgres
sqlx migrate run
```

### 4. Build and Check Rust Crates
```bash
cargo check --workspace
cargo test --workspace
```

### 5. Run the Web Application with Bun
```bash
cd web
bun install
bun run dev
```

Run test suite and typechecks under Bun:
```bash
bun test
bun run typecheck
bun run build
```

Visit [http://localhost:3000/rw](http://localhost:3000/rw) for Kinyarwanda or [http://localhost:3000/en](http://localhost:3000/en) for English.

### Deploy the API to Render

The repository includes a Render Blueprint (`render.yaml`) and a multi-stage `Dockerfile` for the Rust API. Before deploying:

1. Push the repository to GitHub and create a Render PostgreSQL database in the same region as the API. Copy its **internal** connection string.
2. In Render, choose **New → Blueprint**, select this repository, and apply `render.yaml`. Provide the database connection string and the report website's origin (without a trailing slash) when prompted; update `PUBLIC_WEB_URL` later if that site is not deployed yet. Let Render generate the JWT, admin, and release secrets.
3. After the deploy succeeds, check `https://<your-api-service>.onrender.com/health`. Interactive API docs are at `/swagger-ui/`.

The API applies SQLx migrations during startup and will not become healthy if the database is unreachable or migrations fail. Google sign-in additionally needs `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, and `GOOGLE_REDIRECT_URI` configured in the Render service; use `https://<your-api-service>.onrender.com/api/v1/auth/google/callback` as the callback URL. Render's free web service has ephemeral local storage, so uploaded release artifacts are not durable across deploys; use a persistent disk or external object storage before relying on artifact hosting.

---

## Localization & Domain Concepts

| Concept | English (`en`) | Kinyarwanda (`rw`) |
| :--- | :--- | :--- |
| **Family Ledger** | Family Ledger | Igitabo cy'Umuryango |
| **Personal Scope** | Personal Finances | Imari Yanjye |
| **Custody Wallet** | Custody Wallet | Umutungo Ubitswe |
| **Handover** | Custodian Handover | Guhererekanya Umutungo |
| **Project** | Family Project | Umushinga w'Umuryango |
| **Emergency Fund** | Emergency Fund | Ikigega cy'Ubutabazi |
| **Future Plan** | Future Plan | Imigambi y'Ejo Hazaza |

---

## Security & Dual Scope Isolation

- Multi-tenant tenant boundaries are reinforced through **PostgreSQL Row Level Security (RLS)**.
- Every transaction explicitly belongs to either a `PERSONAL` user scope or a `FAMILY` shared scope.
- Custody wallets record who holds the physical cash or electronic balance (`MoMo`/Bank), requiring dual acknowledgment when transferred.
