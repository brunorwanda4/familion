use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::realtime::RealtimeEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
#[schema(example = "head")]
pub enum FamilyRole {
    Head,
    Custodian,
    Member,
}

impl FamilyRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            FamilyRole::Head => "head",
            FamilyRole::Custodian => "custodian",
            FamilyRole::Member => "member",
        }
    }

    pub fn can_transact(&self) -> bool {
        matches!(self, FamilyRole::Head | FamilyRole::Custodian)
    }

    pub fn can_authorize(&self) -> bool {
        matches!(self, FamilyRole::Head)
    }
}

/// Real-world family relationship role shown to the user based on their gender.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(example = "father")]
pub enum FamilyRelationship {
    Father,
    Uncle,
    Son,
    Grandfather,
    Brother,
    Husband,
    Mother,
    Aunt,
    Daughter,
    Grandmother,
    Sister,
    Wife,
    Other,
}

impl FamilyRelationship {
    pub const MALE_ROLES: &'static [Self] = &[
        Self::Father,
        Self::Uncle,
        Self::Son,
        Self::Grandfather,
        Self::Brother,
        Self::Husband,
        Self::Other,
    ];

    pub const FEMALE_ROLES: &'static [Self] = &[
        Self::Mother,
        Self::Aunt,
        Self::Daughter,
        Self::Grandmother,
        Self::Sister,
        Self::Wife,
        Self::Other,
    ];

    pub const ALL_ROLES: &'static [Self] = &[
        Self::Father,
        Self::Mother,
        Self::Uncle,
        Self::Aunt,
        Self::Son,
        Self::Daughter,
        Self::Grandfather,
        Self::Grandmother,
        Self::Brother,
        Self::Sister,
        Self::Husband,
        Self::Wife,
        Self::Other,
    ];

    pub fn normalize_gender(gender: &str) -> &'static str {
        match gender.trim().to_ascii_uppercase().as_str() {
            "MALE" | "M" => "MALE",
            "FEMALE" | "F" => "FEMALE",
            _ => "OTHER",
        }
    }

    pub fn gender_scope_key(gender: &str) -> &'static str {
        match Self::normalize_gender(gender) {
            "MALE" => "male",
            "FEMALE" => "female",
            _ => "all",
        }
    }

    pub fn for_gender(gender: &str) -> &'static [Self] {
        match Self::normalize_gender(gender) {
            "MALE" => Self::MALE_ROLES,
            "FEMALE" => Self::FEMALE_ROLES,
            _ => Self::ALL_ROLES,
        }
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Father => "father",
            Self::Uncle => "uncle",
            Self::Son => "son",
            Self::Grandfather => "grandfather",
            Self::Brother => "brother",
            Self::Husband => "husband",
            Self::Mother => "mother",
            Self::Aunt => "aunt",
            Self::Daughter => "daughter",
            Self::Grandmother => "grandmother",
            Self::Sister => "sister",
            Self::Wife => "wife",
            Self::Other => "other",
        }
    }

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Father => "members.family_role_father",
            Self::Uncle => "members.family_role_uncle",
            Self::Son => "members.family_role_son",
            Self::Grandfather => "members.family_role_grandfather",
            Self::Brother => "members.family_role_brother",
            Self::Husband => "members.family_role_husband",
            Self::Mother => "members.family_role_mother",
            Self::Aunt => "members.family_role_aunt",
            Self::Daughter => "members.family_role_daughter",
            Self::Grandmother => "members.family_role_grandmother",
            Self::Sister => "members.family_role_sister",
            Self::Wife => "members.family_role_wife",
            Self::Other => "members.family_role_other",
        }
    }

    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "father" => Some(Self::Father),
            "uncle" => Some(Self::Uncle),
            "son" => Some(Self::Son),
            "grandfather" => Some(Self::Grandfather),
            "brother" => Some(Self::Brother),
            "husband" => Some(Self::Husband),
            "mother" => Some(Self::Mother),
            "aunt" => Some(Self::Aunt),
            "daughter" => Some(Self::Daughter),
            "grandmother" => Some(Self::Grandmother),
            "sister" => Some(Self::Sister),
            "wife" => Some(Self::Wife),
            "other" => Some(Self::Other),
            _ => None,
        }
    }

    pub fn normalize_slug(raw: &str) -> Option<&'static str> {
        Self::from_slug(raw).map(Self::slug)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Family {
    #[schema(example = "9a756613-263a-4467-9d7a-11239c04901f")]
    pub id: Uuid,
    #[schema(example = "Umuryango w'Abahire")]
    pub name: String,
    #[schema(example = "Rwanda & Diaspora joint custody ledger")]
    pub description: Option<String>,
    #[schema(example = "RWF")]
    pub currency: String,
    #[schema(example = "HK0N")]
    pub invite_code: Option<String>,
    #[schema(example = "415d18d4-5487-432a-bb3b-31d7f6b96e47")]
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct FamilyWithRole {
    #[schema(example = "9a756613-263a-4467-9d7a-11239c04901f")]
    pub id: Uuid,
    #[schema(example = "Umuryango w'Abahire")]
    pub name: String,
    #[schema(example = "Rwanda & Diaspora joint custody ledger")]
    pub description: Option<String>,
    #[schema(example = "RWF")]
    pub currency: String,
    pub role: FamilyRole,
    #[serde(default)]
    #[schema(example = "father")]
    pub relationship_role: Option<String>,
    #[schema(example = "HK0N")]
    pub invite_code: Option<String>,
    #[serde(default)]
    #[schema(example = "415d18d4-5487-432a-bb3b-31d7f6b96e47")]
    pub created_by: Option<Uuid>,
    pub joined_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct FamilyMember {
    #[schema(example = "a11e8605-7f41-45ec-b91b-68936ef11d51")]
    pub id: Uuid,
    #[schema(example = "9a756613-263a-4467-9d7a-11239c04901f")]
    pub family_id: Uuid,
    #[schema(example = "415d18d4-5487-432a-bb3b-31d7f6b96e47")]
    pub user_id: Uuid,
    pub role: FamilyRole,
    #[schema(example = true)]
    pub is_active: bool,
    pub joined_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct FamilyMemberView {
    #[schema(example = "a11e8605-7f41-45ec-b91b-68936ef11d51")]
    pub id: Uuid,
    #[schema(example = "9a756613-263a-4467-9d7a-11239c04901f")]
    pub family_id: Uuid,
    #[schema(example = "415d18d4-5487-432a-bb3b-31d7f6b96e47")]
    pub user_id: Uuid,
    #[schema(example = "Bruno Hapiman")]
    pub full_name: String,
    #[serde(default)]
    #[schema(example = "https://lh3.googleusercontent.com/a/example")]
    pub avatar_url: Option<String>,
    #[serde(default)]
    #[schema(example = "1998-05-14")]
    pub birth_date: Option<NaiveDate>,
    #[schema(example = "+250788123456")]
    pub phone: String,
    #[schema(example = "Papa")]
    pub display_name: Option<String>,
    pub role: FamilyRole,
    #[serde(default)]
    #[schema(example = "father")]
    pub relationship_role: Option<String>,
    #[schema(example = true)]
    pub is_active: bool,
    pub joined_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PendingFamilyInvite {
    #[schema(example = "550e8400-e29b-41d4-a716-446655440000")]
    pub id: Uuid,
    #[schema(example = "9a756613-263a-4467-9d7a-11239c04901f")]
    pub family_id: Uuid,
    #[schema(example = "Umuryango w'Abahire")]
    pub family_name: String,
    #[schema(example = "Bruno Hapiman")]
    pub invited_by_name: String,
    #[schema(example = "+250788123456")]
    pub invited_phone: String,
    pub role: FamilyRole,
    #[schema(example = "PENDING")]
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct FamilyJoinRequestView {
    pub id: Uuid,
    pub family_id: Uuid,
    pub family_name: String,
    pub user_id: Uuid,
    pub full_name: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    pub phone: String,
    #[serde(default)]
    pub gender: String,
    #[serde(default)]
    pub relationship_role: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct UserNotificationView {
    pub id: Uuid,
    #[schema(value_type = Object)]
    pub event: RealtimeEvent,
    pub is_read: bool,
    pub created_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::FamilyRelationship;

    #[test]
    fn gender_filtering_separates_male_and_female_family_roles() {
        let male = FamilyRelationship::for_gender("MALE");
        assert!(male.contains(&FamilyRelationship::Father));
        assert!(male.contains(&FamilyRelationship::Uncle));
        assert!(male.contains(&FamilyRelationship::Son));
        assert!(male.contains(&FamilyRelationship::Grandfather));
        assert!(male.contains(&FamilyRelationship::Other));
        assert!(!male.contains(&FamilyRelationship::Mother));
        assert!(!male.contains(&FamilyRelationship::Daughter));

        let female = FamilyRelationship::for_gender("female");
        assert!(female.contains(&FamilyRelationship::Mother));
        assert!(female.contains(&FamilyRelationship::Aunt));
        assert!(female.contains(&FamilyRelationship::Daughter));
        assert!(female.contains(&FamilyRelationship::Grandmother));
        assert!(female.contains(&FamilyRelationship::Other));
        assert!(!female.contains(&FamilyRelationship::Father));
        assert!(!female.contains(&FamilyRelationship::Son));

        let other = FamilyRelationship::for_gender("OTHER");
        assert_eq!(other.len(), FamilyRelationship::ALL_ROLES.len());

        assert_eq!(FamilyRelationship::normalize_gender(" m "), "MALE");
        assert_eq!(FamilyRelationship::normalize_gender("f"), "FEMALE");
        assert_eq!(FamilyRelationship::gender_scope_key("male"), "male");
        assert_eq!(FamilyRelationship::gender_scope_key("female"), "female");
        assert_eq!(FamilyRelationship::gender_scope_key("other"), "all");
    }

    #[test]
    fn relationship_slug_roundtrips() {
        for rel in FamilyRelationship::ALL_ROLES {
            assert_eq!(FamilyRelationship::from_slug(rel.slug()), Some(*rel));
            assert_eq!(
                FamilyRelationship::normalize_slug(&rel.slug().to_uppercase()),
                Some(rel.slug())
            );
        }
        assert_eq!(FamilyRelationship::from_slug("unknown"), None);
    }
}
