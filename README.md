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

### Windows Desktop Build & Installer
Requires **Windows 10+ (x64)** and **Inno Setup 6**:
```powershell
winget install -e --id JRSoftware.InnoSetup
```

Build the release binary, Windows installer (`installer/output/familion-<version>-windows-setup.exe`), and optional portable ZIP (`installer/output/familion-<version>-windows-portable.zip`):
```powershell
.\installer\build.ps1
.\installer\build.ps1 -Portable
```

The installer configures a per-user installation under `%LOCALAPPDATA%\Programs\Familion` without UAC prompts and optionally removes `%APPDATA%\familion` on interactive uninstall.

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

### Deploy the API to Render with Neon

The repository includes a Render Blueprint (`render.yaml`), a multi-stage `Dockerfile`, and a safe environment template (`.env.production.example`). Keep real secrets in Render's Environment settings, not in Git.

1. **Rotate the Neon password first.** The database credential shared in chat should be treated as exposed. In Neon Console, reset the role password, then use **Connect** to copy a fresh pooled connection string. Keep `sslmode=require`; remove `channel_binding=require`, which SQLx 0.8 does not recognize. Set the fresh URL as `DATABASE_URL`.
2. **Push the repository to GitHub.** Render deploys from the connected branch.
3. **Create the service.** In Render, choose **New → Blueprint**, select this repository and branch, then apply `render.yaml`. Set `DATABASE_URL`, `PUBLIC_WEB_URL` (the report website origin, no trailing slash), and `PUBLIC_BASE_URL` (the API's `onrender.com` URL). You do not need a Render-hosted database; the service uses Neon.
4. **Use generated secrets.** `render.yaml` generates `JWT_SECRET`, `ADMIN_SECRET`, and `RELEASE_TOKEN`. Find or rotate them under the Render service's **Environment** page. Do not paste them into the example file or commit them.
5. **Deploy and verify.** When the deploy is healthy, open `https://<your-api-service>.onrender.com/health`; interactive API docs are at `/api/docs/`. `/api/docs` redirects to the UI, and the old `/swagger-ui` path redirects there too.

Google sign-in is optional. Create an OAuth client in Google Cloud Console under **APIs & Services → Credentials**, then set its client ID and secret in Render. Add `https://<your-api-service>.onrender.com/api/v1/auth/google/callback` as an authorized redirect URI. Render provides `PORT` automatically. Its free web service has ephemeral local storage, so uploaded release artifacts are not durable across deploys; use a persistent disk or external object storage before relying on artifact hosting.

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
