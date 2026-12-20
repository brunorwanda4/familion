use rust_decimal::Decimal;

use super::*;

fn enabled_cfg() -> SmsCaptureConfig {
    SmsCaptureConfig {
        enabled: true,
        rules: builtin_sender_rules(),
        own_names: vec!["Bruno Happy Heart RWANDA".into()],
    }
}

#[test]
fn fixture_01_mtn_payment_day_to_day() {
    let cfg = enabled_cfg();
    let msg = "TxId:32682246553*S*Your payment of 14,400 RWF to DAY TO DAY 025044 was completed at 2026-12-17 17:54:37.  Balance: 43,294 RWF. Fee 0 RWF.*EN#";
    let p = parse_money_sms("M-Money", msg, &cfg).expect("parsed");
    assert_eq!(p.provider, SmsProvider::MtnMomo);
    assert_eq!(p.kind, SmsKind::Expense);
    assert_eq!(p.amount, Decimal::new(14400, 0));
    assert_eq!(p.counterparty.as_deref(), Some("DAY TO DAY"));
    assert_eq!(p.counterparty_code.as_deref(), Some("025044"));
    assert_eq!(p.reference.as_deref(), Some("32682246553"));
    assert_eq!(p.fee, Some(Decimal::ZERO));
    assert_eq!(p.balance_after, Some(Decimal::new(43294, 0)));
}

#[test]
fn fixture_02_mtn_payment_electro_shop() {
    let cfg = enabled_cfg();
    let msg = "TxId:32682499550*S*Your payment of 2,200 RWF to ELECTRO SHOP Ltd 1444143 was completed at 2026-12-17 18:02:08.  Balance: 194 RWF. Fee 0 RWF.*EN#";
    let p = parse_money_sms("M-Money", msg, &cfg).expect("parsed");
    assert_eq!(p.kind, SmsKind::Expense);
    assert_eq!(p.amount, Decimal::new(2200, 0));
    assert_eq!(p.counterparty.as_deref(), Some("ELECTRO SHOP Ltd"));
    assert_eq!(p.counterparty_code.as_deref(), Some("1444143"));
}

#[test]
fn fixture_03_mtn_payment_esperance() {
    let cfg = enabled_cfg();
    let msg = "TxId:32598457791*S*Your payment of 1,500 RWF to Esperance 366881 was completed at 2026-12-13 21:42:40.  Balance: 2,394 RWF. Fee 0 RWF.*EN#";
    let p = parse_money_sms("M-Money", msg, &cfg).expect("parsed");
    assert_eq!(p.kind, SmsKind::Expense);
    assert_eq!(p.amount, Decimal::new(1500, 0));
    assert_eq!(p.counterparty.as_deref(), Some("Esperance"));
}

#[test]
fn fixture_04_mtn_payment_moise_question_mark() {
    let cfg = enabled_cfg();
    let msg = "TxId:32608837280*S*Your payment of 500 RWF to Mo?se 2354945 was completed at 2026-12-14 13:52:01. Balance: 117,714 RWF. Fee 0 RWF.*EN#";
    let p = parse_money_sms("M-Money", msg, &cfg).expect("parsed");
    assert_eq!(p.kind, SmsKind::Expense);
    assert_eq!(p.amount, Decimal::new(500, 0));
    assert_eq!(p.counterparty.as_deref(), Some("Mo?se"));
}

#[test]
fn fixture_05_mtn_payment_alu() {
    let cfg = enabled_cfg();
    let msg = "TxId:32562321909*S*Your payment of 147,544 RWF to AFRICAN LEADERSHIP UNIVERSITY  56333 was completed at 2026-12-12 11:24:10.  Balance: 5,894 RWF. Fee 0 RWF.*EN#";
    let p = parse_money_sms("M-Money", msg, &cfg).expect("parsed");
    assert_eq!(p.kind, SmsKind::Expense);
    assert_eq!(p.amount, Decimal::new(147544, 0));
    assert_eq!(
        p.counterparty.as_deref(),
        Some("AFRICAN LEADERSHIP UNIVERSITY")
    );
    assert_eq!(p.counterparty_code.as_deref(), Some("56333"));
}

#[test]
fn fixture_06_mtn_received_hagenimana() {
    let cfg = enabled_cfg();
    let msg = "You have received 114000 RWF from HAGENIMANA BON CARREL (*********054) at 2026-12-14 13:29:25 . Balance:118214 RWF. FT Id: 32608346033.";
    let p = parse_money_sms("M-Money", msg, &cfg).expect("parsed");
    assert_eq!(p.kind, SmsKind::Income);
    assert_eq!(p.amount, Decimal::new(114000, 0));
    assert_eq!(p.counterparty.as_deref(), Some("HAGENIMANA BON CARREL"));
    assert_eq!(p.reference.as_deref(), Some("32608346033"));
    assert_eq!(p.balance_after, Some(Decimal::new(118214, 0)));
}

#[test]
fn fixture_07_mtn_voice_pack_airtime() {
    let cfg = enabled_cfg();
    let msg = "*164*S*Y'ello, A transaction of 2000 RWF by Voice Pack was completed at 2026-12-13 20:23:29.";
    let p = parse_money_sms("M-Money", msg, &cfg).expect("parsed");
    assert_eq!(p.kind, SmsKind::Expense);
    assert_eq!(p.amount, Decimal::new(2000, 0));
    assert_eq!(p.counterparty.as_deref(), Some("Voice Pack"));
    assert_eq!(p.category_hint, Some(CategoryHint::Airtime));
}

#[test]
fn fixture_08_mtn_to_zigama_transfer_hint() {
    let cfg = enabled_cfg();
    let msg = "TransactionId: 32678907272 Your payment of 60000 RWF to Bruno Happy Heart RWANDA at Zigama CSS with token and ET Id: SUCCESSFUL at 2026-12-17T15:51:04.120+02:00.Fee : 20 RWF. Balance 57694 RWF.";
    let p = parse_money_sms("M-Money", msg, &cfg).expect("parsed");
    assert_eq!(p.kind, SmsKind::Expense);
    assert_eq!(p.amount, Decimal::new(60000, 0));
    assert_eq!(p.fee, Some(Decimal::new(20, 0)));
    assert_eq!(p.reference.as_deref(), Some("32678907272"));
    assert_eq!(p.other_provider_hint, Some(SmsProvider::Zigama));
    assert_eq!(p.counterparty.as_deref(), Some("Bruno Happy Heart RWANDA"));
    assert_eq!(p.balance_after, Some(Decimal::new(57694, 0)));
}

#[test]
fn fixture_09_mtn_received_from_zigama_fsp() {
    let cfg = enabled_cfg();
    let msg = "You have received 147544 RWF from Bruno Happy Heart RWANDA (*********915) on your mobile money account at 2026-12-12 11:21:34. Message from Sender:Bruno Happy Heart RWANDA,AcctId:XXXX653,FSP:Zigama CSS. Your new balance:153438 RWF. Financial Transaction Id: 32562262715.";
    let p = parse_money_sms("M-Money", msg, &cfg).expect("parsed");
    assert_eq!(p.kind, SmsKind::Income);
    assert_eq!(p.amount, Decimal::new(147544, 0));
    assert_eq!(p.other_provider_hint, Some(SmsProvider::Zigama));
    assert_eq!(p.account_hint.as_deref(), Some("653"));
    assert_eq!(p.reference.as_deref(), Some("32562262715"));
    assert_eq!(p.counterparty.as_deref(), Some("Bruno Happy Heart RWANDA"));
}

#[test]
fn fixture_10_zigama_received_and_learns_own_name() {
    let cfg = enabled_cfg();
    let msg = "Dear Bruno Happy Heart RWANDA\nYou have received RWF 60000 from Bruno Happy Heart RWANDA ********7274\nNew Balance: RWF 60022\nReference: 32678907272.";
    let p = parse_money_sms("Zigama CSS", msg, &cfg).expect("parsed");
    assert_eq!(p.provider, SmsProvider::Zigama);
    assert_eq!(p.kind, SmsKind::Income);
    assert_eq!(p.amount, Decimal::new(60000, 0));
    assert_eq!(p.reference.as_deref(), Some("32678907272"));
    assert_eq!(p.balance_after, Some(Decimal::new(60022, 0)));
    assert_eq!(
        p.learned_own_name.as_deref(),
        Some("Bruno Happy Heart RWANDA")
    );
}

#[test]
fn fixture_11_zigama_transfer_bizimana() {
    let cfg = enabled_cfg();
    let msg = "Dear Bruno Happy Heart RWANDA\nYour transfer of 500.00 RWF to BIZIMANA Boniface has succeeded\n\nReference: ZOU13439961\nService fee: RWF20.";
    let p = parse_money_sms("Zigama CSS", msg, &cfg).expect("parsed");
    assert_eq!(p.provider, SmsProvider::Zigama);
    assert_eq!(p.kind, SmsKind::Expense);
    assert_eq!(p.amount, Decimal::new(50000, 2));
    assert_eq!(p.fee, Some(Decimal::new(20, 0)));
    assert_eq!(p.counterparty.as_deref(), Some("BIZIMANA Boniface"));
    assert_eq!(p.reference.as_deref(), Some("ZOU13439961"));
}

#[test]
fn fixture_12_zigama_transfer_fabrice() {
    let cfg = enabled_cfg();
    let msg = "Dear Bruno Happy Heart RWANDA\nYour transfer of 2000.00 RWF to Fabrice IGIRIMPUHWE has succeeded\n\nReference: ZOU13441685\nService fee: RWF20.";
    let p = parse_money_sms("Zigama CSS", msg, &cfg).expect("parsed");
    assert_eq!(p.provider, SmsProvider::Zigama);
    assert_eq!(p.kind, SmsKind::Expense);
    assert_eq!(p.amount, Decimal::new(200000, 2));
    assert_eq!(p.fee, Some(Decimal::new(20, 0)));
    assert_eq!(p.counterparty.as_deref(), Some("Fabrice IGIRIMPUHWE"));
    assert_eq!(p.reference.as_deref(), Some("ZOU13441685"));
}

#[test]
fn negative_cases_return_none() {
    let cfg = enabled_cfg();
    // OTP
    assert!(parse_money_sms("M-Money", "Your OTP is 482910. Do not share.", &cfg).is_none());
    // Promotion
    assert!(
        parse_money_sms(
            "M-Money",
            "Y'ello! Enjoy 50% promo bonus on data today.",
            &cfg
        )
        .is_none()
    );
    // Failed transaction
    assert!(
        parse_money_sms(
            "M-Money",
            "Your payment of 5,000 RWF FAILED due to insufficient funds.",
            &cfg
        )
        .is_none()
    );
    assert!(
        parse_money_sms(
            "Zigama CSS",
            "Dear Bruno\nYour transfer of 500.00 RWF has failed.",
            &cfg
        )
        .is_none()
    );
    // Disabled sender (BK is disabled by default)
    assert!(parse_money_sms("BK", "You have received 10,000 RWF from Alice.", &cfg).is_none());
    // Unknown sender
    assert!(
        parse_money_sms(
            "+250788123456",
            "You have received 10,000 RWF from Alice.",
            &cfg
        )
        .is_none()
    );
    // Balance check
    assert!(parse_money_sms("M-Money", "Your balance is 43,294 RWF.", &cfg).is_none());
}

#[test]
fn linking_merges_mtn_and_zigama_by_reference_within_15_minutes() {
    let cfg = enabled_cfg();
    let t0 = chrono::Utc::now();
    let mtn_msg = "TransactionId: 32678907272 Your payment of 60000 RWF to Bruno Happy Heart RWANDA at Zigama CSS with token and ET Id: SUCCESSFUL at 2026-12-17T15:51:04.120+02:00.Fee : 20 RWF. Balance 57694 RWF.";
    let zigama_msg = "Dear Bruno Happy Heart RWANDA\nYou have received RWF 60000 from Bruno Happy Heart RWANDA ********7274\nNew Balance: RWF 60022\nReference: 32678907272.";

    let act1 = process_sms("M-Money", mtn_msg, t0, &cfg, &[]);
    let first = match act1 {
        ProcessAction::New { item } => {
            assert_eq!(
                item.kind,
                SmsKind::Transfer {
                    from: SmsProvider::MtnMomo,
                    to: SmsProvider::Zigama
                }
            );
            item
        }
        other => panic!("expected New, got {other:?}"),
    };

    let act2 = process_sms(
        "Zigama CSS",
        zigama_msg,
        t0 + chrono::Duration::seconds(30),
        &cfg,
        &[first.clone()],
    );
    match act2 {
        ProcessAction::MergeInto {
            fingerprint,
            merged,
        } => {
            assert_eq!(fingerprint, first.fingerprint);
            assert_eq!(
                merged.kind,
                SmsKind::Transfer {
                    from: SmsProvider::MtnMomo,
                    to: SmsProvider::Zigama
                }
            );
            assert_eq!(merged.amount, Decimal::new(60000, 0));
            assert_eq!(merged.fee, Some(Decimal::new(20, 0)));
        }
        other => panic!("expected MergeInto, got {other:?}"),
    }
}

#[test]
fn linking_detects_single_sms_transfer_from_zigama_fsp_to_momo() {
    let cfg = enabled_cfg();
    let msg = "You have received 147544 RWF from Bruno Happy Heart RWANDA (*********915) on your mobile money account at 2026-12-12 11:21:34. Message from Sender:Bruno Happy Heart RWANDA,AcctId:XXXX653,FSP:Zigama CSS. Your new balance:153438 RWF. Financial Transaction Id: 32562262715.";
    let act = process_sms("M-Money", msg, chrono::Utc::now(), &cfg, &[]);
    match act {
        ProcessAction::New { item } => {
            assert_eq!(
                item.kind,
                SmsKind::Transfer {
                    from: SmsProvider::Zigama,
                    to: SmsProvider::MtnMomo
                }
            );
            assert_eq!(item.account_hint.as_deref(), Some("653"));
        }
        other => panic!("expected New transfer, got {other:?}"),
    }
}

#[test]
fn linking_skips_duplicate_fingerprint() {
    let cfg = enabled_cfg();
    let t0 = chrono::Utc::now();
    let msg = "TxId:32682246553*S*Your payment of 14,400 RWF to DAY TO DAY 025044 was completed at 2026-12-17 17:54:37.  Balance: 43,294 RWF. Fee 0 RWF.*EN#";
    let first = match process_sms("M-Money", msg, t0, &cfg, &[]) {
        ProcessAction::New { item } => item,
        other => panic!("expected New, got {other:?}"),
    };
    let second = process_sms(
        "M-Money",
        msg,
        t0 + chrono::Duration::seconds(5),
        &cfg,
        &[first],
    );
    assert_eq!(second, ProcessAction::Skip);
}

#[test]
fn generic_parser_handles_enabled_bank_and_rejects_ambiguous() {
    let mut cfg = enabled_cfg();
    for rule in &mut cfg.rules {
        if rule.provider == SmsProvider::BankOfKigali {
            rule.enabled = true;
        }
    }
    let inc = parse_money_sms("BK", "Account credited with 25,000 RWF from Alice.", &cfg)
        .expect("income");
    assert_eq!(inc.provider, SmsProvider::BankOfKigali);
    assert_eq!(inc.kind, SmsKind::Income);
    assert_eq!(inc.amount, Decimal::new(25000, 0));

    let exp = parse_money_sms("BK", "Wakiriye? Oya, wishyuye 5,000 RWF to Bob.", &cfg);
    // Both "wakiriye" and "wishyuye" -> ambiguous -> None!
    assert!(exp.is_none());

    let rw_exp = parse_money_sms("BK", "Wishyuye 5,000 RWF kuri Bob.", &cfg).expect("rw expense");
    assert_eq!(rw_exp.kind, SmsKind::Expense);
    assert_eq!(rw_exp.amount, Decimal::new(5000, 0));
}

#[test]
fn shared_sms_without_sender_detects_mtn_and_zigama_even_when_disabled() {
    let cfg = SmsCaptureConfig::default();
    let mtn_body = "TxId:32682246553*S*Your payment of 14,400 RWF to DAY TO DAY 025044 was completed at 2026-12-17 17:54:37. Balance: 43,294 RWF. Fee 0 RWF.*EN#";
    let zigama_body = "Dear Bruno Happy Heart RWANDA\nYour transfer of 500.00 RWF to BIZIMANA Boniface has succeeded\nReference: ZOU13439961\nService fee: RWF20";

    match process_sms("", mtn_body, chrono::Utc::now(), &cfg, &[]) {
        ProcessAction::New { item } => {
            assert_eq!(item.provider, SmsProvider::MtnMomo);
            assert_eq!(item.sender, "MTN MoMo");
            assert_eq!(item.amount, Decimal::new(14400, 0));
        }
        other => panic!("expected MTN New, got {other:?}"),
    }

    match process_sms("", zigama_body, chrono::Utc::now(), &cfg, &[]) {
        ProcessAction::New { item } => {
            assert_eq!(item.provider, SmsProvider::Zigama);
            assert_eq!(item.sender, "Zigama CSS");
            assert_eq!(item.amount, Decimal::new(50000, 2));
        }
        other => panic!("expected Zigama New, got {other:?}"),
    }
}
