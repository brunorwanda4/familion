use argon2::{
    Argon2,
    password_hash::{PasswordHasher, SaltString, rand_core::OsRng},
};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use sqlx::{Postgres, Transaction};
use umuryango_core_domain::birthdays::{BirthdayReminderStage, determine_birthday_reminder_stage};
use uuid::Uuid;

use crate::avatar::generate_avatar_data_uri_on;

use super::{
    DEMO_PASSWORD, FAMILY_ABAHIRE, FAMILY_AMAHORO, KIND_JOIN_REQ, KIND_MEMBER, KIND_PHONE_INVITE,
    SeedError, USER_BOSCO, USER_CLARISSE, USER_DIANE, USER_ERIC, USER_GASPARD, USER_PATRICK,
    demo_id,
};

#[derive(Debug, Clone)]
pub(crate) struct DemoUserSpec {
    pub id: Uuid,
    pub email: &'static str,
    pub phone: &'static str,
    pub full_name: &'static str,
    pub gender: &'static str,
    pub birth_date: NaiveDate,
    pub preferred_locale: &'static str,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DemoFamilySpec {
    pub id: Uuid,
    pub name: &'static str,
    pub description: &'static str,
    pub currency: &'static str,
    pub created_by: Uuid,
    pub invite_code: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DemoMemberSpec {
    pub id: Uuid,
    pub family_id: Uuid,
    pub user_id: Uuid,
    pub role: &'static str,
    pub display_name: &'static str,
    pub relationship_role: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DemoBirthdayInfo {
    pub celebrant_user_id: Uuid,
    pub celebrant_name: &'static str,
    pub next_birthday: NaiveDate,
    pub target_year: i32,
    pub turning_age: u32,
    pub stage: BirthdayReminderStage,
}

pub(crate) fn compute_diane_birth_date(today: NaiveDate) -> NaiveDate {
    let upcoming = today + Duration::days(3);
    NaiveDate::from_ymd_opt(1983, upcoming.month(), upcoming.day())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(1983, 2, 28).unwrap_or(NaiveDate::MIN))
}

pub(crate) fn build_demo_users(today: NaiveDate) -> Vec<DemoUserSpec> {
    let diane_dob = compute_diane_birth_date(today);
    let specs = [
        (
            USER_BOSCO,
            "bosco@familion.demo",
            "+250788100001",
            "Jean Bosco Habimana",
            "MALE",
            NaiveDate::from_ymd_opt(1980, 4, 12).unwrap_or(today),
            "rw",
        ),
        (
            USER_DIANE,
            "diane@familion.demo",
            "+250788100002",
            "Diane Mukamana",
            "FEMALE",
            diane_dob,
            "rw",
        ),
        (
            USER_ERIC,
            "eric@familion.demo",
            "+250788100003",
            "Eric Niyonzima",
            "MALE",
            NaiveDate::from_ymd_opt(1997, 8, 19).unwrap_or(today),
            "en",
        ),
        (
            USER_CLARISSE,
            "clarisse@familion.demo",
            "+250788100004",
            "Clarisse Uwase",
            "FEMALE",
            NaiveDate::from_ymd_opt(2008, 3, 22).unwrap_or(today),
            "rw",
        ),
        (
            USER_GASPARD,
            "gaspard@familion.demo",
            "+250788100005",
            "Gaspard Rukundo",
            "MALE",
            NaiveDate::from_ymd_opt(1954, 11, 8).unwrap_or(today),
            "rw",
        ),
        (
            USER_PATRICK,
            "patrick@familion.demo",
            "+250788100006",
            "Patrick Mugisha",
            "MALE",
            NaiveDate::from_ymd_opt(1994, 6, 15).unwrap_or(today),
            "en",
        ),
    ];

    specs
        .into_iter()
        .map(
            |(id, email, phone, full_name, gender, birth_date, preferred_locale)| {
                let avatar_url =
                    generate_avatar_data_uri_on(&id.to_string(), gender, Some(birth_date), today);
                DemoUserSpec {
                    id,
                    email,
                    phone,
                    full_name,
                    gender,
                    birth_date,
                    preferred_locale,
                    avatar_url,
                }
            },
        )
        .collect()
}

pub(crate) fn diane_birthday_info(today: NaiveDate) -> DemoBirthdayInfo {
    let diane_dob = compute_diane_birth_date(today);
    if let Some((occ, stage)) = determine_birthday_reminder_stage(diane_dob, today) {
        DemoBirthdayInfo {
            celebrant_user_id: USER_DIANE,
            celebrant_name: "Diane Mukamana",
            next_birthday: occ.next_date,
            target_year: occ.target_year,
            turning_age: occ.turning_age,
            stage,
        }
    } else {
        let next = today + Duration::days(3);
        DemoBirthdayInfo {
            celebrant_user_id: USER_DIANE,
            celebrant_name: "Diane Mukamana",
            next_birthday: next,
            target_year: next.year(),
            turning_age: u32::try_from((next.year() - diane_dob.year()).max(0)).unwrap_or(43),
            stage: BirthdayReminderStage::FiveDays,
        }
    }
}

pub(crate) fn demo_families() -> [DemoFamilySpec; 2] {
    [
        DemoFamilySpec {
            id: FAMILY_ABAHIRE,
            name: "Umuryango w'Abahire (Kigali)",
            description: "Joint Kigali and diaspora family custody ledger, savings goals, and household expenses.",
            currency: "RWF",
            created_by: USER_BOSCO,
            invite_code: "KGL1",
        },
        DemoFamilySpec {
            id: FAMILY_AMAHORO,
            name: "Urugo rw'Amahoro (Huye)",
            description: "Huye agribusiness cooperative and extended household fund.",
            currency: "RWF",
            created_by: USER_ERIC,
            invite_code: "HUY2",
        },
    ]
}

pub(crate) fn demo_members() -> [DemoMemberSpec; 7] {
    [
        DemoMemberSpec {
            id: demo_id(KIND_MEMBER, 1),
            family_id: FAMILY_ABAHIRE,
            user_id: USER_BOSCO,
            role: "head",
            display_name: "Papa Bosco",
            relationship_role: "father",
        },
        DemoMemberSpec {
            id: demo_id(KIND_MEMBER, 2),
            family_id: FAMILY_ABAHIRE,
            user_id: USER_DIANE,
            role: "treasurer",
            display_name: "Mama Diane",
            relationship_role: "mother",
        },
        DemoMemberSpec {
            id: demo_id(KIND_MEMBER, 3),
            family_id: FAMILY_ABAHIRE,
            user_id: USER_ERIC,
            role: "treasurer",
            display_name: "Eric (Diaspora)",
            relationship_role: "son",
        },
        DemoMemberSpec {
            id: demo_id(KIND_MEMBER, 4),
            family_id: FAMILY_ABAHIRE,
            user_id: USER_CLARISSE,
            role: "contributor",
            display_name: "Clarisse",
            relationship_role: "daughter",
        },
        DemoMemberSpec {
            id: demo_id(KIND_MEMBER, 5),
            family_id: FAMILY_ABAHIRE,
            user_id: USER_GASPARD,
            role: "observer",
            display_name: "Sogokuru Gaspard",
            relationship_role: "grandfather",
        },
        DemoMemberSpec {
            id: demo_id(KIND_MEMBER, 6),
            family_id: FAMILY_AMAHORO,
            user_id: USER_ERIC,
            role: "head",
            display_name: "Eric N.",
            relationship_role: "brother",
        },
        DemoMemberSpec {
            id: demo_id(KIND_MEMBER, 7),
            family_id: FAMILY_AMAHORO,
            user_id: USER_BOSCO,
            role: "treasurer",
            display_name: "Jean Bosco",
            relationship_role: "uncle",
        },
    ]
}

pub(crate) fn hash_demo_password() -> Result<String, SeedError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(DEMO_PASSWORD.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| SeedError::PasswordHash(err.to_string()))
}

pub(crate) async fn seed_users_and_families(
    tx: &mut Transaction<'_, Postgres>,
    now: DateTime<Utc>,
    users: &[DemoUserSpec],
    password_hash: &str,
) -> Result<(usize, usize, usize, usize, usize), SeedError> {
    let mut user_count = 0usize;
    for (idx, u) in users.iter().enumerate() {
        let created_at = now - Duration::days(120 - (idx as i64) * 10);
        sqlx::query(
            r#"
            INSERT INTO users (
                id, email, phone, full_name, gender, birth_date, avatar_url,
                password_hash, preferred_locale, is_active, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::app_locale, TRUE, $10, $11)
            ON CONFLICT (id) DO UPDATE SET
                email = EXCLUDED.email,
                phone = EXCLUDED.phone,
                full_name = EXCLUDED.full_name,
                gender = EXCLUDED.gender,
                birth_date = EXCLUDED.birth_date,
                avatar_url = EXCLUDED.avatar_url,
                password_hash = EXCLUDED.password_hash,
                preferred_locale = EXCLUDED.preferred_locale,
                is_active = TRUE,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(u.id)
        .bind(u.email)
        .bind(u.phone)
        .bind(u.full_name)
        .bind(u.gender)
        .bind(u.birth_date)
        .bind(u.avatar_url.as_deref())
        .bind(password_hash)
        .bind(u.preferred_locale)
        .bind(created_at)
        .bind(now)
        .execute(&mut **tx)
        .await?;
        user_count += 1;
    }

    let families = demo_families();
    let mut family_count = 0usize;
    for (idx, f) in families.iter().enumerate() {
        let created_at = now - Duration::days(90 - (idx as i64) * 30);
        sqlx::query(
            r#"
            INSERT INTO families (
                id, name, description, currency, created_by, invite_code, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                description = EXCLUDED.description,
                currency = EXCLUDED.currency,
                created_by = EXCLUDED.created_by,
                invite_code = EXCLUDED.invite_code,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(f.id)
        .bind(f.name)
        .bind(f.description)
        .bind(f.currency)
        .bind(f.created_by)
        .bind(f.invite_code)
        .bind(created_at)
        .bind(now)
        .execute(&mut **tx)
        .await?;
        family_count += 1;
    }

    let members = demo_members();
    let mut member_count = 0usize;
    for (idx, m) in members.iter().enumerate() {
        let joined_at = now - Duration::days(85 - (idx as i64) * 7);
        sqlx::query(
            r#"
            INSERT INTO family_members (
                id, family_id, user_id, role, display_name, relationship_role,
                is_active, joined_at, updated_at
            )
            VALUES ($1, $2, $3, $4::family_role, $5, $6, TRUE, $7, $8)
            ON CONFLICT (family_id, user_id) DO UPDATE SET
                role = EXCLUDED.role,
                display_name = EXCLUDED.display_name,
                relationship_role = EXCLUDED.relationship_role,
                is_active = TRUE,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(m.id)
        .bind(m.family_id)
        .bind(m.user_id)
        .bind(m.role)
        .bind(m.display_name)
        .bind(m.relationship_role)
        .bind(joined_at)
        .bind(now)
        .execute(&mut **tx)
        .await?;
        member_count += 1;
    }

    let invites = [
        (
            demo_id(KIND_PHONE_INVITE, 1),
            FAMILY_ABAHIRE,
            "+250788100002",
            USER_BOSCO,
            "CUSTODIAN",
            "ACCEPTED",
            now - Duration::days(78),
        ),
        (
            demo_id(KIND_PHONE_INVITE, 2),
            FAMILY_ABAHIRE,
            "+250788100003",
            USER_BOSCO,
            "CUSTODIAN",
            "ACCEPTED",
            now - Duration::days(71),
        ),
        (
            demo_id(KIND_PHONE_INVITE, 3),
            FAMILY_AMAHORO,
            "+250788100006",
            USER_ERIC,
            "MEMBER",
            "PENDING",
            now - Duration::days(2),
        ),
    ];

    let mut invite_count = 0usize;
    for (id, family_id, phone, invited_by, role, status, created_at) in invites {
        sqlx::query(
            r#"
            INSERT INTO family_phone_invites (
                id, family_id, invited_phone, invited_by_user_id, role, status, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (family_id, invited_phone) DO UPDATE SET
                invited_by_user_id = EXCLUDED.invited_by_user_id,
                role = EXCLUDED.role,
                status = EXCLUDED.status
            "#,
        )
        .bind(id)
        .bind(family_id)
        .bind(phone)
        .bind(invited_by)
        .bind(role)
        .bind(status)
        .bind(created_at)
        .execute(&mut **tx)
        .await?;
        invite_count += 1;
    }

    let join_requests = [
        (
            demo_id(KIND_JOIN_REQ, 1),
            FAMILY_ABAHIRE,
            USER_PATRICK,
            "brother",
            "PENDING",
            None::<Uuid>,
            None::<DateTime<Utc>>,
            now - Duration::hours(14),
        ),
        (
            demo_id(KIND_JOIN_REQ, 2),
            FAMILY_ABAHIRE,
            USER_CLARISSE,
            "daughter",
            "ACCEPTED",
            Some(USER_BOSCO),
            Some(now - Duration::days(64)),
            now - Duration::days(65),
        ),
        (
            demo_id(KIND_JOIN_REQ, 3),
            FAMILY_ABAHIRE,
            USER_GASPARD,
            "grandfather",
            "ACCEPTED",
            Some(USER_BOSCO),
            Some(now - Duration::days(57)),
            now - Duration::days(58),
        ),
        (
            demo_id(KIND_JOIN_REQ, 4),
            FAMILY_AMAHORO,
            USER_PATRICK,
            "other",
            "DECLINED",
            Some(USER_ERIC),
            Some(now - Duration::days(20)),
            now - Duration::days(22),
        ),
    ];

    let mut join_req_count = 0usize;
    for (id, family_id, user_id, rel_role, status, reviewed_by, reviewed_at, created_at) in
        join_requests
    {
        sqlx::query(
            r#"
            INSERT INTO family_join_requests (
                id, family_id, user_id, relationship_role, status,
                reviewed_by_user_id, reviewed_at, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (family_id, user_id) DO UPDATE SET
                relationship_role = EXCLUDED.relationship_role,
                status = EXCLUDED.status,
                reviewed_by_user_id = EXCLUDED.reviewed_by_user_id,
                reviewed_at = EXCLUDED.reviewed_at
            "#,
        )
        .bind(id)
        .bind(family_id)
        .bind(user_id)
        .bind(rel_role)
        .bind(status)
        .bind(reviewed_by)
        .bind(reviewed_at)
        .bind(created_at)
        .execute(&mut **tx)
        .await?;
        join_req_count += 1;
    }

    Ok((
        user_count,
        family_count,
        member_count,
        invite_count,
        join_req_count,
    ))
}
