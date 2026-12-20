use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use umuryango_i18n::{Locale, Translator, terms};
use uuid::Uuid;

use crate::birthdays::BirthdayReminderStage;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum RealtimeEvent {
    IncomeAdded {
        family_id: Uuid,
        wallet_id: Uuid,
        wallet_name: String,
        amount: Decimal,
        currency: String,
        added_by_name: String,
        #[serde(default)]
        added_by_avatar_url: Option<String>,
        source_description: String,
        new_wallet_balance: Decimal,
        occurred_at: DateTime<Utc>,
    },
    ExpenseLogged {
        family_id: Uuid,
        wallet_id: Uuid,
        wallet_name: String,
        amount: Decimal,
        currency: String,
        logged_by_name: String,
        #[serde(default)]
        logged_by_avatar_url: Option<String>,
        category: String,
        new_wallet_balance: Decimal,
        occurred_at: DateTime<Utc>,
    },
    HandoverCompleted {
        family_id: Uuid,
        from_wallet_name: String,
        to_wallet_name: String,
        amount: Decimal,
        currency: String,
        initiated_by_name: String,
        #[serde(default)]
        initiated_by_avatar_url: Option<String>,
        occurred_at: DateTime<Utc>,
    },
    ProjectOrLoanUpdated {
        family_id: Uuid,
        entity_type: String, // "project" or "loan"
        title: String,
        #[serde(default)]
        actor_name: Option<String>,
        #[serde(default)]
        actor_avatar_url: Option<String>,
    },
    FamilyJoinRequested {
        family_id: Uuid,
        family_name: String,
        requester_name: String,
        #[serde(default)]
        requester_avatar_url: Option<String>,
        relationship_role: Option<String>,
    },
    FamilyJoinApproved {
        family_id: Uuid,
        family_name: String,
        actor_name: String,
        #[serde(default)]
        actor_avatar_url: Option<String>,
    },
    FamilyJoinDeclined {
        family_id: Uuid,
        family_name: String,
        actor_name: String,
        #[serde(default)]
        actor_avatar_url: Option<String>,
    },
    FamilyActivity {
        family_id: Uuid,
        activity_kind: String,
        target_name: String,
        actor_name: String,
        #[serde(default)]
        actor_avatar_url: Option<String>,
    },
    BirthdayReminder {
        family_id: Uuid,
        member_user_id: Uuid,
        member_name: String,
        #[serde(default)]
        member_avatar_url: Option<String>,
        birthday_date: NaiveDate,
        stage: BirthdayReminderStage,
        #[serde(default)]
        turning_age: Option<u32>,
    },
    AppUpdateAvailable {
        version: String,
        platform: String,
        is_mandatory: bool,
    },
}

impl RealtimeEvent {
    pub fn family_id(&self) -> Option<Uuid> {
        match self {
            RealtimeEvent::IncomeAdded { family_id, .. }
            | RealtimeEvent::ExpenseLogged { family_id, .. }
            | RealtimeEvent::HandoverCompleted { family_id, .. }
            | RealtimeEvent::ProjectOrLoanUpdated { family_id, .. }
            | RealtimeEvent::FamilyJoinRequested { family_id, .. }
            | RealtimeEvent::FamilyJoinApproved { family_id, .. }
            | RealtimeEvent::FamilyJoinDeclined { family_id, .. }
            | RealtimeEvent::FamilyActivity { family_id, .. }
            | RealtimeEvent::BirthdayReminder { family_id, .. } => Some(*family_id),
            RealtimeEvent::AppUpdateAvailable { .. } => None,
        }
    }

    pub fn actor_profile(&self) -> Option<(&str, Option<&str>)> {
        match self {
            RealtimeEvent::IncomeAdded {
                added_by_name,
                added_by_avatar_url,
                ..
            } => Some((added_by_name.as_str(), added_by_avatar_url.as_deref())),
            RealtimeEvent::ExpenseLogged {
                logged_by_name,
                logged_by_avatar_url,
                ..
            } => Some((logged_by_name.as_str(), logged_by_avatar_url.as_deref())),
            RealtimeEvent::HandoverCompleted {
                initiated_by_name,
                initiated_by_avatar_url,
                ..
            } => Some((
                initiated_by_name.as_str(),
                initiated_by_avatar_url.as_deref(),
            )),
            RealtimeEvent::ProjectOrLoanUpdated {
                actor_name,
                actor_avatar_url,
                ..
            } => actor_name
                .as_deref()
                .filter(|name| !name.trim().is_empty())
                .map(|name| (name, actor_avatar_url.as_deref())),
            RealtimeEvent::FamilyJoinRequested {
                requester_name,
                requester_avatar_url,
                ..
            } => Some((requester_name.as_str(), requester_avatar_url.as_deref())),
            RealtimeEvent::FamilyJoinApproved {
                actor_name,
                actor_avatar_url,
                ..
            }
            | RealtimeEvent::FamilyJoinDeclined {
                actor_name,
                actor_avatar_url,
                ..
            }
            | RealtimeEvent::FamilyActivity {
                actor_name,
                actor_avatar_url,
                ..
            } => Some((actor_name.as_str(), actor_avatar_url.as_deref())),
            RealtimeEvent::BirthdayReminder {
                member_name,
                member_avatar_url,
                ..
            } => Some((member_name.as_str(), member_avatar_url.as_deref())),
            RealtimeEvent::AppUpdateAvailable { .. } => None,
        }
    }

    pub fn format_notification(&self, locale: Locale) -> String {
        match self {
            RealtimeEvent::IncomeAdded {
                wallet_name,
                amount,
                added_by_name,
                source_description,
                ..
            } => {
                let amount_str = amount.to_string();
                let args = [
                    ("actor", added_by_name.as_str()),
                    ("amount", amount_str.as_str()),
                    ("wallet", wallet_name.as_str()),
                    ("source", source_description.as_str()),
                ];
                Translator::t(locale, terms::NOTIF_INCOME_ADDED, Some(&args))
            }
            RealtimeEvent::ExpenseLogged {
                wallet_name,
                amount,
                logged_by_name,
                category,
                ..
            } => {
                let amount_str = amount.to_string();
                let args = [
                    ("actor", logged_by_name.as_str()),
                    ("amount", amount_str.as_str()),
                    ("wallet", wallet_name.as_str()),
                    ("category", category.as_str()),
                ];
                Translator::t(locale, terms::NOTIF_EXPENSE_LOGGED, Some(&args))
            }
            RealtimeEvent::HandoverCompleted {
                from_wallet_name,
                to_wallet_name,
                amount,
                initiated_by_name,
                ..
            } => {
                let amount_str = amount.to_string();
                let args = [
                    ("actor", initiated_by_name.as_str()),
                    ("amount", amount_str.as_str()),
                    ("from_wallet", from_wallet_name.as_str()),
                    ("to_wallet", to_wallet_name.as_str()),
                ];
                Translator::t(locale, terms::NOTIF_HANDOVER_COMPLETED, Some(&args))
            }
            RealtimeEvent::ProjectOrLoanUpdated {
                entity_type, title, ..
            } => {
                let args = [
                    ("entity_type", entity_type.as_str()),
                    ("title", title.as_str()),
                ];
                Translator::t(locale, terms::NOTIF_PROJECT_LOAN_UPDATED, Some(&args))
            }
            RealtimeEvent::FamilyJoinRequested {
                family_name,
                requester_name,
                ..
            } => {
                let args = [
                    ("name", requester_name.as_str()),
                    ("family", family_name.as_str()),
                ];
                Translator::t(locale, "notifications.family_join_requested", Some(&args))
            }
            RealtimeEvent::FamilyJoinApproved {
                family_name,
                actor_name,
                ..
            } => {
                let args = [
                    ("actor", actor_name.as_str()),
                    ("family", family_name.as_str()),
                ];
                Translator::t(locale, "notifications.family_join_approved", Some(&args))
            }
            RealtimeEvent::FamilyJoinDeclined {
                family_name,
                actor_name,
                ..
            } => {
                let args = [
                    ("actor", actor_name.as_str()),
                    ("family", family_name.as_str()),
                ];
                Translator::t(locale, "notifications.family_join_declined", Some(&args))
            }
            RealtimeEvent::FamilyActivity {
                activity_kind,
                target_name,
                actor_name,
                ..
            } => format_family_activity(locale, activity_kind, actor_name, target_name),
            RealtimeEvent::BirthdayReminder {
                member_name,
                birthday_date,
                stage,
                turning_age,
                ..
            } => {
                format_birthday_reminder(locale, member_name, *birthday_date, *stage, *turning_age)
            }
            RealtimeEvent::AppUpdateAvailable {
                version,
                is_mandatory,
                ..
            } => {
                let args = [("version", version.as_str())];
                let term = if *is_mandatory {
                    terms::NOTIF_APP_UPDATE_MANDATORY
                } else {
                    terms::NOTIF_APP_UPDATE_AVAILABLE
                };
                Translator::t(locale, term, Some(&args))
            }
        }
    }
}

fn format_birthday_date(locale: Locale, date: NaiveDate) -> String {
    let month_key = format!("auth.month_{}", date.month());
    let month_str = Translator::t(locale, &month_key, None);
    format!("{month_str} {:02}", date.day())
}

fn format_birthday_reminder(
    locale: Locale,
    member_name: &str,
    birthday_date: NaiveDate,
    stage: BirthdayReminderStage,
    turning_age: Option<u32>,
) -> String {
    let date_str = format_birthday_date(locale, birthday_date);
    let age_str = turning_age.filter(|&a| a > 0).map(|a| a.to_string());
    let key = match (stage, age_str.is_some()) {
        (BirthdayReminderStage::OneMonth, true) => "notifications.birthday_one_month_age",
        (BirthdayReminderStage::OneMonth, false) => "notifications.birthday_one_month",
        (BirthdayReminderStage::TwoWeeks, true) => "notifications.birthday_two_weeks_age",
        (BirthdayReminderStage::TwoWeeks, false) => "notifications.birthday_two_weeks",
        (BirthdayReminderStage::FiveDays, true) => "notifications.birthday_five_days_age",
        (BirthdayReminderStage::FiveDays, false) => "notifications.birthday_five_days",
        (BirthdayReminderStage::OneDay, true) => "notifications.birthday_one_day_age",
        (BirthdayReminderStage::OneDay, false) => "notifications.birthday_one_day",
        (BirthdayReminderStage::DayOf, true) => "notifications.birthday_day_of_age",
        (BirthdayReminderStage::DayOf, false) => "notifications.birthday_day_of",
    };

    if let Some(ref age) = age_str {
        let args = [
            ("name", member_name),
            ("date", date_str.as_str()),
            ("age", age.as_str()),
        ];
        Translator::t(locale, key, Some(&args))
    } else {
        let args = [("name", member_name), ("date", date_str.as_str())];
        Translator::t(locale, key, Some(&args))
    }
}

fn format_family_activity(
    locale: Locale,
    activity_kind: &str,
    actor_name: &str,
    target_name: &str,
) -> String {
    let (key, kind) = match activity_kind {
        "project_created" => (
            "notifications.activity_created",
            Translator::t(locale, "notifications.kind_project", None),
        ),
        "event_created" => (
            "notifications.activity_created",
            Translator::t(locale, "notifications.kind_event", None),
        ),
        "task_created" => (
            "notifications.activity_created",
            Translator::t(locale, "notifications.kind_task", None),
        ),
        "project_allocated" => (
            "notifications.activity_allocated",
            Translator::t(locale, "notifications.kind_project", None),
        ),
        "project_completed" => (
            "notifications.activity_completed",
            Translator::t(locale, "notifications.kind_task", None),
        ),
        "loan_created" => (
            "notifications.activity_created",
            Translator::t(locale, "notifications.kind_loan", None),
        ),
        "loan_repaid" => (
            "notifications.activity_repaid",
            Translator::t(locale, "notifications.kind_loan", None),
        ),
        "plan_created" => (
            "notifications.activity_created",
            Translator::t(locale, "notifications.kind_plan", None),
        ),
        "plan_allocated" => (
            "notifications.activity_allocated",
            Translator::t(locale, "notifications.kind_plan", None),
        ),
        "wallet_created" => (
            "notifications.activity_created",
            Translator::t(locale, "common.wallet", None).to_lowercase(),
        ),
        "category_created" => (
            "notifications.activity_created",
            Translator::t(locale, "transactions.category", None).to_lowercase(),
        ),
        "category_updated" => (
            "notifications.activity_updated",
            Translator::t(locale, "transactions.category", None).to_lowercase(),
        ),
        "category_deleted" => (
            "notifications.activity_removed",
            Translator::t(locale, "transactions.category", None).to_lowercase(),
        ),
        "transaction_updated" => (
            "notifications.activity_updated",
            Translator::t(locale, "notifications.kind_transaction", None),
        ),
        "transaction_deleted" => (
            "notifications.activity_removed",
            Translator::t(locale, "notifications.kind_transaction", None),
        ),
        "member_joined" => ("notifications.activity_joined", String::new()),
        "member_role_updated" => (
            "notifications.activity_updated",
            Translator::t(locale, "notifications.kind_role", None),
        ),
        "member_removed" => (
            "notifications.activity_removed",
            Translator::t(locale, "members.role_member_short", None).to_lowercase(),
        ),
        "family_updated" => (
            "notifications.activity_updated",
            Translator::t(locale, "nav.group_family", None).to_lowercase(),
        ),
        "join_declined" => ("notifications.activity_declined", String::new()),
        other => ("notifications.activity_updated", other.replace('_', " ")),
    };

    let args = [
        ("actor", actor_name),
        ("kind", kind.as_str()),
        ("target", target_name),
    ];
    Translator::t(locale, key, Some(&args))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_realtime_notifications_bilingual() {
        let event = RealtimeEvent::IncomeAdded {
            family_id: Uuid::new_v4(),
            wallet_id: Uuid::new_v4(),
            wallet_name: "MoMo Main".to_string(),
            amount: Decimal::new(50000, 0),
            currency: "RWF".to_string(),
            added_by_name: "Keza".to_string(),
            added_by_avatar_url: Some("https://example.com/keza.png".to_string()),
            source_description: "Agribusiness".to_string(),
            new_wallet_balance: Decimal::new(150000, 0),
            occurred_at: Utc::now(),
        };

        let en_str = event.format_notification(Locale::En);
        assert_eq!(en_str, "Keza added 50000 RWF to MoMo Main (Agribusiness).");

        let rw_str = event.format_notification(Locale::Rw);
        assert_eq!(
            rw_str,
            "Keza yongeye 50000 RWF kuri konti 'MoMo Main' (Agribusiness)."
        );
        assert_eq!(
            event.actor_profile(),
            Some(("Keza", Some("https://example.com/keza.png")))
        );

        let update_event = RealtimeEvent::AppUpdateAvailable {
            version: "0.2.0".to_string(),
            platform: "WINDOWS".to_string(),
            is_mandatory: false,
        };
        assert_eq!(update_event.actor_profile(), None);
        assert!(
            update_event
                .format_notification(Locale::En)
                .contains("0.2.0")
        );
        assert!(
            update_event
                .format_notification(Locale::Rw)
                .contains("0.2.0")
        );
    }

    #[test]
    fn test_format_join_request_notifications_bilingual() {
        let fid = Uuid::new_v4();
        let requested = RealtimeEvent::FamilyJoinRequested {
            family_id: fid,
            family_name: "Abahire".to_string(),
            requester_name: "Eric".to_string(),
            requester_avatar_url: None,
            relationship_role: Some("son".to_string()),
        };
        assert_eq!(
            requested.format_notification(Locale::En),
            "Eric requested to join Abahire."
        );
        assert_eq!(
            requested.format_notification(Locale::Rw),
            "Eric yasabye kwinjira mu muryango wa Abahire."
        );

        let approved = RealtimeEvent::FamilyJoinApproved {
            family_id: fid,
            family_name: "Abahire".to_string(),
            actor_name: "Bruno".to_string(),
            actor_avatar_url: None,
        };
        assert!(
            approved
                .format_notification(Locale::En)
                .contains("approved")
        );
        assert!(approved.format_notification(Locale::Rw).contains("yemeje"));

        let declined = RealtimeEvent::FamilyJoinDeclined {
            family_id: fid,
            family_name: "Abahire".to_string(),
            actor_name: "Bruno".to_string(),
            actor_avatar_url: None,
        };
        assert!(
            declined
                .format_notification(Locale::En)
                .contains("declined")
        );
        assert!(declined.format_notification(Locale::Rw).contains("yanze"));
    }

    #[test]
    fn test_family_activity_bilingual_and_legacy_deserialization() {
        let fid = Uuid::new_v4();
        let activity = RealtimeEvent::FamilyActivity {
            family_id: fid,
            activity_kind: "project_created".to_string(),
            target_name: "Roofing".to_string(),
            actor_name: "Alice".to_string(),
            actor_avatar_url: Some("https://example.com/alice.png".to_string()),
        };
        assert_eq!(activity.family_id(), Some(fid));
        assert_eq!(
            activity.actor_profile(),
            Some(("Alice", Some("https://example.com/alice.png")))
        );
        assert_eq!(
            activity.format_notification(Locale::En),
            "Alice created project 'Roofing'."
        );
        assert_eq!(
            activity.format_notification(Locale::Rw),
            "Alice yashyizeho umushinga 'Roofing'."
        );

        // Legacy JSON stored before optional avatar/actor fields were introduced must still parse.
        let legacy_json = serde_json::json!({
            "type": "IncomeAdded",
            "payload": {
                "family_id": fid,
                "wallet_id": Uuid::new_v4(),
                "wallet_name": "MoMo",
                "amount": "1000",
                "currency": "RWF",
                "added_by_name": "Mama",
                "source_description": "Rent",
                "new_wallet_balance": "5000",
                "occurred_at": "2026-12-01T10:00:00Z"
            }
        });
        let parsed: RealtimeEvent =
            serde_json::from_value(legacy_json).expect("legacy json parses");
        assert_eq!(parsed.actor_profile(), Some(("Mama", None)));
    }

    #[test]
    fn test_birthday_reminder_notifications_bilingual_all_stages() {
        let fid = Uuid::new_v4();
        let uid = Uuid::new_v4();
        let date = NaiveDate::from_ymd_opt(2027, 5, 14).unwrap();

        for (stage, en_needle, rw_needle) in [
            (
                BirthdayReminderStage::OneMonth,
                "next month (May 14) — turning 29",
                "mu kwezi gutaha (Gic 14) — azuzuza imyaka 29",
            ),
            (
                BirthdayReminderStage::TwoWeeks,
                "in 2 weeks (May 14) — turning 29",
                "mu byumweru 2 (Gic 14) — azuzuza imyaka 29",
            ),
            (
                BirthdayReminderStage::FiveDays,
                "in 5 days (May 14) — turning 29",
                "iri mu minsi 5 (Gic 14) — azuzuza imyaka 29",
            ),
            (
                BirthdayReminderStage::OneDay,
                "tomorrow (May 14) — turning 29",
                "ni ejo (Gic 14) — azuzuza imyaka 29",
            ),
            (
                BirthdayReminderStage::DayOf,
                "Happy Birthday to Keza — turning 29 today (May 14)!",
                "Isabukuru nziza kuri Keza — yujuje imyaka 29 uyu munsi (Gic 14)!",
            ),
        ] {
            let ev = RealtimeEvent::BirthdayReminder {
                family_id: fid,
                member_user_id: uid,
                member_name: "Keza".to_string(),
                member_avatar_url: Some("https://example.com/keza.png".to_string()),
                birthday_date: date,
                stage,
                turning_age: Some(29),
            };
            assert_eq!(ev.family_id(), Some(fid));
            assert_eq!(
                ev.actor_profile(),
                Some(("Keza", Some("https://example.com/keza.png")))
            );
            assert!(
                ev.format_notification(Locale::En).contains(en_needle),
                "EN mismatch for {:?}: {}",
                stage,
                ev.format_notification(Locale::En)
            );
            assert!(
                ev.format_notification(Locale::Rw).contains(rw_needle),
                "RW mismatch for {:?}: {}",
                stage,
                ev.format_notification(Locale::Rw)
            );

            let serialized = serde_json::to_value(&ev).expect("serializes");
            let deserialized: RealtimeEvent =
                serde_json::from_value(serialized).expect("deserializes");
            assert_eq!(deserialized, ev);
        }
    }
}
