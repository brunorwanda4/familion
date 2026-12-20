# Auto-capture MoMo and bank SMS as income/expense (Android) — v2

## Goal
After you pay or receive money with **MTN MoMo (`M-Money`)** or a bank such as **Zigama CSS**, the Android app reads the transaction SMS on the phone and shows one notification:

```
Familion · MTN MoMo
Expense 14,400 RWF → DAY TO DAY
[ Personal ]  [ Family ]  [ Ignore ]
```

**Personal** or **Family** opens the existing Income/Expense form, pre-filled in that scope. You choose a category and tap **Save**. **Ignore** dismisses the message. Nothing is saved without your confirmation.

Changes from v1:
- **The parsers are built from your real messages** (fixtures below), not guesses.
- **Transfers between your own wallets are detected.** MoMo → Zigama, or Zigama → MoMo, becomes **one Handover** instead of an expense plus an income.
- **APK only (no Play Store).** The code goes in the normal `main` Android source set. There is no Play stub and no Play declaration.

---

## User Review Required

> [!IMPORTANT]
> **Raw SMS text never leaves the phone.** Messages are parsed on the device. Only the transaction you confirm is saved and synced, through the existing `submit_quick_entry` path. **No backend, API, or migration changes are needed.**

> [!IMPORTANT]
> **Only senders you turn on are read** (`M-Money` and `Zigama CSS` by default). Any other SMS (from people, OTPs, promotions) is skipped immediately, without being parsed or stored.

> [!NOTE]
> **Airtel Money, BK, Equity, and I&M have no samples yet.** They are included as built-in senders and use the **generic keyword parser** (received/credited → income; payment/transfer/debited/withdrawn → expense). Whenever you send me real samples from them, I'll add a dedicated parser in about one commit. The same applies to any sender you add yourself.

---

## Open Questions

> [!NOTE]
> **Fees (not answered yet).** For `Your transfer of 500.00 RWF … Service fee: RWF20`, my default is to record **520 RWF** (amount + fee), so the wallet balance matches the bank, and to write `Fee 20 RWF` in the description. Reply "amount only" if you'd rather record 500.

---

## What the real messages tell the parser

| # | Sender | Real message (shortened) | Result |
|---|---|---|---|
| 1 | M-Money | `TxId:32682246553*S*Your payment of 14,400 RWF to DAY TO DAY 025044 was completed at 2026-12-17 17:54:37. Balance: 43,294 RWF. Fee 0 RWF.*EN#` | **Expense** 14,400 · to `DAY TO DAY` · code `025044` · ref `32682246553` · fee 0 · balance 43,294 |
| 2 | M-Money | `TxId:32598457791*S*Your payment of 1,500 RWF to Esperance 366881 was completed…` | **Expense** 1,500 · to `Esperance` |
| 3 | M-Money | `You have received 114000 RWF from HAGENIMANA BON CARREL (*********054) at 2026-12-14 13:29:25 . Balance:118214 RWF. FT Id: 32608346033.` | **Income** 114,000 · from `HAGENIMANA BON CARREL` · ref `32608346033` |
| 4 | M-Money | `*164*S*Y'ello, A transaction of 2000 RWF by Voice Pack … was completed at 2026-12-13 20:23:29.` | **Expense** 2,000 · `Voice Pack…` · category hint **Airtime / Communication** |
| 5 | M-Money | `TransactionId: 32678907272 Your payment of 60000 RWF to Bruno Happy Heart RWANDA at Zigama CSS with token and ET Id: SUCCESSFUL at 2026-12-17T15:51:04.120+02:00.Fee : 20 RWF. Balance 57694 RWF.` | Expense 60,000 to **own name at Zigama CSS** · ref `32678907272` · fee 20 → **Transfer MoMo → Zigama** |
| 6 | Zigama CSS | `Dear Bruno Happy Heart RWANDA You have received RWF 60000 from Bruno Happy Heart RWANDA ********7274 New Balance: RWF 60022 Reference: 32678907272.` | Income 60,000 · **same ref as #5** → merged into the transfer from #5 (no second notification) |
| 7 | M-Money | `You have received 147544 RWF from Bruno Happy Heart RWANDA (*********915) on your mobile money account at … Message from Sender:…,AcctId:XXXX653,FSP:Zigama CSS. Your new balance:153438 RWF. Financial Transaction Id: 32562262715.` | Income from **own name**, `FSP:Zigama CSS` → **Transfer Zigama → MoMo** |
| 8 | M-Money | `TxId:32562321909*S*Your payment of 147,544 RWF to AFRICAN LEADERSHIP UNIVERSITY  56333 was completed…` | **Expense** 147,544 · to `AFRICAN LEADERSHIP UNIVERSITY` |
| 9 | Zigama CSS | `Dear Bruno Happy Heart RWANDA Your transfer of 500.00 RWF to BIZIMANA Boniface has succeeded Reference: ZOU13439961 Service fee: RWF20.` | **Expense** 500 (+20 fee) · to `BIZIMANA Boniface` · ref `ZOU13439961` |
| 10 | Zigama CSS | `… Your transfer of 2000.00 RWF to Fabrice IGIRIMPUHWE has succeeded Reference: ZOU13441685 Service fee: RWF20.` | **Expense** 2,000 (+20) · to `Fabrice IGIRIMPUHWE` |

Details the parser has to handle (all come from these samples):
- **Amounts:** `60000`, `14,400`, `500.00`, `RWF 60000`, `RWF20`, `Balance:118214`.
- **Not the amount:** the `Fee` and `Balance` numbers are always kept separate.
- **Reference labels:** `TxId:`, `TransactionId:`, `FT Id:`, `Financial Transaction Id:`, `Reference:`.
- **Counterparty cleanup:** the trailing merchant or number code (`DAY TO DAY 025044` → `DAY TO DAY`; the code goes into the description) and masked numbers (`(*********054)`, `********7274`) are removed.
- **Your own name** is learned from the Zigama greeting `Dear {name}` and from your Familion profile name. It is stored locally as `own_names`.
- Odd characters such as `Mo?se` are kept as they are.
- Multipart SMS (long messages) are joined into one before parsing.

---

## How it works

```mermaid
sequenceDiagram
    participant SMS as Android (SMS_RECEIVED)
    participant RX as SmsMoneyReceiver.java
    participant RS as Rust parser (core-domain::sms)
    participant Q as Pending queue (SharedPreferences)
    participant N as Notification
    participant APP as GPUI app (Rust)
    participant DB as SQLite sms_captures

    SMS->>RX: sender + body (multipart joined)
    RX->>RX: sender enabled? otherwise stop
    RX->>RS: nativeProcessSms(sender, body, configJson, pendingJson)
    RS-->>RX: {action: new | merge_into(fp) | skip, item}
    RX->>Q: store / merge (dedupe by fingerprint)
    RX->>N: show or update notification [Personal] [Family] [Ignore]
    alt Ignore
        N->>Q: mark ignored
    else Personal / Family
        N->>APP: open MainActivity (sms_id, scope)
        APP->>Q: take_pending_json()
        APP->>DB: import (dedupe)
        APP->>APP: switch scope, match wallet(s), open QuickEntry pre-filled
        Note over APP: Income / Expense / Handover mode
        APP->>APP: user taps Save (existing submit path)
        APP->>DB: status = recorded, tx_id
    end
```

**Transfer detection** (inside Rust `process_sms`). A message becomes a **Transfer** item when either of these is true:
1. Its reference equals the reference of a pending item from a different provider received within the last 15 minutes (#5 + #6). The second message is **merged** into the first: the same notification is updated to "Transfer 60,000 RWF MoMo → Zigama CSS", and no second notification appears.
2. The counterparty matches one of your `own_names`, **and** the message names another enabled provider (`at Zigama CSS`, `FSP:Zigama CSS`) (#5, #7).

For a transfer, Personal / Family opens QuickEntry in **Handover** mode, with the source and destination wallets pre-selected (for example the MoMo wallet → the Zigama wallet in that scope).

**Wallet matching** (in the chosen scope). The first rule that matches wins:
1. The sender rule's default wallet, if you set one.
2. A wallet with the right `channel` (`MobileMoney` for M-Money/Airtel, `Bank` for banks) whose name or `account_number` contains the provider name ("MTN", "MoMo", "Zigama") or the account hint (e.g. `653`).
3. The only wallet of that channel.
4. Otherwise none: you pick the wallet in the form.

**No double entries:**
- The `fingerprint` is SHA-256 of `provider + reference`, or of the body + time when there is no reference.
- Once an item is recorded, the same SMS can't create another entry.

---

## Proposed Changes

### 1. `crates/core-domain` — pure SMS parser and transfer linking

#### [NEW] `src/sms/mod.rs` (~180 lines)
```rust
pub enum SmsProvider { MtnMomo, AirtelMoney, BankOfKigali, Equity, ImBank, Zigama, Custom }
pub enum SmsKind { Income, Expense, Transfer { from: SmsProvider, to: SmsProvider } }

pub struct SenderRule {
    pub id: String, pub sender_match: String,      // "M-Money", "Zigama CSS" (case/space/dash-insensitive)
    pub provider: SmsProvider, pub channel: WalletChannel,
    pub enabled: bool, pub default_wallet_id: Option<Uuid>,
}
pub struct SmsCaptureConfig { pub enabled: bool, pub rules: Vec<SenderRule>, pub own_names: Vec<String> }

pub struct ParsedMoneySms {
    pub provider: SmsProvider, pub kind: SmsKind,
    pub amount: Decimal, pub fee: Option<Decimal>, pub balance_after: Option<Decimal>,
    pub counterparty: Option<String>, pub counterparty_code: Option<String>,
    pub reference: Option<String>, pub account_hint: Option<String>,
    pub other_provider_hint: Option<SmsProvider>,   // "at Zigama CSS", "FSP:Zigama CSS"
    pub category_hint: Option<CategoryHint>,        // Airtime for *164* / Voice Pack / bundles
    pub occurred_at: Option<NaiveDateTime>,
}

pub fn builtin_sender_rules() -> Vec<SenderRule>;
pub fn parse_money_sms(sender: &str, body: &str, cfg: &SmsCaptureConfig) -> Option<ParsedMoneySms>;
```

#### [NEW] `src/sms/amount.rs` (~120 lines)
Money and label extraction: `RWF 60000`, `60000 RWF`, `14,400 RWF`, `500.00 RWF`, `RWF20`, `Fee 0 RWF`, `Fee : 20 RWF`, `Service fee: RWF20`, `Balance:118214`, `New Balance: RWF 60022`. Returns `Decimal`, never `f64`.

#### [NEW] `src/sms/provider_mtn.rs` (~250 lines)
Handles these patterns: `Your payment of … to … was completed`, `Your payment of … to … at {Bank} … SUCCESSFUL`, `You have received … from …`, `*164*S*Y'ello, A transaction of … by …`. It also strips `*S*` / `*EN#` and recognises all four reference labels.

#### [NEW] `src/sms/provider_zigama.rs` (~150 lines)
Handles `Dear {own name} …`, `Your transfer of … to … has succeeded`, `You have received RWF … from …`, `Reference:`, and `Service fee:`. It also learns `own_names` from the greeting.

#### [NEW] `src/sms/generic.rs` (~150 lines)
A keyword parser for Airtel, BK, Equity, I&M, and user-added senders, with English, Kinyarwanda, and French keywords. It returns `None` when it can't tell income from expense.

#### [NEW] `src/sms/linking.rs` (~150 lines)
```rust
pub enum ProcessAction { New(PendingSms), MergeInto { fingerprint: String, merged: PendingSms }, Skip }
pub fn process_sms(sender: &str, body: &str, received_at: DateTime<Utc>,
                   cfg: &SmsCaptureConfig, pending: &[PendingSms]) -> ProcessAction;
```
It builds the fingerprint, catches duplicates, and links the two halves of a transfer (by matching reference, or by own name + other provider).

#### [NEW] `src/sms/tests.rs` (~350 lines)
- **All 10 real messages above as fixtures**, each checked for kind, amount, fee, counterparty, and reference.
- The #5 + #6 merge, and #7 detected as a transfer.
- Negative cases: OTP, promotion, a failed transaction (`FAILED` / `has failed`), a sender that isn't enabled, and a duplicate SMS.

#### [MODIFY] `src/lib.rs`
`pub mod sms;`. If needed, add `sha2` (it works on wasm) to the core-domain dependencies.

---

### 2. `crates/storage-local` — inbox persistence

#### [MODIFY] `src/db.rs`
```sql
CREATE TABLE IF NOT EXISTS sms_captures (
    fingerprint TEXT PRIMARY KEY, sender TEXT NOT NULL, provider TEXT NOT NULL,
    kind TEXT NOT NULL,                 -- income | expense | transfer
    transfer_to TEXT,                   -- destination provider for transfers
    amount TEXT NOT NULL, fee TEXT, counterparty TEXT, counterparty_code TEXT,
    reference TEXT, account_hint TEXT, category_hint TEXT, received_at TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',  -- pending | recorded | ignored
    tx_id TEXT
);
```
`SmsCaptureConfig` is stored as JSON in the existing `app_config` table (key `sms_capture.config`).

#### [NEW] `src/sms_capture_repo.rs` (~150 lines)
`upsert_pending`, `list_pending`, `mark_recorded`, `mark_ignored`, and `prune_older_than(30 days)`, plus tests.

---

### 3. `crates/app-gpui` — logic and UI (uses only shared `common/` components)

#### [NEW] `src/sms_capture.rs` (~380 lines)
- The `AndroidSmsBridge` trait: `has_permission`, `request_permission`, `sync_config_json`, `take_pending_json`, `remove_pending`. It follows the same pattern as `AndroidNotificationBridge`. Desktop and web builds get no-op versions.
- `import_pending_sms()` runs on app start and on resume.
- `open_quick_entry_from_sms(fp, scope, window, cx)`:
  - switches `active_scope`;
  - calls the existing `open_money_entry(mode)` in [actions_ledger.rs](file:///C:/Users/int0000276/Videos/my-project/familion/crates/app-gpui/src/actions_ledger.rs#L47-L56) with Income, Expense, or **Handover**;
  - fills in amount (+ fee), `paid_to`, a description such as `MTN MoMo · Ref 32682246553 · Code 025044 · Fee 0`, the category hint, and the wallet(s).
- `match_wallet()` and `match_transfer_wallets()`, with unit tests.

#### [MODIFY] `src/components/quick_entry.rs`
Add one field, `sms_fingerprint: Option<String>`. The file stays under 1,000 lines.

#### [MODIFY] `src/actions_ledger.rs`
After a successful save (online or offline), if `sms_fingerprint` is set, call `mark_recorded(fp, tx.id)` and `remove_pending(fp)`.

#### [NEW] `src/components/money/sms_inbox_sheet.rs` (~250 lines)
A sheet listing the pending detected payments, each with Personal / Family / Ignore. It catches notifications you swiped away. It opens from a small dashboard banner, "3 payments to record", which only shows when there are pending items.

#### [NEW] `src/components/settings/sms_capture_section.rs` (~350 lines)
The Settings section **"MoMo & bank SMS"**:
- An on/off toggle. A short disclosure appears before the Android permission prompt.
- The built-in senders, each with its own switch: `M-Money`, `Zigama CSS`, Airtel Money, BK, Equity, I&M.
- **Add sender**: name exactly as shown in Messages, type (Bank / Mobile money), and optional default wallet. Custom senders can also be removed.
- "Your names on bank messages", pre-filled from your profile and from the Zigama greeting, and editable. This list is what transfer detection uses.

#### [MODIFY] Settings screen, dashboard, `state_types.rs`, `notifications_native.rs`
Small wiring changes: add the section, the banner, and the sheet, and read the `sms_capture` launch extras next to `consume_launch_deep_link`. `state.rs` (926 lines) is **not** touched.

---

### 4. `crates/mobile` — Android (`main` source set, APK only)

#### [NEW] `java/dev/gpui/mobile/SmsMoneyReceiver.java` (~150 lines)
- Listens for `SMS_RECEIVED` and joins multipart PDUs.
- Checks the sender against the enabled list and stops early if it doesn't match.
- Calls `SmsCaptureBridge.nativeProcessSms`.
- Applies the returned `New` / `MergeInto` / `Skip` action and posts or updates the notification.

#### [NEW] `java/dev/gpui/mobile/SmsCaptureBridge.java` (~250 lines)
- Stores the config and the pending queue in SharedPreferences (up to 200 items).
- Holds the permission helpers.
- Builds the notifications. Each item has a stable notification ID, so a merge **updates** the existing notification instead of adding a new one.

#### [NEW] `java/dev/gpui/mobile/SmsActionReceiver.java` (~60 lines)
Handles **Ignore** without opening the app.

#### [MODIFY] `AndroidManifest.xml` (main)
```xml
<uses-permission android:name="android.permission.RECEIVE_SMS" />
<receiver android:name="dev.gpui.mobile.SmsMoneyReceiver"
          android:exported="true"
          android:permission="android.permission.BROADCAST_SMS">
    <intent-filter android:priority="999">
        <action android:name="android.provider.Telephony.SMS_RECEIVED" />
    </intent-filter>
</receiver>
<receiver android:name="dev.gpui.mobile.SmsActionReceiver" android:exported="false" />
```

#### [MODIFY] `NotificationChannels.java`
Add a new `money_sms` channel, "Payments from SMS".

#### [MODIFY] `MainActivity.java`
Pass the `sms_id` and `scope` from the notification actions to Rust, and route the `RECEIVE_SMS` permission result.

#### [MODIFY] `src/android_entry.rs`
- Implement `AndroidSmsBridge` with JNI calls.
- Add the exports `Java_dev_gpui_mobile_SmsCaptureBridge_nativeProcessSms(...) -> String` (JSON) and `..._nativeOnSmsAction(fp, scope)`.
- **Fallback:** if the receiver can't load the native library, it queues the raw SMS and shows "New message from M-Money — tap to record". The app parses it when it opens.

---

### 5. `locales/` and `.context/`
- New `sms_capture.*` keys in **both** `en.json` and `rw.json`: the notification text (Income / Expense / Transfer), the buttons, the Settings labels, the disclosure, the add-sender form, and the banner. The parity test enforces this.
- **[NEW]** `.context/feature-specs/07-sms-money-capture.md`. `progress-tracker.md` is updated after every commit.

---

## Commit sequence (each one passes `cargo check --workspace` and `cargo test --workspace`)
1. `feat(core-domain): add MTN MoMo and Zigama SMS parsers with real fixtures`
2. `feat(core-domain): add generic SMS parser and own-wallet transfer linking`
3. `feat(storage-local): add sms_captures inbox repository`
4. `feat(app): add SMS capture bridge, wallet matching and pre-filled quick entry`
5. `feat(app): add MoMo & bank SMS settings section and pending inbox sheet`
6. `feat(android): add SMS receiver, actionable notifications and JNI processor`
7. `docs(context): add SMS money capture spec and update tracker`

---

## Verification Plan

### Automated tests
```powershell
cargo test -p umuryango-core-domain sms        # 10 real fixtures, transfer merge, negatives
cargo test -p umuryango-storage-local sms_capture
cargo test -p umuryango-app sms_capture        # wallet and transfer matching, pre-fill
cargo test -p umuryango-i18n                   # en/rw parity
cargo check --workspace; cargo test --workspace
cd crates/mobile/android; ./gradlew assembleSideloadDebug
```

### Manual verification (emulator first, then your phone)
1. Install the APK and turn on **Settings → MoMo & bank SMS**. Check that the disclosure appears and then the permission prompt.
2. `adb emu sms send M-Money "TxId:32682246553*S*Your payment of 14,400 RWF to DAY TO DAY 025044 was completed at 2026-12-17 17:54:37.  Balance: 43,294 RWF. Fee 0 RWF.*EN#"`
   - Expect a notification: **Expense 14,400 RWF → DAY TO DAY**.
   - Tap **Family**: the form opens pre-filled with the MoMo wallet. Save, and check that the entry appears.
3. Send #5 (M-Money → Zigama) and then #6 (Zigama received). Expect **one** notification: "Transfer 60,000 RWF MoMo → Zigama CSS". Tapping Personal opens Handover with both wallets pre-selected.
4. Send #3 (received from HAGENIMANA). Expect **Income 114,000 RWF**.
5. Send #9 (Zigama transfer). Expect **Expense 520 RWF** (500 + 20 fee) to BIZIMANA Boniface.
6. Send any SMS twice. Expect no second notification.
7. Tap **Ignore**. Expect nothing to be recorded.
8. Swipe a notification away and open the app. Expect the dashboard banner and a working sheet.
9. Send an SMS from an unknown sender or an OTP. Expect nothing.
10. Install on your real phone (dual SIM is fine) and make a small real MoMo payment.
