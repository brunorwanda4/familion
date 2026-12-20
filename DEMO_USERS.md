# Familion Demo Users & Walkthrough Guide

Quick reference for all seeded demo accounts, families, invite codes, and report share tokens created by [`crates/api-server/src/bin/seed.rs`](crates/api-server/src/bin/seed.rs).

## Seed Commands

```bash
# Insert or update all demo records (safe to re-run anytime)
bun run seed

# Wipe and re-seed demo records from scratch
bun run seed:reset
```

---

## Demo Accounts (Password: `Demo123!`)

All 6 demo accounts share the same password: **`Demo123!`**

| Name | Phone Login | Email | Password | Locale | Roles & What to Demo |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Jean Bosco Habimana** | `+250788100001` | `bosco@familion.demo` | `Demo123!` | `rw` | `head` of `KGL1`, `treasurer` / Custodian of `HUY2`; rich Personal ledger (2 wallets, transactions, projects, loans, plans, devices); can approve Patrick's join request |
| **Diane Mukamana** | `+250788100002` | `diane@familion.demo` | `Demo123!` | `rw` | `treasurer` / Mother in `KGL1`; birthday dynamically anchored 3 days from today (`FiveDays` reminder alert showcase) + Personal MoMo wallet |
| **Eric Niyonzima** | `+250788100003` | `eric@familion.demo` | `Demo123!` | `en` | `treasurer` / Diaspora Custodian in `KGL1`, `head` of `HUY2` + Personal travel cash wallet |
| **Clarisse Uwase** | `+250788100004` | `clarisse@familion.demo` | `Demo123!` | `rw` | `contributor` / Daughter in `KGL1`; teen `jonna-kids` avatar; submits expenses and joins savings/tasks |
| **Gaspard Rukundo** | `+250788100005` | `gaspard@familion.demo` | `Demo123!` | `rw` | `observer` / Grandfather in `KGL1`; senior avatar; read-only visibility across family ledger |
| **Patrick Mugisha** | `+250788100006` | `patrick@familion.demo` | `Demo123!` | `en` | `PENDING` join request to `KGL1` and `PENDING` phone invite to `HUY2` |

> Tip: Phone login also accepts local Rwandan format (`0788100001` .. `0788100006`).

---

## Families & Invite Codes

| Family Name | Invite Code | Currency | Head / Creator | Seeded Wallets (Current Balance) |
| :--- | :--- | :--- | :--- | :--- |
| **Umuryango w'Abahire (Kigali)** | `KGL1` | `RWF` | Jean Bosco Habimana (`+250788100001`) | `Bank of Kigali Joint` (`2,730,000`), `MTN MoMo (Mama Diane)` (`590,000`), `Home Cash Envelope` (`165,000`), `Diaspora Transfer Escrow` (`1,050,000`) |
| **Urugo rw'Amahoro (Huye)** | `HUY2` | `RWF` | Eric Niyonzima (`+250788100003`) | `Huye Agribusiness MoMo` (`635,000`), `Farm Petty Cash` (`125,000`) |

### Personal Wallets Seeded

- **Jean Bosco Habimana:** `Bosco BK Salary` (`1,660,000 RWF`), `Bosco Personal MoMo` (`230,000 RWF`)
- **Diane Mukamana:** `Diane Personal MoMo` (`210,000 RWF`)
- **Eric Niyonzima:** `Eric Travel Cash` (`135,000 RWF`)

---

## Report Share Links & Zero-Login Tokens

| Type | Token | Family | Locale |
| :--- | :--- | :--- | :--- |
| `report_share_links` | `DEMOKGL1RWREPORT2026FAMILION0001` | `KGL1` | `rw` |
| `report_share_links` | `DEMOKGL1ENREPORT2026FAMILION0002` | `KGL1` | `en` |
| `report_share_links` | `DEMOHUY2RWREPORT2026FAMILION0003` | `HUY2` | `rw` |
| `zero_login_reports` | `ZERO_KGL1_MOTHER_2026_DEMO` | `KGL1` | Bilingual summary |
| `zero_login_reports` | `ZERO_HUY2_COOP_2026_DEMO` | `HUY2` | Bilingual summary |

---

## Suggested App Walkthrough Flows

1. **Multi-Family & Personal Scope Switching:** Sign in as **Jean Bosco** (`+250788100001` / `Demo123!`) to switch between **Personal**, **KGL1**, and **HUY2**.
2. **Custody Handover Approval:** Sign in as **Diane** (`+250788100002`) or **Bosco** (`+250788100001`) to inspect and confirm pending handovers alongside historical `confirmed`, `rejected`, and `cancelled` handovers.
3. **Member Onboarding & Invites:**
   - As **Bosco** (`KGL1` head), approve or decline **Patrick Mugisha**'s pending join request.
   - As **Patrick** (`+250788100006`), view the pending phone invite to **Huye (`HUY2`)**.
4. **Mother's 30-Day Report & Birthday Alert:** Open **Reports** in `KGL1` for balanced 30-day totals, and open **Notifications** to see **Diane**'s upcoming birthday alert and live activity history.
5. **Planning Board, Loans & Future Plans:** Open **Projects**, **Loans**, and **Future Plans** to demonstrate `savings`/`event`/`task` boards, `given`/`taken` loans (`active`, `repaid`, `defaulted`), and achieved vs. upcoming goals.
