# Progress Tracker & Roadmap — Familion

This document tracks completed milestones, in-progress tasks, and upcoming roadmap items across all components of `familion`.

> **CURRENT ACTIVE PHASE — APP ONLY (`web/` FROZEN):**
> Development is focused **exclusively on the Rust app and backend** (`crates/app-gpui`, `crates/api-server`, `crates/api-client`, `crates/core-domain`, `crates/storage-local`, `crates/i18n`, `locales/`, `migrations/`).
> **Do NOT touch, build, or add UI/features inside `web/`** until the user explicitly begins the Web phase.

> **AGENT INSTRUCTION:** On every commit, append a new entry to the Commit Log below with the commit hash, summary, and verification status.

---

## 1. Component Implementation Status

| Component | Status | Details |
| :--- | :--- | :--- |
| **`crates/i18n`** | **DONE** | Centralized JSON translation engine (`locales/en.json`, `locales/rw.json`) single source of truth shared across all layers. Compile-time embedded `OnceLock` fast dot-path lookup with fallback to English, dynamic `{placeholder}` interpolation, runtime hot-reloading for OTA bundles, domain error catalog, and automated 100% key parity & variable match tests. Derives `utoipa::ToSchema` for `Locale` and `LocalizedError`. Rust 2024 edition. |
| **`crates/core-domain`** | **DONE** | Pure domain models, mathematical assertions, dual scopes (`PERSONAL` / `FAMILY`), custody handovers, custom `MoneyCategory` (`Income` / `Expense`), Mother's Report generator, `RealtimeEvent::AppUpdateAvailable`, shared domain types (`SyncStatus`, `UserThemePrefs`). Fully compatible with `wasm32-unknown-unknown` and native targets. Rust 2024 edition. |
| **`crates/storage-local`** | **DONE** | Bundled SQLite database (`umuryango_offline.db`), cache repos (including `money_categories`), idempotent mutation `sync_queue`, theme persistence, `app_config` key-value persistence. Re-exports domain sync types. Rust 2024 edition, thiserror 2.0. |
| **`crates/api-client`** | **DONE** | Typed asynchronous HTTP client and WebSocket streaming client for Rust native apps. Rust 2024 edition. |
| **`crates/api-server`** | **DONE** | Actix-web 4 backend, Argon2id auth, JWT middleware, atomic SQLx handovers, custom money categories (`/api/v1/categories`), zero-login magic links, `FamilyHub` WebSocket broadcasting, release manifests (`/api/v1/releases`), OTA bundle serving (`/api/v1/ota`), phone-based auth, 4-char family invite codes, phone pre-invites, and interactive Swagger UI / OpenAPI 3.1 documentation via `utoipa 6.0` and `utoipa-swagger-ui 10.0` at `/swagger-ui/`. Rust 2024 edition. |
| **`crates/wasm-bridge`** | **DONE** | `cdylib` WASM export with `validate_offline_tx`, `get_localized_translation`, `translate`, `calculate_balance_breakdown`, `render_mothers_report_wasm`. Backed directly by `crates/i18n`. Rust 2024 edition. |
| **`crates/app-gpui`** | **ACTIVE (APP-ONLY PHASE)** | Unified application UI across desktop, mobile, and browser WebAssembly (`wasm32-unknown-unknown`). 100% of the interactive app screens (Auth, Onboarding, Dashboard, Transactions, Reports, Projects, Loans, Members, Settings), Android bottom `AppFooter` with slide-over sidebar, workspace navbar & command palette, custom `MoneyCategoryForm`, reusable `PhoneInput`, screen-aware persistent desktop window sizing & custom `TitleBar`, feature components, dialogs, sheets, toasts, and update banners compose shared primitives from `src/common/`. Exposes `mount_gpui_app` entry point for WebAssembly `<canvas id=\"gpui-canvas\">`. Rust 2024 edition. |
| **`web/`** | **FROZEN (NEXT PHASE — DO NOT MODIFY FOR NOW)** | Deferred until the App-Only phase is complete. Public visitor landing page (`/` or `/[locale]`), Mom's zero-login report link (`/report/[token]`), and full-screen (`100vw x 100vh`) GPUI WebAssembly host page (`/app`). Powered exclusively by **Bun 1.4+** (`bun.lock`, `bun --bun`). |
| **`migrations/`** | **DONE** | PostgreSQL migrations with schema for users, families, wallets, transactions, handovers, projects, loans, magic tokens, `app_releases`, `ota_bundles`, `family_phone_invites`, and `money_categories`. |
| **`.github/workflows`** | **DONE** | Automated cross-platform release workflow (`release.yml`) compiling Windows, Linux, macOS, and Android APK binaries with SHA-256 verification and automatic API release registration. |
| **`crates/api-server/tests`** | **DONE** | End-to-end integration tests (`e2e_offline_sync.rs`) with simulated network dropout proxy (`FaultyNetworkProxy`), verifying chronological offline sync, mid-sync dropout idempotency, custody rollback, batch recovery, and live WebSocket broadcast in `rw` and `en`. |

---

## 2. Commit Log

| Date | Commit Hash | Scope / Title | Verification Passed |
| :--- | :--- | :--- | :--- |
| **2026-11-23** | `91e231d` | `chore(repo): initial commit` | Scaffold verified |
| **2026-11-23** | `4b30e46` | `feat(domain): implement core domain and bilingual i18n` | `cargo test -p umuryango-i18n -p umuryango-core-domain` |
| **2026-11-23** | `4f32631` | `feat(api): implement actix-web backend with bilingual error handling` | `cargo check -p umuryango-api-server` |
| **2026-11-23** | `83dc617` | `feat(gpui, storage): implement offline sqlite storage and GPUI app` | `cargo test -p umuryango-storage-local -p app-gpui` |
| **2026-11-23** | `68e826b` | `feat(realtime): add websocket broadcast hub and family notifications` | `cargo test --workspace` |
| **2026-11-23** | `e8bac59` | `feat(branding): generate multi-platform icon assets from master emblem` | Multi-size icon generation script |
| **2026-11-23** | `534706d` | `feat(web, wasm-bridge): implement wasm bridge and complete Next.js bilingual web app` | `npm run build` & `cargo test --workspace` |
| **2026-11-23** | `554862e` | `docs(context): add AGENTS.md and project context guidelines` | Line count and markdown checks |
| **2026-11-23** | `1d8ec68` | `feat(mobile): add Android and mobile safe area insets support` | `cargo test --workspace` & `npm run build` |
| **2026-11-23** | `39cb7f2` | `chore(stack): upgrade to latest stable frameworks across Rust and Web` | `cargo test --workspace` (23 passed) & `bun run build` (Turbopack, Next 16, React 19) |
| **2026-11-23** | `eaa362c` | `chore(runtime): configure Bun as default JS/TS runtime and package manager` | `bun run typecheck`, `bun test`, `bun run build` |
| **2026-11-23** | `f72fd8d` | `test(sync): add E2E offline SQLite sync and network dropout integration tests` | `cargo test --workspace` (28 passed) & `bun run typecheck`, `bun test` |
| **2026-11-23** | `3ce4f57` | `feat(updater): add cross-platform auto-updates and OTA system` | `cargo test --workspace` (34 passed), `bun run typecheck`, `bun test`, `bun run build` |
| **2026-11-23** | `f40dc79` | `feat(icons): add theme-aware FontAwesome icon system across GPUI and Web` | `cargo check -p app-gpui`, `cargo test -p app-gpui` (8 passed), `bun run typecheck` |
| **2026-11-23** | `dca1559` | `feat(api): add interactive Swagger UI and OpenAPI 3.1 documentation with utoipa 6` | `cargo check -p umuryango-api-server` |
| **2026-11-23** | `3329ed5` | `fix(scripts): filter watchTargets with existsSync in dev-native` | `cargo test --workspace`, `bun run typecheck`, `bun test`, `bun run build` |
| **2026-11-23** | `8388ebb` | `fix(dev): resolve endless rebuild loop and port 8080 permission conflict` | `bun run typecheck`, `cargo check --workspace`, verified `bun run dev:all --no-web` startup |
| **2026-11-23** | `d9516da` | `fix(gpui): restore GPUI window event loop and implement app_config in storage-local` | `cargo check --workspace`, `cargo test -p umuryango-core-domain -p umuryango-storage-local`, `bun run dev:all --no-web` verified |
| **2026-11-23** | `3dfb00d` | `fix(gpui): wire interactive click listeners across all views, controls, and quick entry dialog` | `cargo check --workspace`, `cargo test -p umuryango-app`, `bun run --cwd web typecheck` |
| **2026-11-23** | `95e9bf1` | `refactor(i18n): centralize all translations into shared en.json and rw.json` | `cargo test --workspace`, `bun test`, `bun run typecheck`, `bun run build` |
| **2026-11-24** | `f1b313f` | `arch(wasm): serve GPUI WASM app on /app and keep Next.js for public visitors` | `cargo check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo check -p umuryango-app`, `bun run --cwd web build` |
| **2026-11-24** | `c737311` | `fix(app): eliminate compiler warnings across workspace and deduplicate app-gpui binary` | `cargo check --tests --all-targets` (0 warnings), `cargo test --workspace` (34 passed), `bun run typecheck`, `bun test`, `bun run build` |
| **2026-11-24** | `0fc8522` | `style(theme): update default Light/Dark palette to 10-color red primary theme` | `cargo check -p app-gpui`, `cargo test -p umuryango-storage-local -p umuryango-core-domain -p umuryango-i18n -p umuryango-app`, `bun run build` |
| **2026-11-24** | `66bd970` | `feat(gpui): add reusable input and radio components and wire interactive auth form` | Tests skipped per user request |
| **2026-11-24** | `c6aa642` | `feat(gpui): embed AppAssets icon source and refine auth password inputs and rw label` | Tests skipped per user request |
| **2026-11-25** | `eb71ca3` | `feat(gpui, api): wire live API bridge, interactive entity modals, and family member endpoints` | Tests skipped per user request |
| **2026-11-25** | `59db18c` | `feat(web): initialize shadcn UI setup and add button primitive` | Tests skipped per user request |
| **2026-11-25** | `13d9781` | `feat(web): add all shadcn UI components` | `bun run typecheck`, `bun test` (4 passed), `bun run build` |
| **2026-11-24** | `dd258be` | `feat(ui): add GPUI hooks and preset b1oaDsAa style utilities` | `cargo check -p umuryango-app` |
| **2026-11-24** | `56d4401` | `feat(ui): port shadcn direction to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `28dfc32` | `feat(ui): port shadcn separator to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `37e1622` | `feat(ui): port shadcn skeleton to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `4b11501` | `feat(ui): port shadcn spinner to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `c529373` | `feat(ui): port shadcn aspect-ratio to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `a0893c8` | `feat(ui): port shadcn kbd to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `d12803e` | `feat(ui): port shadcn label to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `24db7e7` | `feat(ui): port shadcn badge to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `03f9367` | `feat(ui): port shadcn button to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `8bca0af` | `feat(ui): port shadcn button-group to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `8b4896d` | `feat(ui): port shadcn card to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `b036043` | `feat(ui): port shadcn input to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `f970174` | `feat(ui): port shadcn textarea to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `6f4e58a` | `feat(ui): port shadcn input-group to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `4388da4` | `feat(ui): port shadcn input-otp to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `24fbfc8` | `feat(ui): port shadcn checkbox to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `2246257` | `feat(ui): port shadcn switch to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `39e7527` | `feat(ui): port shadcn radio-group to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `a610686` | `feat(ui): port shadcn slider to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `a19b5ac` | `feat(ui): port shadcn progress to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `a3e28bb` | `feat(ui): port shadcn native-select to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `2399de4` | `feat(ui): port shadcn field to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `944e9e0` | `feat(ui): port shadcn avatar to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `a49e5ad` | `feat(ui): port shadcn alert to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `979d208` | `feat(ui): port shadcn empty to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `03e25f4` | `feat(ui): port shadcn item to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `8a05b9b` | `feat(ui): port shadcn marker to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `f50c999` | `feat(ui): port shadcn toggle to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `6dd2aa2` | `feat(ui): port shadcn toggle-group to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `2d1eccc` | `feat(ui): port shadcn collapsible to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `6d4d80e` | `feat(ui): port shadcn accordion to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `d77a58a` | `feat(ui): port shadcn tabs to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `bd56b21` | `feat(ui): port shadcn breadcrumb to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `6645ac4` | `feat(ui): port shadcn pagination to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `4798089` | `feat(ui): port shadcn scroll-area to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `d816761` | `feat(ui): port shadcn resizable to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `65a27fe` | `feat(ui): port shadcn table to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `e2b8b48` | `feat(ui): port shadcn tooltip to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `2694309` | `feat(ui): port shadcn popover to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `f076a06` | `feat(ui): port shadcn hover-card to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `5bd8009` | `feat(ui): port shadcn dialog to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `8aafc90` | `feat(ui): port shadcn alert-dialog to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `99d93d9` | `feat(ui): port shadcn sheet to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `68b8c94` | `feat(ui): port shadcn drawer to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `7876e88` | `feat(ui): port shadcn select to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `67c3cd3` | `refactor(ui): split select into focused submodules under 1000-line limit` | `cargo check -p umuryango-app` |
| **2026-11-24** | `345b5c1` | `feat(ui): port shadcn dropdown-menu to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `b5081f8` | `feat(ui): port shadcn context-menu to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `d47c73d` | `feat(ui): port shadcn menubar to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `20179d4` | `feat(ui): port shadcn navigation-menu to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `b20f97c` | `feat(ui): port shadcn command to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `1aaeb30` | `feat(ui): port shadcn combobox to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `9c55f27` | `feat(ui): port shadcn toast to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `9193682` | `feat(ui): port shadcn carousel to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `e7f259c` | `feat(ui): port shadcn calendar to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `517fc31` | `feat(ui): port shadcn chart to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `28d6839` | `feat(ui): port shadcn code-block to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-24** | `f7f39e4` | `feat(ui): port shadcn attachment to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-25** | `de1e242` | `feat(ui): port shadcn bubble to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-25** | `1408392` | `feat(ui): port shadcn message to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-25** | `711a3ed` | `feat(ui): port shadcn message-scroller to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-25** | `c440e3a` | `feat(ui): port shadcn trace to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-25** | `d23283f` | `feat(ui): port shadcn questionnaire to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-25** | `44a19df` | `feat(ui): port shadcn sidebar to GPUI common` | `cargo check -p umuryango-app` |
| **2026-11-25** | `ad6a498` | `refactor(ui): split questionnaire and sidebar into submodules under 1000-line limit` | `cargo check -p umuryango-app` |
| **2026-11-25** | `5563161` | `fix(wasm): use cached Assets::new in AppAssets for wasm32 compatibility` | `cargo check -p umuryango-app` & `wasm32-unknown-unknown` |
| **2026-11-25** | `c7d731c` | `feat(branding): update multi-platform app icon and brand logos across GPUI and web` | `cargo check --workspace`, `cargo test --workspace` (47 passed), `bun run typecheck`, `bun test` (4 passed), `bun run build` |
| **2026-11-25** | `054e011` | `fix(gpui): use self-contained BrandMark asset paths in icon.rs` | `cargo check --workspace`, `cargo test -p umuryango-app` (20 passed) |
| **2026-11-25** | `146c3db` | `refactor(gpui): adopt common shadcn UI primitives across screens and components` | `cargo check --workspace`, `cargo clippy --all --workspace` (0 warnings in refactored files), `cargo test --workspace` (47 passed) |
| **2026-11-25** | `ad4b9ed` | `refactor(i18n, gpui): remove unused common tagline from locales and screens` | `cargo fmt --check`, `cargo check --workspace`, `cargo test -p umuryango-i18n -p umuryango-core-domain -p umuryango-storage-local -p umuryango-wasm-bridge -p umuryango-app` (45 passed), `bun run typecheck`, `bun test` (4 passed), `bun run build` |
| **2026-11-25** | `410bb16` | `feat(gpui): persist active screen and auth mode across app restarts` | `cargo check --workspace`, `cargo clippy --all --workspace` (0 warnings in modified files), `cargo test --workspace --lib` (38 passed; 26 in `umuryango-app` including 6 new persistence tests) |
| **2026-11-25** | `4cd4309` | `style(gpui): format common UI component modules with rustfmt` | Pure formatting (`rustfmt`) |
| **2026-11-25** | `bdabb7f` | `feat(gpui): move locale flags to assets/flags and render flags in LangToggle` | `cargo test -p umuryango-app --lib` (27 passed) |
| **2026-11-25** | `51a147b` | `feat(sidebar): wire collapsible money group, user menu, and nav locale keys` | `cargo check -p umuryango-app`, `cargo test -p umuryango-app -p umuryango-i18n` (all passed) |
| **2026-11-26** | `0f230ed` | `feat(ui): position toasts at bottom-right on large screens and top on small screens` | `cargo check --workspace`, `cargo test --workspace --lib` (43 passed), `bun run typecheck`, `bun test` (4 passed), `bun run build` |
| **2026-11-26** | `8bfc469` | `refactor(sidebar): use common DropdownMenu in user_footer` | `cargo fmt --check`, `cargo check --workspace`, `cargo clippy -p umuryango-app --all-targets`, `cargo test --lib` (42 passed), `bun run typecheck`, `bun test` (4 passed), `bun run build` |
| **2026-11-26** | `3451406` | `feat(gpui): add workspace navbar and command palette to protected layout` | `cargo fmt --check`, `cargo check --workspace`, `cargo clippy -p umuryango-app --all-targets` (0 warnings in modified files), `cargo test` (48 passed incl. i18n parity & navbar tests), `bun run typecheck`, `bun test` (4 passed), `bun run build` |
| **2026-11-27** | `d7bdcc1` | `feat(auth): make auth screen responsive on small viewports and add bilingual author footer` | `cargo check --workspace`, `cargo test -p umuryango-i18n -p umuryango-app --lib`, `bun run typecheck`, `bun test`, `bun run build` |
| **2026-11-27** | `25c7a67` | `feat(toast): auto-dismiss toasts after 10 seconds` | `cargo check -p umuryango-app`, `cargo test -p umuryango-app --lib` |
| **2026-11-27** | `c1dce08` | `style(dashboard): align KPI cards with top header badge and bottom metric stack` | `cargo check -p umuryango-app`, `cargo test -p umuryango-app --lib` |
| **2026-11-27** | `416882c` | `feat(mobile): add Android bottom AppFooter with Money switcher and slide-over sidebar` | `cargo check -p umuryango-app`, `cargo test -p umuryango-i18n -p umuryango-app --lib` |
| **2026-11-27** | `27c0169` | `feat(money): add custom income and expense category form with DB persistence` | `cargo check --workspace --all-targets`, `cargo check -p umuryango-wasm-bridge --target wasm32-unknown-unknown`, `cargo clippy` (0 warnings in modified files), `cargo test --lib` (58 passed across `i18n`, `core-domain`, `storage-local`, `wasm-bridge`, `app`), `bun run typecheck`, `bun test`, `bun run build` |
| **2026-11-27** | `475605a` | `fix(ui): anchor DialogPortal to window viewport and refine AlertDialog layout` | `cargo check -p umuryango-app --all-targets` (0 warnings), `cargo test -p umuryango-app --lib` (47 passed) |
| **2026-11-28** | `25f301d` | `feat(money): redesign transactions screen with KPIs, tabs, charts, and scoped entry modal` | `cargo check --workspace --all-targets` (0 warnings), `cargo test -p umuryango-i18n -p umuryango-app --lib` (53 passed), `bun run typecheck`, `bun test` (4 passed), `bun run build` |
| **2026-12-01** | `57a446c` | `docs(context): enforce app-only phase and freeze web edits` | Line-count check (`AGENTS.md`, `.context/` < 1,000 lines) |
| **2026-12-01** | `1b01f91` | `feat(auth,gpui): redesign rounded welcome/login/register flow and add google oauth` | `cargo fmt`, `cargo check --workspace --all-targets`, `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo test --workspace` (92 passed: 1 `api-client`, 6 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 57 `umuryango-app`, 6 `core-domain`, 7 `i18n`, 6 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines) |
| **2026-12-01** | `3f8a2cc` | `feat(ui,gpui): add reusable digits-only PhoneInput component` | `cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo clippy --workspace --all-targets` (0 warnings in modified files), `cargo test --workspace` (94 passed: 1 `api-client`, 6 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 59 `umuryango-app`, 6 `core-domain`, 7 `i18n`, 6 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines) |
| **2026-12-01** | `547a044` | `feat(auth,ui): move language and theme switcher to auth footer popover` | `cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo clippy --all --workspace --all-targets` (0 warnings in modified/added files), `cargo test --workspace` (94 passed: 1 `api-client`, 6 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 59 `umuryango-app`, 6 `core-domain`, 7 `i18n`, 6 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines) |
| **2026-12-01** | `1b8dba8` | `fix(api,dev): reload .env overrides on backend restart for oauth config` | `cargo fmt --check -- crates/api-server/src/main.rs`, `cargo check -p umuryango-api-server --all-targets --target-dir target_check`, `cargo clippy -p umuryango-api-server --all-targets --target-dir target_check` (0 warnings in `main.rs`), `cargo test -p umuryango-api-server --target-dir target_check` (14 passed: 6 `--lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`), live `POST /api/v1/auth/google/start` verified |
| **2026-12-01** | `6e4d2f8` | `feat(window): add screen-aware sizing, persistent window bounds, and custom desktop titlebar` | `cargo check -p umuryango-app`, `cargo test -p umuryango-app` (67 passed incl. 8 `window_state` tests), `cargo test -p umuryango-i18n` (7 passed incl. parity), line-count check (< 1,000 lines), `crates/app-gpui/src/common` untouched |
| **2026-12-02** | `7a63f71` | `feat(auth): add Google OAuth register redirect and 3-step onboarding` | `cargo fmt --check`, `cargo check --workspace`, `cargo check -p umuryango-app --all-targets`, `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo clippy -p umuryango-core-domain -p umuryango-api-client -p umuryango-api-server -p umuryango-app --all-targets` (0 new warnings in touched files), tests (108 passed: 1 `api-client`, 9 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 70 `umuryango-app --lib`, 6 `core-domain`, 7 `i18n`, 6 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-02** | `92ce353` | `feat(updater,auth): rebuild self-update and OTA release pipeline and add user avatar_url` | `cargo check --workspace`, `cargo test --workspace` (118 passed), line-count check (< 1,000 lines) |
| **2026-12-02** | `224fb8f` | `chore(brand): rename app to Familion and update repo URL` | `cargo check --workspace`, `cargo test --workspace` (118 passed), `bun run typecheck`, `bun test` (4 passed), `bun run build`; Android package ID `rw.umuryango.app`, keystore, DB name, and `crates/app-gpui/src/common` unchanged |
| **2026-12-02** | `dad94ce` | `feat(app-gpui): add bilingual Terms & Privacy screen and signup consent` | `cargo fmt --all`, `cargo check -p umuryango-app`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --all --workspace` (existing warnings only), line-count check (< 1,000 lines), `web/` and `crates/app-gpui/src/common` untouched |
| **2026-12-02** | `f54c8b5` | `style(theme): apply shadcn b4Fywy preset tokens to gpui theme` | `cargo check --workspace`, `cargo test --workspace` (all passed), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-02** | `722c60c` | `fix(ui): prevent Card scroll clipping and improve TermsScreen layout and UX` | `cargo check --workspace`, `cargo test --workspace` (all passed), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-02** | `daf8bfc` | `feat(ui): add ActionButton common wrapper on Button and use in TermsScreen` | `cargo check --workspace`, `cargo test --workspace` (all passed, incl. 2 `action_button` tests), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-03** | `eba5494` | `fix(auth,gpui): refine phone normalization, auth field focus, and login UI` | `cargo check --workspace` (passed prior to today's edits), line-count check (< 1,000 lines), `web/` untouched; `cargo test --workspace` skipped per user request |
| **2026-12-04** | `ae286c6` | `feat(onboarding,gpui): redesign 4-step HUD onboarding flow with role selection and share code card` | `cargo fmt --all`, `cargo check --workspace --all-targets --target-dir target_check`, `cargo clippy --workspace --all-targets --target-dir target_check` (0 warnings in touched/new files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target_check`, `cargo test --workspace -j 2 --target-dir target_check` (125 passed: 1 `api-client`, 13 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 83 `umuryango-app --lib`, 6 `core-domain`, 7 `i18n`, 6 `storage-local`, 1 `wasm-bridge`), JSON parity check (35 `onboarding` keys), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-04** | `194ea9f` | `feat(onboarding,family): use gender-based real family roles and default creator to Head` | `rustfmt --edition 2024 --check`, `cargo check --workspace -j 2 --target-dir target_check`, `cargo clippy --workspace -j 2 --target-dir target_check` (0 new warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target_check`, `cargo test --workspace -j 2 --target-dir target_check` (127 passed: 1 `api-client`, 13 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 83 `umuryango-app --lib`, 8 `core-domain`, 7 `i18n`, 6 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `30a6dfb` | `style(ui,auth): round toast corners and hide register step caption` | `rustfmt --edition 2024 --check`, `cargo check -p umuryango-app -j 2 --target-dir target_check`, `cargo test -p umuryango-app --lib -j 2 --target-dir target_check` (83 passed) |
| **2026-12-05** | `2874a74` | `feat(auth,avatar): generate age- and gender-aware DiceBear jonna avatars` | `rustfmt --edition 2024 --check`, `cargo clippy --workspace -j 4 --target-dir target_check` & `cargo clippy -p umuryango-api-server --all-targets --target-dir target_check` (0 new warnings), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target_check`, `cargo test --workspace -j 4 --target-dir target_check` (133 passed: 1 `api-client`, 18 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 84 `umuryango-app --lib`, 8 `core-domain`, 7 `i18n`, 6 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `36d66ae` | `fix(auth,onboarding): enforce gender-accurate roles and user profile sync` | `rustfmt --edition 2024 --check`, `cargo clippy --all --workspace -j 4 --target-dir target_check` (0 new warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target_check`, `cargo test --workspace -j 4 --target-dir target_check` (139 passed: 1 `api-client`, 19 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 89 `umuryango-app --lib`, 8 `core-domain`, 7 `i18n`, 6 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `b4ac31f` | `feat(dashboard): redesign scope-aware mobile & bento dashboard with reusable cards` | `cargo fmt --all -- --check`, `cargo clippy -p umuryango-app --all-targets` (0 warnings in touched/new files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, tests (134 passed: 92 `umuryango-app --lib`, 19 `umuryango-api-server --lib`, 8 `umuryango-core-domain`, 7 `umuryango-i18n` incl. parity, 6 `umuryango-storage-local`, 1 `umuryango-api-client`, 1 `umuryango-wasm-bridge`), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `6b5e5c9` | `feat(money): redesign scoped mobile & desktop Money tabs and recurring rules` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy -p umuryango-app -p umuryango-core-domain -p umuryango-storage-local --all-targets` (0 new warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo test --workspace` (143 passed: 1 `api-client`, 19 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 92 `umuryango-app --lib`, 8 `core-domain`, 7 `i18n` incl. parity, 7 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `91189a3` | `fix(ci): resolve unrecognized VERSION expression in release-ota workflow` | `yaml.safe_load` & expression audit on `.github/workflows/release-ota.yml`, `cargo check --workspace`, `cargo test --workspace` (143 passed: 1 `api-client`, 19 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 92 `umuryango-app --lib`, 8 `core-domain`, 7 `i18n`, 7 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `071ae95` | `chore(brand): rename binary, scripts, workflows, and identifiers to Familion` | `rustfmt --edition 2024 --check` (17 edited Rust files), `cargo check --workspace --all-targets`, `cargo test --workspace` (146 passed), `node --check` (scripts/*.js), line-count check (< 1,000 lines); Android package ID `rw.umuryango.app`, keystore, crate package names, `web/`, and `crates/app-gpui/src/common` untouched |
| **2026-12-05** | `a6d4e5f` | `feat(settings): implement grouped mobile-first settings hub and profile/family/device management` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets` (0 warnings in touched/new files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo test --workspace` (148 passed), i18n parity check (903 keys), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `4d382cb` | `feat(settings): use PhoneInput, DOB selects, binary radio gender in profile and simplify appearance` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy -p umuryango-app -p umuryango-i18n --all-targets` (0 warnings in modified files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, tests (149 passed: 95 `umuryango-app --lib`, 22 `umuryango-api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 8 `umuryango-core-domain`, 7 `umuryango-i18n` incl. parity, 7 `umuryango-storage-local`, 1 `umuryango-api-client`, 1 `umuryango-wasm-bridge`), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `28a2e6c` | `feat(theme,settings): apply dynamic b4Fywy radius scale and appearance selector` | `rustfmt --edition 2024 --check` (all edited `.rs` files), `cargo check --workspace`, `cargo clippy -p umuryango-app -p umuryango-core-domain -p umuryango-i18n --all-targets` (0 new warnings), `cargo test --workspace` (149 passed: 1 `api-client`, 22 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 95 `umuryango-app --lib`, 8 `core-domain`, 7 `i18n` incl. parity, 7 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `7fe88ea` | `feat(settings): show user avatar in profile row and remove duplicate header card` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo clippy -p umuryango-app --all-targets` (0 warnings in `settings/`), tests (149 passed: 95 `umuryango-app --lib`, 22 `umuryango-api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 8 `umuryango-core-domain`, 7 `umuryango-i18n` incl. parity, 7 `umuryango-storage-local`, 1 `umuryango-api-client`, 1 `umuryango-wasm-bridge`), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `e3d3168` | `feat(families,notifications): add phone-only invites, join requests, and realtime notifications` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets --target-dir target_check`, `cargo clippy --all --workspace --all-targets --target-dir target_check` (0 warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target_check`, `cargo test --all --workspace --target-dir target_check` (152 passed: 1 `api-client`, 22 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 97 `umuryango-app --lib`, 5 `core-domain --lib`, 4 `financial_tests`, 4 `i18n --lib`, 3 `locale_parity`, 7 `storage-local`, 1 `wasm-bridge`), locale parity (928 keys each), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `7b670e6` | `feat(quick-entry): add MoneyInput, clickable BalanceHeroCard, inline dropdown creation, and admin wallet controls` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets --target-dir target_check`, `cargo clippy --workspace --all-targets --target-dir target_check` (0 new warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target_check`, `cargo test --workspace --target-dir target_check` (156 passed: 1 `api-client`, 22 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 101 `umuryango-app --lib`, 5 `core-domain --lib`, 4 `financial_tests`, 4 `i18n --lib`, 3 `locale_parity`, 7 `storage-local`, 1 `wasm-bridge`), locale parity (934 keys each), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-05** | `672c5f2` | `feat(notifications): replace drawer with page and persist family activity alerts` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets --target-dir target_check`, `cargo clippy --workspace --all-targets --target-dir target_check` (0 warnings in touched/new files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target_check`, `cargo test --workspace --target-dir target_check` (160 passed: 1 `api-client`, 22 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 104 `umuryango-app --lib`, 6 `core-domain --lib`, 4 `financial_tests`, 4 `i18n --lib`, 3 `locale_parity`, 7 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines across all 28 files), `web/` untouched |
| **2026-12-05** | `45cd2b8` | `feat(notifications): replace page header bell with notification settings shortcut` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets --target-dir target_check`, `cargo clippy -p umuryango-app --all-targets --target-dir target_check` (0 warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target_check`, `cargo test --workspace --target-dir target_check` (160 passed), line-count check (`navbar.rs` 977, `notifications.rs` 270), `web/` untouched |
| **2026-12-05** | `10ea3d3` | `feat(projects): build unified savings, events, and tasks planning board` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets --target-dir target_check`, `cargo clippy --workspace --all-targets --target-dir target_check` (0 new warnings in touched/new files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target_check`, `cargo test --workspace --target-dir target_check` (163 passed: 1 `api-client`, 22 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 107 `umuryango-app --lib`, 6 `core-domain --lib`, 4 `financial_tests`, 4 `i18n --lib`, 3 `locale_parity`, 7 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines across all 47 files), `web/` untouched |
| **2026-12-05** | `5d58343` | `fix(ci): repair Android APK release workflow` | Parsed both GitHub Actions YAML files; `cargo check --workspace`; `cargo test --workspace`; fixed Linux Fontconfig dependency, Android manifest selection/SDK setup, and manual release version/tag selection |
| **2026-12-05** | `2cf269c` | `fix(ci): initialize Android SDK command-line tools` | Parsed both GitHub Actions YAML files and `git diff --check`; configured Android SDK setup without deprecated `tools` package so `sdkmanager` is available |
| **2026-12-05** | `b4f0f20` | `fix(ci): stage generated Android launcher icons` | Parsed both GitHub Actions YAML files and `git diff --check`; stage build-generated mipmap resources before APK packaging |
| **2026-12-05** | `eeae83e` | `fix(ci): configure Android NDK cross compiler` | Parsed both GitHub Actions YAML files and `git diff --check`; configure NDK clang, archiver, and Cargo target linker |
| **2026-12-05** | `a1747df` | `feat(projects): add calendar date picker and task hour/minute time inputs` | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --target-dir target_check -j 2` (0 new warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target_check`, workspace tests (165 passed: 1 `api-client`, 8 `core-domain --lib`, 4 `financial_tests`, 4 `i18n --lib`, 3 `locale_parity`, 7 `storage-local`, 1 `wasm-bridge`, 107 `umuryango-app --lib`, 22 `umuryango-api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`), line-count check (< 1,000 lines across all 20 files), `web/` untouched |
| **2026-12-06** | `2142de3` | `feat(deploy): configure API for Render` | `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --all --workspace` (passed with existing warnings), `cargo test -p umuryango-api-server` (32 passed), `cargo build --release -p umuryango-api-server`, Render YAML parsed; Docker image build unavailable because Docker daemon is stopped |
| **2026-12-06** | `9aa17bf` | `feat(deploy): add Neon production env template` | `.env.production.example` keys verified; `.env.production` ignore rule checked; Render YAML parsed; `git diff --check` |
| **2026-12-06** | `90b85ec` | `fix(api): serve docs at /api/docs` | `rustfmt --edition 2024`, `cargo test -p umuryango-api-server` (33 passed), `cargo clippy -p umuryango-api-server --all-targets` (passed with existing warnings); redirect and Swagger UI route integration test |
| **2026-12-06** | `81d268f` | `feat(settings): add inline create or join family card in family settings` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo clippy -p umuryango-app --all-targets -j 1` (0 new warnings in touched/new files), workspace tests (169 passed: 109 `umuryango-app --lib`, 24 `umuryango-api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 8 `umuryango-core-domain --lib`, 4 `financial_tests`, 4 `umuryango-i18n --lib`, 3 `locale_parity`, 7 `umuryango-storage-local --lib`, 1 `umuryango-api-client --lib`, 1 `umuryango-wasm-bridge --lib`), line-count check (< 1,000 lines across all 15 files), `web/` untouched |
| **2026-12-06** | `e95416c` | `feat(quick-entry): lock hero tile forms, use FloatingInput, and remove top stripe` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy -p umuryango-app --all-targets` (0 warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown` (0 warnings in touched files), `cargo test --workspace -j 2` (170 passed: 1 `api-client`, 24 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 110 `umuryango-app --lib`, 8 `core-domain --lib`, 4 `financial_tests`, 4 `i18n --lib`, 3 `locale_parity`, 7 `storage-local --lib`, 1 `wasm-bridge`), line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-06** | `1724e0d` | `fix(quick-entry): use modal_title_label for FloatingInput label` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy -p umuryango-app --all-targets` (0 warnings in `quick_entry.rs`), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo test --workspace -j 2` (172 passed: 1 `api-client`, 25 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 110 `umuryango-app --lib`, 8 `core-domain --lib`, 4 `financial_tests`, 4 `i18n --lib`, 3 `locale_parity`, 8 `storage-local --lib`, 1 `wasm-bridge`), line-count check (< 1,000 lines: `quick_entry.rs` 933), `web/` untouched |
| **2026-12-06** | `460cdb9` | `fix(storage): create idx_projects_scope after legacy table upgrade` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy -p umuryango-storage-local -p umuryango-app --all-targets` (0 warnings in `storage-local` & `main.rs`), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo test --workspace -j 2` (172 passed, incl. `test_legacy_projects_table_upgrade_preserves_app_config_and_creates_scope_index`), line-count check (< 1,000 lines: `db.rs` 333, `lib.rs` 415, `main.rs` 79), `web/` untouched |
| **2026-12-06** | `5e40fd0` | `feat(projects,notifications): add default family birthday events and staged advance reminders` | `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy -p umuryango-app --all-targets` (0 warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo test --workspace -j 2` (182 passed) & `cargo test -p umuryango-app --lib` (116 passed), line-count check (< 1,000 lines across all `.rs`/`.sql` files), `web/` untouched |
| **2026-12-06** | `1a935e0` | `feat(ui,modals): switch entity, plan, and project modal text inputs to FloatingInput` | `rustfmt --edition 2024 --check`, `cargo check --workspace --all-targets`, `cargo clippy -p umuryango-app --all-targets` (0 warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo test -p umuryango-app --lib` (116 passed), line-count check (< 1,000 lines: 131, 583, 551), `web/` untouched |
| **2026-12-06** | `105a019` | `feat(ui,modals): use MoneyInput and outlined Textarea across entity and plan modals` | `rustfmt --edition 2024 --check`, `cargo check --workspace --all-targets`, `cargo clippy -p umuryango-app --all-targets` (0 warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo test -p umuryango-app --lib` (116 passed), line-count check (< 1,000 lines: 177, 154, 599, 550), `web/` untouched |
| **2026-12-06** | `964d5a2` | `feat(loans,ui): switch loan direction selector to RadioGroup` | `rustfmt --edition 2024 --check`, `cargo check --workspace --all-targets`, `cargo clippy -p umuryango-app --all-targets` (0 warnings in `entity_modals.rs`), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo test -p umuryango-app --lib` (116 passed), line-count check (599 lines), `web/` untouched |
| **2026-12-06** | `ffd2b85` | `feat(mobile,updater): build arm64 Android APK and GitHub self-update OTA pipeline` | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets` (0 warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo test --workspace` (182 passed: 1 `api-client`, 26 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 116 `umuryango-app --lib`, 11 `core-domain --lib`, 4 `financial_tests`, 4 `i18n --lib`, 3 `locale_parity`, 8 `storage-local --lib`, 1 `wasm-bridge`), `cargo ndk -t arm64-v8a build --release -p umuryango-mobile` (0 warnings), `bun scripts/build-release.js android` (`dist/familion-android-arm64.apk`), `bun run scripts/generate-release-manifest.js`, line-count check (< 1,000 lines), `web/` untouched |
| **2026-12-06** | `d8ad007` | `fix(ui,gpui): preserve natural casing on form labels` | `rustfmt --edition 2024 --check`, `cargo check --workspace --all-targets`, `cargo clippy -p umuryango-app --all-targets` (0 new warnings), `cargo test -p umuryango-app --lib` (118 passed), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, line-count check (178, 574, 924), `web/` untouched |
| **2026-12-06** | `d470363` | `feat(seed): add idempotent full-schema demo accounts and family seeder` | `cargo fmt -p umuryango-api-server -- --check`, `cargo clippy -p umuryango-api-server --all-targets --target-dir target_check` (0 warnings in seed files), `cargo test -p umuryango-api-server --target-dir target_check` (38 passed: 30 `--lib` incl. 4 `seed::tests`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`), `bun run seed:reset` & `bun run seed` verified across all 19 PostgreSQL tables, line-count check (< 1,000 lines: 107..812), `web/` untouched |
| **2026-12-06** | `e5172b1` | `docs(seed): add DEMO_USERS.md quick reference` | Line-count check (69 lines), pure ASCII / zero-emoji check, `web/` untouched |
| **2026-12-06** | `8df9df8` | `feat(offline): cache avatars, family state, and seamless offline sync` | `cargo fmt --all -- --check`, `cargo clippy -p umuryango-app -p umuryango-api-client -p umuryango-storage-local --all-targets` (0 warnings in touched/new `app-gpui` & `storage-local` files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown`, `cargo test --workspace` (193 passed: 1 `api-client`, 30 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 120 `umuryango-app --lib`, 11 `core-domain --lib`, 4 `financial_tests`, 4 `i18n --lib`, 3 `locale_parity`, 11 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines across all 29 files), `web/` untouched |
| **2026-12-06** | `e39ce14` | `feat(money): add All and Categories sub-tabs under Cash Flow` | `cargo fmt --all -- --check`, `cargo clippy -p umuryango-app -p umuryango-i18n --all-targets --target-dir target/agent-check` (0 warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target/agent-check`, `cargo test --workspace --target-dir target/agent-check` (194 passed: 1 `api-client`, 30 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 121 `umuryango-app --lib`, 11 `core-domain --lib`, 4 `financial_tests`, 4 `i18n --lib`, 3 `locale_parity`, 11 `storage-local`, 1 `wasm-bridge`), line-count check (< 1,000 lines across all 9 `.rs` files), `web/` untouched |
| **2026-12-06** | `6ad5ea0` | `fix(mobile): remove duplicate ndk_context init causing silent Android startup exit` | `cargo fmt --all -- --check`, `cargo clippy --all-targets --workspace` (0 warnings in `umuryango-mobile`), `cargo ndk -t arm64-v8a --platform 26 clippy -p umuryango-mobile --all-targets` (0 warnings in `umuryango-mobile`), `cargo test --workspace` (193 passed: 1 `api-client`, 30 `api-server --lib`, 5 `e2e_offline_sync`, 3 `realtime_integration_test`, 120 `umuryango-app --lib`, 11 `core-domain --lib`, 4 `financial_tests`, 4 `i18n --lib`, 3 `locale_parity`, 11 `storage-local`, 1 `wasm-bridge`), `bun run scripts/build-release.js apk` (`dist/familion-android-arm64.apk` rebuilt & verified via `apksigner`, `aapt2`, `llvm-readelf`, `dexdump`), line-count check (< 1,000 lines across all 7 modified files), `web/` untouched (on-device run pending USB/emulator) |
| **2026-12-06** | `1101825` | `refactor(money): merge All cash flow ledger and unified Categories table in one view` | `cargo fmt --all -- --check`, `cargo clippy -p umuryango-app -p umuryango-i18n --all-targets --target-dir target/agent-check` (0 warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target/agent-check`, `cargo test --workspace --target-dir target/agent-check` (all workspace suites passed; `umuryango-app --lib` 123 passed, `core-domain` 11 + 4, `i18n` 4 + 3 incl. parity, `storage-local` 11, `wasm-bridge` 1), line-count check (< 1,000 lines across all 9 `.rs` files), `web/` untouched |
| **2026-12-06** | `efcc082` | `feat(money): split Cash Flow into Cash Flow ledger and unified Categories tabs` | `cargo fmt --all -- --check`, `cargo clippy -p umuryango-app -p umuryango-i18n --all-targets --target-dir target/agent-check` (0 warnings in touched files), `cargo +nightly check -p umuryango-app --no-default-features --target wasm32-unknown-unknown --target-dir target/agent-check`, `cargo test -p umuryango-i18n --target-dir target/agent-check` (4 + 3 incl. parity), `cargo test -p umuryango-app --target-dir target/agent-check` (131 passed), `cargo test --workspace --target-dir target/agent-check` (all passed), line-count check (264..878 lines, < 1,000), `web/` untouched |

---

## 3. shadcn/ui (`--preset b1oaDsAa` / `base-sera`) → GPUI `common/` Porting Checklist

### A. Hooks & Style Utilities
- [x] `web/src/hooks/use-mobile.ts` → `crates/app-gpui/src/hooks/use_mobile.rs` (`Breakpoint::Mobile | Tablet | Desktop`, `is_mobile(window)`, `observe_viewport`)
- [x] `web/src/lib/utils.ts` → `crates/app-gpui/src/common/utils.rs` (`PresetRadius`, `PresetSpacing`, `PresetTokens`, `StyleComposeExt`, focus/invalid/surface shadow builders)
- [x] `web/src/hooks/use-highlighted-code.ts` & `web/src/lib/highlighter.tsx` → **Skipped (Documented):** Zero installed components in `web/src/components/ui/` (including `code-block.tsx`) and zero Familion views import or depend on Shiki syntax highlighting; omitted per Rule 1 (Zero Dead Code).

### B. All 63 Components (`web/src/components/ui/*.tsx` → `crates/app-gpui/src/common/*.rs`)
- [x] 01. `direction.tsx` → `direction.rs`
- [x] 02. `separator.tsx` → `separator.rs`
- [x] 03. `skeleton.tsx` → `skeleton.rs`
- [x] 04. `spinner.tsx` → `spinner.rs`
- [x] 05. `aspect-ratio.tsx` → `aspect_ratio.rs`
- [x] 06. `kbd.tsx` → `kbd.rs`
- [x] 07. `label.tsx` → `label.rs`
- [x] 08. `badge.tsx` → `badge.rs`
- [x] 09. `button.tsx` → `button.rs`
- [x] 10. `button-group.tsx` → `button_group.rs`
- [x] 11. `card.tsx` → `card.rs`
- [x] 12. `input.tsx` → `input.rs`
- [x] 13. `textarea.tsx` → `textarea.rs`
- [x] 14. `input-group.tsx` → `input_group.rs`
- [x] 15. `input-otp.tsx` → `input_otp.rs`
- [x] 16. `checkbox.tsx` → `checkbox.rs`
- [x] 17. `switch.tsx` → `switch.rs`
- [x] 18. `radio-group.tsx` → `radio_group.rs`
- [x] 19. `slider.tsx` → `slider.rs`
- [x] 20. `progress.tsx` → `progress.rs`
- [x] 21. `native-select.tsx` → `native_select.rs`
- [x] 22. `field.tsx` → `field.rs`
- [x] 23. `avatar.tsx` → `avatar.rs`
- [x] 24. `alert.tsx` → `alert.rs`
- [x] 25. `empty.tsx` → `empty.rs`
- [x] 26. `item.tsx` → `item.rs`
- [x] 27. `marker.tsx` → `marker.rs`
- [x] 28. `toggle.tsx` → `toggle.rs`
- [x] 29. `toggle-group.tsx` → `toggle_group.rs`
- [x] 30. `collapsible.tsx` → `collapsible.rs`
- [x] 31. `accordion.tsx` → `accordion.rs`
- [x] 32. `tabs.tsx` → `tabs.rs`
- [x] 33. `breadcrumb.tsx` → `breadcrumb.rs`
- [x] 34. `pagination.tsx` → `pagination.rs`
- [x] 35. `scroll-area.tsx` → `scroll_area.rs`
- [x] 36. `resizable.tsx` → `resizable.rs`
- [x] 37. `table.tsx` → `table.rs`
- [x] 38. `tooltip.tsx` → `tooltip.rs`
- [x] 39. `popover.tsx` → `popover.rs`
- [x] 40. `hover-card.tsx` → `hover_card.rs`
- [x] 41. `dialog.tsx` → `dialog.rs`
- [x] 42. `alert-dialog.tsx` → `alert_dialog.rs`
- [x] 43. `sheet.tsx` → `sheet.rs`
- [x] 44. `drawer.tsx` → `drawer.rs`
- [x] 45. `select.tsx` → `select/mod.rs`
- [x] 46. `dropdown-menu.tsx` → `dropdown_menu/mod.rs`
- [x] 47. `context-menu.tsx` → `context_menu.rs`
- [x] 48. `menubar.tsx` → `menubar.rs`
- [x] 49. `navigation-menu.tsx` → `navigation_menu.rs`
- [x] 50. `command.tsx` → `command.rs`
- [x] 51. `combobox.tsx` → `combobox.rs`
- [x] 52. `toast.tsx` → `toast.rs`
- [x] 53. `carousel.tsx` → `carousel.rs`
- [x] 54. `calendar.tsx` → `calendar.rs`
- [x] 55. `chart.tsx` → `chart.rs`
- [x] 56. `code-block.tsx` → `code_block.rs`
- [x] 57. `attachment.tsx` → `attachment.rs`
- [x] 58. `bubble.tsx` → `bubble.rs`
- [x] 59. `message.tsx` → `message.rs`
- [x] 60. `message-scroller.tsx` → `message_scroller.rs`
- [x] 61. `trace.tsx` → `trace.rs`
- [x] 62. `questionnaire.tsx` → `questionnaire/mod.rs`
- [x] 63. `sidebar.tsx` → `sidebar/mod.rs`
