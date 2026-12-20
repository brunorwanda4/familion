//! Pure planning-board snapshot & relative date formatters for `Screen::Projects`.

use std::collections::HashSet;

use chrono::{DateTime, Datelike, NaiveDate, Utc, Weekday};
use gpui_kit::Hsla;
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use umuryango_core_domain::models::{Project, ProjectItemKind, ProjectStatus};
use umuryango_core_domain::next_birthday_occurrence;
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::screens::dashboard::formatters::{
    format_compact_short, format_month_year_short, format_rwf, format_short_month_day,
    month_short_name,
};
use crate::state::AppState;
use crate::theme::SemanticTheme;

const BIRTHDAY_EVENT_ID_SALT: u128 = 0x4249_5254_4844_4159;

#[derive(Debug, Clone)]
pub struct ProjectsHeroViewModel {
    pub caption_caps: String,
    pub funded_pct_text: String,
    pub saved_total_text: String,
    pub target_sub_text: String,
    pub saved_compact: String,
    pub remaining_compact: String,
    pub upcoming_label: String,
    pub has_savings_targets: bool,
}

#[derive(Debug, Clone)]
pub struct SavingsCardItem {
    pub id: Uuid,
    pub title: String,
    pub subtitle: String,
    pub progress_text: String,
    pub pct: i32,
    pub remaining: Decimal,
    pub wallet_name: Option<String>,
    pub is_completed: bool,
    pub bar_color: Hsla,
}

#[derive(Debug, Clone)]
pub struct EventRowItem {
    pub id: Uuid,
    pub month_badge: String,
    pub day_badge: String,
    pub title: String,
    pub organizer_subtitle: Option<String>,
    pub status_text: String,
    pub is_linked: bool,
    pub is_birthday: bool,
    pub is_birthday_today: bool,
    pub remaining: Decimal,
    pub wallet_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TaskRowItem {
    pub id: Uuid,
    pub title: String,
    pub assignee_subtitle: Option<String>,
    pub due_label: String,
    pub is_completed: bool,
}

#[derive(Debug, Clone)]
pub struct ProjectsBoardSnapshot {
    pub hero: ProjectsHeroViewModel,
    pub savings_cards: Vec<SavingsCardItem>,
    pub event_rows: Vec<EventRowItem>,
    pub task_rows: Vec<TaskRowItem>,
}

impl ProjectsBoardSnapshot {
    pub fn compute(state: &AppState, now: DateTime<Utc>, theme: &SemanticTheme) -> Self {
        let locale = state.locale;
        let today = now.date_naive();

        let birthday_rows = build_birthday_event_rows(state, today, now, locale);

        let mut total_saved = Decimal::ZERO;
        let mut total_target = Decimal::ZERO;
        let mut upcoming_count = birthday_rows.len();

        for p in &state.projects {
            let done = p.is_completed || p.status == ProjectStatus::Completed;
            if !done {
                upcoming_count += 1;
            }
            if p.is_linked_to_savings() {
                total_saved += p.allocated_amount;
                total_target += p.target_amount;
            }
        }

        let remaining_total = (total_target - total_saved).max(Decimal::ZERO);
        let funded_tenths = if total_target > Decimal::ZERO {
            ((total_saved * Decimal::from(1000)) / total_target)
                .round()
                .to_f64()
                .unwrap_or(0.0)
                .clamp(0.0, 1000.0)
                / 10.0
        } else {
            0.0
        };
        let funded_pct_text =
            t(locale, "projects.funded_pct_label").replace("{pct}", &format!("{funded_tenths:.1}"));
        let target_rwf = format_rwf(total_target);

        let upcoming_label = if upcoming_count == 1 {
            t(locale, "projects.item_single")
        } else {
            t(locale, "projects.items_count").replace("{count}", &upcoming_count.to_string())
        };

        let hero = ProjectsHeroViewModel {
            caption_caps: t(locale, "projects.hero_committed_caps"),
            funded_pct_text,
            saved_total_text: format_rwf(total_saved),
            target_sub_text: t(locale, "projects.combined_target_sub")
                .replace("{target}", &target_rwf),
            saved_compact: format_compact_short(total_saved),
            remaining_compact: format_compact_short(remaining_total),
            upcoming_label,
            has_savings_targets: total_target > Decimal::ZERO,
        };

        let bar_palette = [
            theme.primary_hover,
            theme.warning_color,
            theme.income_color,
            theme.primary,
        ];

        let mut savings_raw: Vec<&Project> = state
            .projects
            .iter()
            .filter(|p| p.is_linked_to_savings())
            .collect();
        savings_raw.sort_by_key(|p| {
            (
                p.is_completed || p.status == ProjectStatus::Completed,
                p.target_end_date.unwrap_or(NaiveDate::MAX),
                std::cmp::Reverse(p.updated_at),
            )
        });

        let savings_cards = savings_raw
            .into_iter()
            .enumerate()
            .map(|(idx, p)| {
                let pct = p.funding_pct();
                let wallet_name = p.linked_wallet_id.map(|wid| state.wallet_name(wid));
                let subtitle =
                    build_savings_subtitle(state, p, wallet_name.as_deref(), locale, today);
                let progress_text = format!(
                    "{} / {} RWF",
                    format_compact_short(p.allocated_amount),
                    format_compact_short(p.target_amount)
                );

                SavingsCardItem {
                    id: p.id,
                    title: p.name.clone(),
                    subtitle,
                    progress_text,
                    pct,
                    remaining: p.remaining_amount(),
                    wallet_name,
                    is_completed: p.is_completed || p.status == ProjectStatus::Completed,
                    bar_color: bar_palette[idx % bar_palette.len()],
                }
            })
            .collect();

        let mut sortable_events: Vec<(EventSortKey, EventRowItem)> = birthday_rows;

        for p in state
            .projects
            .iter()
            .filter(|p| p.item_kind == ProjectItemKind::Event)
        {
            let (month_badge, day_badge) = match p.target_end_date {
                Some(d) => (
                    month_short_name(locale, d.month()).to_uppercase(),
                    format!("{:02}", d.day()),
                ),
                None => (
                    t(locale, "projects.upcoming_caps")
                        .chars()
                        .take(3)
                        .collect::<String>(),
                    "--".to_string(),
                ),
            };
            let organizer_subtitle = p
                .assigned_to
                .and_then(|uid| state.actor_name(uid))
                .map(|name| t(locale, "projects.assigned_to_prefix").replace("{name}", &name));
            let is_linked = p.is_linked_to_savings();
            let status_text = if is_linked {
                t(locale, "projects.linked_funded_pct")
                    .replace("{pct}", &p.funding_pct().to_string())
            } else {
                t(locale, "projects.no_money_needed")
            };
            let is_completed = p.is_completed || p.status == ProjectStatus::Completed;
            let sort_key = (
                is_completed,
                p.target_end_date.unwrap_or(NaiveDate::MAX),
                2u8,
                std::cmp::Reverse(p.created_at),
                p.name.clone(),
            );

            sortable_events.push((
                sort_key,
                EventRowItem {
                    id: p.id,
                    month_badge,
                    day_badge,
                    title: p.name.clone(),
                    organizer_subtitle,
                    status_text,
                    is_linked,
                    is_birthday: false,
                    is_birthday_today: false,
                    remaining: p.remaining_amount(),
                    wallet_name: p.linked_wallet_id.map(|wid| state.wallet_name(wid)),
                },
            ));
        }

        sortable_events.sort_by(|(a, _), (b, _)| a.cmp(b));
        let event_rows = sortable_events.into_iter().map(|(_, row)| row).collect();

        let mut tasks_raw: Vec<&Project> = state
            .projects
            .iter()
            .filter(|p| p.item_kind == ProjectItemKind::Task)
            .collect();
        tasks_raw.sort_by_key(|p| {
            (
                p.is_completed || p.status == ProjectStatus::Completed,
                p.target_end_date.unwrap_or(NaiveDate::MAX),
                p.target_time.as_deref().unwrap_or("99:99").to_string(),
                std::cmp::Reverse(p.created_at),
            )
        });

        let task_rows = tasks_raw
            .into_iter()
            .map(|p| {
                let assignee_subtitle = p
                    .assigned_to
                    .and_then(|uid| state.actor_name(uid))
                    .map(|name| t(locale, "projects.assigned_to_prefix").replace("{name}", &name));
                let due_label = format_task_due_datetime(
                    locale,
                    p.target_end_date,
                    p.target_time.as_deref(),
                    today,
                );
                let is_completed = p.is_completed || p.status == ProjectStatus::Completed;

                TaskRowItem {
                    id: p.id,
                    title: p.name.clone(),
                    assignee_subtitle,
                    due_label,
                    is_completed,
                }
            })
            .collect();

        Self {
            hero,
            savings_cards,
            event_rows,
            task_rows,
        }
    }
}

type EventSortKey = (
    bool,
    NaiveDate,
    u8,
    std::cmp::Reverse<DateTime<Utc>>,
    String,
);

fn collect_birthday_candidates(state: &AppState) -> Vec<(Uuid, String, NaiveDate)> {
    let mut seen_users = HashSet::new();
    let mut candidates = Vec::new();

    if state.active_scope.is_family() {
        for member in state.family_members.iter().filter(|m| m.is_active) {
            if !seen_users.insert(member.user_id) {
                continue;
            }
            let dob = member.birth_date.or_else(|| {
                (member.user_id == state.user_id)
                    .then_some(state.user_birth_date)
                    .flatten()
            });
            let Some(dob) = dob else {
                continue;
            };

            let name = member
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .or_else(|| {
                    let full = member.full_name.trim();
                    (!full.is_empty()).then(|| full.to_string())
                })
                .or_else(|| {
                    if member.user_id == state.user_id {
                        let mine = state.user_name.trim();
                        (!mine.is_empty()).then(|| mine.to_string())
                    } else {
                        None
                    }
                })
                .unwrap_or_default();

            candidates.push((member.user_id, name, dob));
        }

        if let Some(dob) = state.user_birth_date
            && !state.user_id.is_nil()
            && seen_users.insert(state.user_id)
        {
            candidates.push((state.user_id, state.user_name.trim().to_string(), dob));
        }
    } else if let Some(dob) = state.user_birth_date {
        candidates.push((state.user_id, state.user_name.trim().to_string(), dob));
    }

    candidates
}

fn build_birthday_event_rows(
    state: &AppState,
    today: NaiveDate,
    now: DateTime<Utc>,
    locale: Locale,
) -> Vec<(EventSortKey, EventRowItem)> {
    collect_birthday_candidates(state)
        .into_iter()
        .filter_map(|(uid, name, dob)| {
            let occ = next_birthday_occurrence(dob, today)?;
            let is_today = occ.days_until == 0;
            let month_badge = month_short_name(locale, occ.next_date.month()).to_uppercase();
            let day_badge = format!("{:02}", occ.next_date.day());
            let title = if name.is_empty() {
                t(locale, "projects.birthday_my_title")
            } else {
                t(locale, "projects.birthday_event_title").replace("{name}", &name)
            };
            let badge = t(locale, "projects.birthday_badge");
            let organizer_subtitle = Some(if occ.turning_age > 0 {
                let age_key = if is_today {
                    "projects.birthday_turned_age_today"
                } else {
                    "projects.birthday_turning_age"
                };
                let age_text = t(locale, age_key).replace("{age}", &occ.turning_age.to_string());
                format!("{badge} · {age_text}")
            } else {
                badge
            });
            let status_text = if is_today {
                t(locale, "projects.birthday_today_badge")
            } else {
                format_relative_countdown(locale, occ.next_date, today)
            };
            let id = Uuid::from_u128(uid.as_u128() ^ BIRTHDAY_EVENT_ID_SALT);
            let sort_key = (
                false,
                occ.next_date,
                if is_today { 0u8 } else { 1u8 },
                std::cmp::Reverse(now),
                title.clone(),
            );

            Some((
                sort_key,
                EventRowItem {
                    id,
                    month_badge,
                    day_badge,
                    title,
                    organizer_subtitle,
                    status_text,
                    is_linked: false,
                    is_birthday: true,
                    is_birthday_today: is_today,
                    remaining: Decimal::ZERO,
                    wallet_name: None,
                },
            ))
        })
        .collect()
}

fn build_savings_subtitle(
    state: &AppState,
    p: &Project,
    wallet_name: Option<&str>,
    locale: Locale,
    today: NaiveDate,
) -> String {
    let mut parts = Vec::new();
    if let Some(date) = p.target_end_date {
        let rel = format_relative_countdown(locale, date, today);
        let date_str = if date.year() == today.year() {
            format_short_month_day(locale, date)
        } else {
            format_month_year_short(locale, date)
        };
        parts.push(format!("{rel} · {date_str}"));
    } else if let Some(desc) = p
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        parts.push(desc.to_string());
    } else {
        parts.push(t(locale, "projects.ongoing_label"));
    }

    if let Some(w_name) = wallet_name.filter(|w| !w.is_empty() && *w != "\u{2014}") {
        parts.push(w_name.to_string());
    } else if let Some(uid) = p.assigned_to
        && let Some(actor) = state.actor_name(uid)
    {
        parts.push(t(locale, "projects.assigned_to_prefix").replace("{name}", &actor));
    }

    parts.join(" · ")
}

pub fn format_relative_countdown(locale: Locale, date: NaiveDate, today: NaiveDate) -> String {
    let delta = (date - today).num_days();
    if delta < 0 {
        return t(locale, "projects.overdue_label");
    }
    if delta == 0 {
        return t(locale, "projects.today_label");
    }
    if delta == 1 {
        return t(locale, "projects.tomorrow_label");
    }
    if delta <= 13 {
        let day_name = weekday_name(locale, date.weekday());
        let same_week = delta < 7 && date.iso_week() == today.iso_week();
        let key = if same_week {
            "projects.this_weekday"
        } else {
            "projects.next_weekday"
        };
        return t(locale, key).replace("{day}", &day_name);
    }
    if delta < 25 {
        return t(locale, "projects.in_days").replace("{count}", &delta.to_string());
    }
    let months = ((delta + 15) / 30).max(1);
    if months == 1 {
        t(locale, "projects.in_one_month")
    } else {
        t(locale, "projects.in_months").replace("{count}", &months.to_string())
    }
}

pub fn format_task_due_label(locale: Locale, date: Option<NaiveDate>, today: NaiveDate) -> String {
    let Some(d) = date else {
        return t(locale, "projects.ongoing_label");
    };
    let delta = (d - today).num_days();
    if delta == 0 {
        return t(locale, "projects.today_label");
    }
    if delta == 1 {
        return t(locale, "projects.tomorrow_label");
    }
    if (2..=13).contains(&delta) {
        let day_name = weekday_name(locale, d.weekday());
        let key = if delta < 7 && d.iso_week() == today.iso_week() {
            "projects.this_weekday"
        } else {
            "projects.next_weekday"
        };
        return t(locale, key).replace("{day}", &day_name);
    }
    format_short_month_day(locale, d)
}

pub fn format_task_due_datetime(
    locale: Locale,
    date: Option<NaiveDate>,
    time: Option<&str>,
    today: NaiveDate,
) -> String {
    let base = format_task_due_label(locale, date, today);
    match time.map(str::trim).filter(|s| !s.is_empty()) {
        Some(t_str) => format!("{base} · {t_str}"),
        None => base,
    }
}

fn weekday_name(locale: Locale, day: Weekday) -> String {
    let key = match day {
        Weekday::Mon => "projects.weekday_mon",
        Weekday::Tue => "projects.weekday_tue",
        Weekday::Wed => "projects.weekday_wed",
        Weekday::Thu => "projects.weekday_thu",
        Weekday::Fri => "projects.weekday_fri",
        Weekday::Sat => "projects.weekday_sat",
        Weekday::Sun => "projects.weekday_sun",
    };
    t(locale, key)
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use umuryango_core_domain::models::{FamilyMemberView, FamilyRole};
    use umuryango_core_domain::scope::LedgerScope;

    use super::*;

    fn sample_project(
        name: &str,
        kind: ProjectItemKind,
        connect: bool,
        target: i64,
        allocated: i64,
        due: Option<NaiveDate>,
        completed: bool,
    ) -> Project {
        let now = Utc.with_ymd_and_hms(2026, 12, 5, 10, 0, 0).unwrap();
        Project {
            id: Uuid::new_v4(),
            scope: LedgerScope::Personal {
                user_id: Uuid::new_v4(),
            },
            name: name.to_string(),
            description: None,
            item_kind: kind,
            connect_to_savings: connect,
            linked_wallet_id: None,
            assigned_to: None,
            is_completed: completed,
            target_amount: Decimal::from(target),
            allocated_amount: Decimal::from(allocated),
            status: if completed {
                ProjectStatus::Completed
            } else {
                ProjectStatus::InProgress
            },
            start_date: None,
            target_end_date: due,
            target_time: None,
            created_by: Uuid::new_v4(),
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn board_snapshot_separates_savings_events_and_tasks_and_sums_targets() {
        let mut state = AppState {
            locale: Locale::En,
            ..Default::default()
        };
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 9, 0, 0).unwrap();

        state.projects.push(sample_project(
            "Sister's Wedding",
            ProjectItemKind::Savings,
            true,
            5_500_000,
            3_200_000,
            NaiveDate::from_ymd_opt(2027, 6, 12),
            false,
        ));
        state.projects.push(sample_project(
            "Brother's Birthday",
            ProjectItemKind::Event,
            true,
            200_000,
            150_000,
            NaiveDate::from_ymd_opt(2027, 1, 14),
            false,
        ));
        state.projects.push(sample_project(
            "Family Year-End Dinner",
            ProjectItemKind::Event,
            false,
            0,
            0,
            NaiveDate::from_ymd_opt(2026, 12, 25),
            false,
        ));
        let mut friday_task = sample_project(
            "Clean compound",
            ProjectItemKind::Task,
            false,
            0,
            0,
            NaiveDate::from_ymd_opt(2026, 12, 4),
            false,
        );
        friday_task.target_time = Some("14:30".to_string());
        state.projects.push(friday_task);
        state.projects.push(sample_project(
            "Verify wallets",
            ProjectItemKind::Task,
            false,
            0,
            0,
            NaiveDate::from_ymd_opt(2026, 12, 31),
            true,
        ));

        let snap = ProjectsBoardSnapshot::compute(&state, now, &state.theme);

        // Savings total = 3,200,000 + 150,000 = 3,350,000 of 5,700,000
        assert_eq!(snap.hero.saved_total_text, "3,350,000 RWF");
        assert_eq!(snap.hero.saved_compact, "3.35M");
        assert_eq!(snap.hero.remaining_compact, "2.35M");
        assert_eq!(snap.hero.upcoming_label, "4 Items");

        // Linked-to-savings section includes both Sister's Wedding and the funded Event
        assert_eq!(snap.savings_cards.len(), 2);
        // Events section includes both Events (one linked 75%, one zero-cost)
        assert_eq!(snap.event_rows.len(), 2);
        assert!(
            snap.event_rows
                .iter()
                .any(|e| !e.is_linked && e.status_text == "No Money Needed")
        );
        assert!(
            snap.event_rows
                .iter()
                .any(|e| e.is_linked && e.status_text == "Linked: 75% Funded")
        );
        // Tasks section includes both tasks with relative weekday + HH:MM label
        assert_eq!(snap.task_rows.len(), 2);
        assert_eq!(snap.task_rows[0].title, "Clean compound");
        assert_eq!(snap.task_rows[0].due_label, "This Friday · 14:30");
        assert!(snap.task_rows[1].is_completed);
    }

    #[test]
    fn family_scope_auto_generates_sorted_default_birthday_events_for_members() {
        let family_id = Uuid::new_v4();
        let self_id = Uuid::new_v4();
        let mama_id = Uuid::new_v4();
        let inactive_id = Uuid::new_v4();
        let now = Utc.with_ymd_and_hms(2026, 12, 6, 8, 0, 0).unwrap();

        let mut state = AppState {
            user_id: self_id,
            user_name: "Jean Paul".to_string(),
            user_birth_date: NaiveDate::from_ymd_opt(1996, 12, 6),
            active_scope: LedgerScope::Family { family_id },
            locale: Locale::En,
            ..Default::default()
        };

        state.family_members.push(FamilyMemberView {
            id: Uuid::new_v4(),
            family_id,
            user_id: self_id,
            full_name: "Jean Paul".to_string(),
            avatar_url: None,
            birth_date: None, // Falls back to state.user_birth_date
            phone: "+250788000001".to_string(),
            display_name: None,
            role: FamilyRole::Head,
            relationship_role: Some("son".to_string()),
            is_active: true,
            joined_at: now,
        });
        state.family_members.push(FamilyMemberView {
            id: Uuid::new_v4(),
            family_id,
            user_id: mama_id,
            full_name: "Marie Claire".to_string(),
            avatar_url: None,
            birth_date: NaiveDate::from_ymd_opt(1976, 1, 5),
            phone: "+250788000002".to_string(),
            display_name: Some("Mama".to_string()),
            role: FamilyRole::Custodian,
            relationship_role: Some("mother".to_string()),
            is_active: true,
            joined_at: now,
        });
        state.family_members.push(FamilyMemberView {
            id: Uuid::new_v4(),
            family_id,
            user_id: inactive_id,
            full_name: "Old Member".to_string(),
            avatar_url: None,
            birth_date: NaiveDate::from_ymd_opt(1990, 12, 7),
            phone: "+250788000003".to_string(),
            display_name: None,
            role: FamilyRole::Member,
            relationship_role: None,
            is_active: false,
            joined_at: now,
        });
        state.projects.push(sample_project(
            "Family Year-End Dinner",
            ProjectItemKind::Event,
            false,
            0,
            0,
            NaiveDate::from_ymd_opt(2026, 12, 25),
            false,
        ));

        let snap = ProjectsBoardSnapshot::compute(&state, now, &state.theme);

        // 2 active birthdays + 1 manual event (inactive excluded)
        assert_eq!(snap.hero.upcoming_label, "3 Items");
        assert_eq!(snap.event_rows.len(), 3);

        // First: today's birthday (Dec 6 -> turning 30)
        assert_eq!(snap.event_rows[0].month_badge, "DEC");
        assert_eq!(snap.event_rows[0].day_badge, "06");
        assert_eq!(snap.event_rows[0].title, "Jean Paul's Birthday");
        assert_eq!(
            snap.event_rows[0].organizer_subtitle.as_deref(),
            Some("Birthday · Turns 30 today")
        );
        assert_eq!(snap.event_rows[0].status_text, "Today");
        assert!(snap.event_rows[0].is_birthday);
        assert!(snap.event_rows[0].is_birthday_today);

        // Second: Dec 25 manual event
        assert_eq!(snap.event_rows[1].title, "Family Year-End Dinner");
        assert!(!snap.event_rows[1].is_birthday);

        // Third: Mama's birthday on Jan 5, 2027 -> turning 51 in 1 month
        assert_eq!(snap.event_rows[2].month_badge, "JAN");
        assert_eq!(snap.event_rows[2].day_badge, "05");
        assert_eq!(snap.event_rows[2].title, "Mama's Birthday");
        assert_eq!(
            snap.event_rows[2].organizer_subtitle.as_deref(),
            Some("Birthday · Turning 51")
        );
        assert_eq!(snap.event_rows[2].status_text, "Next Month");
        assert!(snap.event_rows[2].is_birthday);
        assert!(!snap.event_rows[2].is_birthday_today);
    }

    #[test]
    fn personal_scope_auto_generates_self_birthday_including_leap_day_and_rw_locale() {
        let user_id = Uuid::new_v4();
        let now = Utc.with_ymd_and_hms(2026, 12, 6, 8, 0, 0).unwrap();
        let state = AppState {
            user_id,
            user_name: String::new(),
            user_birth_date: NaiveDate::from_ymd_opt(2000, 2, 29),
            active_scope: LedgerScope::Personal { user_id },
            locale: Locale::Rw,
            ..Default::default()
        };

        let snap = ProjectsBoardSnapshot::compute(&state, now, &state.theme);
        assert_eq!(snap.event_rows.len(), 1);
        assert!(snap.event_rows[0].is_birthday);
        assert!(!snap.event_rows[0].is_birthday_today);
        assert_eq!(snap.event_rows[0].day_badge, "28");
        assert_eq!(
            snap.event_rows[0].title,
            t(Locale::Rw, "projects.birthday_my_title")
        );
    }

    #[test]
    fn bilingual_relative_countdown_and_time_formatting() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let tomorrow = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        let friday = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();

        assert_eq!(
            format_relative_countdown(Locale::Rw, today, today),
            "Uyu munsi"
        );
        assert_eq!(
            format_relative_countdown(Locale::Rw, tomorrow, today),
            "Ejo"
        );
        assert_eq!(
            format_task_due_label(Locale::Rw, Some(friday), today),
            "Kuwa Gatanu iki cyumweru"
        );
        assert_eq!(
            format_task_due_datetime(Locale::En, Some(today), Some("09:00"), today),
            "Today · 09:00"
        );
        assert_eq!(
            format_task_due_datetime(Locale::Rw, None, Some("18:45"), today),
            "Biri gukorwa · 18:45"
        );
    }
}
