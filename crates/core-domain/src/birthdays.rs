use chrono::{Datelike, Months, NaiveDate};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Five staged advance reminder milestones leading up to a family member's birthday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BirthdayReminderStage {
    OneMonth,
    TwoWeeks,
    FiveDays,
    OneDay,
    DayOf,
}

impl BirthdayReminderStage {
    pub const ALL: [Self; 5] = [
        Self::OneMonth,
        Self::TwoWeeks,
        Self::FiveDays,
        Self::OneDay,
        Self::DayOf,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OneMonth => "one_month",
            Self::TwoWeeks => "two_weeks",
            Self::FiveDays => "five_days",
            Self::OneDay => "one_day",
            Self::DayOf => "day_of",
        }
    }
}

/// Resolved upcoming celebration occurrence for a member's date of birth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BirthdayOccurrence {
    pub next_date: NaiveDate,
    pub target_year: i32,
    pub days_until: i64,
    pub turning_age: u32,
}

/// Maps a member's date of birth onto `year`, clamping Feb 29 to Feb 28 in non-leap years.
pub fn birthday_on_year(birth_date: NaiveDate, year: i32) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(year, birth_date.month(), birth_date.day()).or_else(|| {
        if birth_date.month() == 2 && birth_date.day() == 29 {
            NaiveDate::from_ymd_opt(year, 2, 28)
        } else {
            None
        }
    })
}

/// Computes the next upcoming birthday occurrence relative to `today` (inclusive of today).
pub fn next_birthday_occurrence(
    birth_date: NaiveDate,
    today: NaiveDate,
) -> Option<BirthdayOccurrence> {
    let this_year_date = birthday_on_year(birth_date, today.year())?;
    let target_year = if this_year_date >= today {
        today.year()
    } else {
        today.year() + 1
    };
    let next_date = birthday_on_year(birth_date, target_year)?;
    let days_until = (next_date - today).num_days();
    let turning_age = u32::try_from((target_year - birth_date.year()).max(0)).ok()?;

    Some(BirthdayOccurrence {
        next_date,
        target_year,
        days_until,
        turning_age,
    })
}

/// Determines which staged advance birthday notification (if any) should be active on `today`.
///
/// Stages form non-overlapping brackets so each milestone fires at most once per `(year, stage)`
/// without replaying older stages:
/// - `DayOf`: on the birthday (`days_until == 0`)
/// - `OneDay`: 1 day before (`days_until == 1`)
/// - `FiveDays`: 2..=5 days before
/// - `TwoWeeks`: 6..=14 days before
/// - `OneMonth`: from 1 calendar month before up to 15 days before
pub fn determine_birthday_reminder_stage(
    birth_date: NaiveDate,
    today: NaiveDate,
) -> Option<(BirthdayOccurrence, BirthdayReminderStage)> {
    let occ = next_birthday_occurrence(birth_date, today)?;
    let stage = match occ.days_until {
        0 => BirthdayReminderStage::DayOf,
        1 => BirthdayReminderStage::OneDay,
        2..=5 => BirthdayReminderStage::FiveDays,
        6..=14 => BirthdayReminderStage::TwoWeeks,
        _ => {
            let one_month_mark = occ.next_date.checked_sub_months(Months::new(1))?;
            if today >= one_month_mark {
                BirthdayReminderStage::OneMonth
            } else {
                return None;
            }
        }
    };

    Some((occ, stage))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_upcoming_birthday_across_year_boundary_and_leap_day() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();

        let upcoming_dec = NaiveDate::from_ymd_opt(1995, 12, 20).unwrap();
        let occ_dec = next_birthday_occurrence(upcoming_dec, today).unwrap();
        assert_eq!(
            occ_dec.next_date,
            NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()
        );
        assert_eq!(occ_dec.target_year, 2026);
        assert_eq!(occ_dec.days_until, 14);
        assert_eq!(occ_dec.turning_age, 31);

        let passed_nov = NaiveDate::from_ymd_opt(1990, 11, 15).unwrap();
        let occ_nov = next_birthday_occurrence(passed_nov, today).unwrap();
        assert_eq!(
            occ_nov.next_date,
            NaiveDate::from_ymd_opt(2027, 11, 15).unwrap()
        );
        assert_eq!(occ_nov.target_year, 2027);
        assert_eq!(occ_nov.turning_age, 37);

        let leap_dob = NaiveDate::from_ymd_opt(2000, 2, 29).unwrap();
        let occ_leap_2027 = next_birthday_occurrence(leap_dob, today).unwrap();
        assert_eq!(
            occ_leap_2027.next_date,
            NaiveDate::from_ymd_opt(2027, 2, 28).unwrap()
        );
        assert_eq!(occ_leap_2027.turning_age, 27);

        let leap_year_today = NaiveDate::from_ymd_opt(2028, 2, 1).unwrap();
        let occ_leap_2028 = next_birthday_occurrence(leap_dob, leap_year_today).unwrap();
        assert_eq!(
            occ_leap_2028.next_date,
            NaiveDate::from_ymd_opt(2028, 2, 29).unwrap()
        );
        assert_eq!(occ_leap_2028.turning_age, 28);
    }

    #[test]
    fn determines_all_five_reminder_stages_accurately() {
        let dob = NaiveDate::from_ymd_opt(1998, 1, 20).unwrap();

        // More than 1 month before -> None
        assert_eq!(
            determine_birthday_reminder_stage(dob, NaiveDate::from_ymd_opt(2026, 12, 19).unwrap()),
            None
        );
        // Exactly 1 month before -> OneMonth
        assert_eq!(
            determine_birthday_reminder_stage(dob, NaiveDate::from_ymd_opt(2026, 12, 20).unwrap())
                .map(|(_, s)| s),
            Some(BirthdayReminderStage::OneMonth)
        );
        // 15 days before -> still OneMonth bracket
        assert_eq!(
            determine_birthday_reminder_stage(dob, NaiveDate::from_ymd_opt(2027, 1, 5).unwrap())
                .map(|(_, s)| s),
            Some(BirthdayReminderStage::OneMonth)
        );
        // 14 days (2 weeks) before -> TwoWeeks
        assert_eq!(
            determine_birthday_reminder_stage(dob, NaiveDate::from_ymd_opt(2027, 1, 6).unwrap())
                .map(|(_, s)| s),
            Some(BirthdayReminderStage::TwoWeeks)
        );
        // 5 days before -> FiveDays
        assert_eq!(
            determine_birthday_reminder_stage(dob, NaiveDate::from_ymd_opt(2027, 1, 15).unwrap())
                .map(|(_, s)| s),
            Some(BirthdayReminderStage::FiveDays)
        );
        // 1 day before -> OneDay
        assert_eq!(
            determine_birthday_reminder_stage(dob, NaiveDate::from_ymd_opt(2027, 1, 19).unwrap())
                .map(|(_, s)| s),
            Some(BirthdayReminderStage::OneDay)
        );
        // On birthday -> DayOf
        assert_eq!(
            determine_birthday_reminder_stage(dob, NaiveDate::from_ymd_opt(2027, 1, 20).unwrap())
                .map(|(_, s)| s),
            Some(BirthdayReminderStage::DayOf)
        );
    }
}
