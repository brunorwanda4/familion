use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgPool;
use tracing::warn;
use umuryango_core_domain::{
    BirthdayOccurrence, BirthdayReminderStage, RealtimeEvent, determine_birthday_reminder_stage,
};
use umuryango_i18n::Locale;
use uuid::Uuid;

use crate::handlers::notifications_helper::persist_family_event_in_tx;
use crate::state::AppState;

#[derive(Debug, Clone, sqlx::FromRow)]
struct MemberBirthdayCandidate {
    family_id: Uuid,
    user_id: Uuid,
    member_name: String,
    avatar_url: Option<String>,
    birth_date: NaiveDate,
}

fn build_birthday_event(
    candidate: &MemberBirthdayCandidate,
    occ: BirthdayOccurrence,
    stage: BirthdayReminderStage,
) -> RealtimeEvent {
    RealtimeEvent::BirthdayReminder {
        family_id: candidate.family_id,
        member_user_id: candidate.user_id,
        member_name: candidate.member_name.clone(),
        member_avatar_url: candidate.avatar_url.clone(),
        birthday_date: occ.next_date,
        stage,
        turning_age: Some(occ.turning_age),
    }
}

/// Evaluates staged birthday milestones for every active member across all families
/// and dispatches any due reminders that have not yet been sent for `(family, member, year, stage)`.
pub async fn sync_birthday_notifications_all(data: &AppState) {
    let candidates = match sqlx::query_as::<_, MemberBirthdayCandidate>(
        r#"
        SELECT
            fm.family_id,
            fm.user_id,
            COALESCE(NULLIF(TRIM(fm.display_name), ''), u.full_name) AS member_name,
            u.avatar_url,
            u.birth_date
        FROM family_members fm
        JOIN users u ON u.id = fm.user_id
        WHERE fm.is_active = TRUE
          AND u.is_active = TRUE
          AND u.birth_date IS NOT NULL
        "#,
    )
    .fetch_all(&data.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            warn!("Failed to scan member birthdays for notifications: {err}");
            return;
        }
    };

    dispatch_due_candidates(data, &candidates, Utc::now()).await;
}

/// Evaluates staged birthday milestones for all active members sharing a family with `user_id`.
pub async fn sync_birthday_notifications_for_user(data: &AppState, user_id: Uuid) {
    let candidates = match sqlx::query_as::<_, MemberBirthdayCandidate>(
        r#"
        SELECT DISTINCT
            fm.family_id,
            fm.user_id,
            COALESCE(NULLIF(TRIM(fm.display_name), ''), u.full_name) AS member_name,
            u.avatar_url,
            u.birth_date
        FROM family_members fm_self
        JOIN family_members fm ON fm.family_id = fm_self.family_id
        JOIN users u ON u.id = fm.user_id
        WHERE fm_self.user_id = $1
          AND fm_self.is_active = TRUE
          AND fm.is_active = TRUE
          AND u.is_active = TRUE
          AND u.birth_date IS NOT NULL
        "#,
    )
    .bind(user_id)
    .fetch_all(&data.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            warn!(user_id = %user_id, "Failed to query family birthdays for user notifications: {err}");
            return;
        }
    };

    dispatch_due_candidates(data, &candidates, Utc::now()).await;
}

/// Clears same-year/future birthday notification dispatch records when a member's DOB changes
/// so family members receive accurate reminders for the corrected date.
pub async fn reset_future_birthday_dispatches_for_user(db: &PgPool, user_id: Uuid, from_year: i32) {
    if let Err(err) = sqlx::query(
        r#"
        DELETE FROM birthday_notification_dispatches
        WHERE celebrant_user_id = $1 AND target_year >= $2
        "#,
    )
    .bind(user_id)
    .bind(from_year)
    .execute(db)
    .await
    {
        warn!(user_id = %user_id, "Failed to reset future birthday dispatches: {err}");
    }
}

async fn dispatch_due_candidates(
    data: &AppState,
    candidates: &[MemberBirthdayCandidate],
    now: DateTime<Utc>,
) {
    let today = now.date_naive();

    for candidate in candidates {
        let Some((occ, stage)) = determine_birthday_reminder_stage(candidate.birth_date, today)
        else {
            continue;
        };

        dispatch_single_candidate(data, candidate, occ, stage, now).await;
    }
}

async fn dispatch_single_candidate(
    data: &AppState,
    candidate: &MemberBirthdayCandidate,
    occ: BirthdayOccurrence,
    stage: BirthdayReminderStage,
    now: DateTime<Utc>,
) {
    let mut tx = match data.db.begin().await {
        Ok(tx) => tx,
        Err(err) => {
            warn!("Failed to start birthday dispatch transaction: {err}");
            return;
        }
    };

    let claimed_id: Option<Uuid> = match sqlx::query_scalar(
        r#"
        INSERT INTO birthday_notification_dispatches (
            id, family_id, celebrant_user_id, target_year, stage, dispatched_at
        )
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (family_id, celebrant_user_id, target_year, stage) DO NOTHING
        RETURNING id
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(candidate.family_id)
    .bind(candidate.user_id)
    .bind(occ.target_year)
    .bind(stage.as_str())
    .bind(now)
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(id) => id,
        Err(err) => {
            warn!("Failed to claim birthday notification dispatch row: {err}");
            return;
        }
    };

    if claimed_id.is_none() {
        return;
    }

    let event = build_birthday_event(candidate, occ, stage);
    if let Err(err) =
        persist_family_event_in_tx(&mut tx, candidate.family_id, &event, None, now, Locale::En)
            .await
    {
        warn!("Failed to persist birthday reminder notification rows: {err}");
        return;
    }

    if let Err(err) = tx.commit().await {
        warn!("Failed to commit birthday reminder transaction: {err}");
        return;
    }

    data.family_hub.broadcast(candidate.family_id, event);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_birthday_realtime_event_with_member_avatar_and_age() {
        let fid = Uuid::new_v4();
        let uid = Uuid::new_v4();
        let candidate = MemberBirthdayCandidate {
            family_id: fid,
            user_id: uid,
            member_name: "Keza Clarisse".to_string(),
            avatar_url: Some("https://cdn.example.com/keza.png".to_string()),
            birth_date: NaiveDate::from_ymd_opt(1996, 12, 20).unwrap(),
        };
        let today = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let (occ, stage) = determine_birthday_reminder_stage(candidate.birth_date, today).unwrap();
        assert_eq!(stage, BirthdayReminderStage::TwoWeeks);

        let event = build_birthday_event(&candidate, occ, stage);
        assert_eq!(event.family_id(), Some(fid));
        assert_eq!(
            event.actor_profile(),
            Some(("Keza Clarisse", Some("https://cdn.example.com/keza.png")))
        );
        assert!(event.format_notification(Locale::En).contains("in 2 weeks"));
        assert!(
            event
                .format_notification(Locale::Rw)
                .contains("mu byumweru 2")
        );
    }
}
