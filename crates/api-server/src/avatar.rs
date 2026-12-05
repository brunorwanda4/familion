//! Age- and gender-aware DiceBear (`jonna` / `jonna-kids`) avatar generator.
//!
//! Generates deterministic SVG data-URI avatars when a new user registers via
//! phone number or signs up through Google OAuth without a Google profile photo.
//! Teenagers (`<= 19`) receive the younger `jonna-kids` companion style, while
//! adults and elders receive age- and gender-tailored `jonna` options.

use std::sync::LazyLock;

use chrono::{Datelike, NaiveDate, Utc};
use dicebear_core::{Avatar, Style};
use serde_json::{Value, json};

static JONNA_STYLE: LazyLock<Style> = LazyLock::new(|| {
    Style::from_str(dicebear_styles::JONNA).expect("valid embedded jonna DiceBear style")
});

static JONNA_KIDS_STYLE: LazyLock<Style> = LazyLock::new(|| {
    Style::from_str(dicebear_styles::JONNA_KIDS).expect("valid embedded jonna-kids DiceBear style")
});

/// Normalized gender category used to filter DiceBear style traits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarGender {
    Male,
    Female,
    Other,
}

impl AvatarGender {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_uppercase().as_str() {
            "MALE" => Self::Male,
            "FEMALE" => Self::Female,
            _ => Self::Other,
        }
    }
}

/// Age bracket controlling style selection (`jonna-kids` vs `jonna`) and age traits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarAgeGroup {
    Teen,
    YoungAdult,
    Adult,
    Senior,
}

/// Computes completed years of age on `today` for `birth_date`.
pub fn age_years(birth_date: NaiveDate, today: NaiveDate) -> i32 {
    let mut age = today.year() - birth_date.year();
    if (today.month(), today.day()) < (birth_date.month(), birth_date.day()) {
        age -= 1;
    }
    age
}

/// Maps an optional birth date to an [`AvatarAgeGroup`] on `today`.
pub fn age_group_from_birth_date(
    birth_date: Option<NaiveDate>,
    today: NaiveDate,
) -> AvatarAgeGroup {
    let Some(dob) = birth_date else {
        return AvatarAgeGroup::Adult;
    };
    match age_years(dob, today) {
        ..=19 => AvatarAgeGroup::Teen,
        20..=34 => AvatarAgeGroup::YoungAdult,
        35..=54 => AvatarAgeGroup::Adult,
        55.. => AvatarAgeGroup::Senior,
    }
}

/// Generates a deterministic `data:image/svg+xml;charset=utf-8,...` URI for a new user.
pub fn generate_default_avatar_uri(
    seed: &str,
    gender: &str,
    birth_date: Option<NaiveDate>,
) -> Option<String> {
    generate_avatar_data_uri_on(seed, gender, birth_date, Utc::now().date_naive())
}

/// Deterministic helper parameterized by `today` for reproducible testing.
pub fn generate_avatar_data_uri_on(
    seed: &str,
    gender: &str,
    birth_date: Option<NaiveDate>,
    today: NaiveDate,
) -> Option<String> {
    match render_avatar(
        seed,
        AvatarGender::parse(gender),
        age_group_from_birth_date(birth_date, today),
    ) {
        Ok(avatar) => Some(avatar.to_data_uri()),
        Err(err) => {
            tracing::warn!(%err, "Failed to generate DiceBear jonna avatar");
            None
        }
    }
}

/// Renders a DiceBear [`Avatar`] (`jonna-kids` for teens, `jonna` for adults/seniors).
pub fn render_avatar(
    seed: &str,
    gender: AvatarGender,
    age_group: AvatarAgeGroup,
) -> Result<Avatar, dicebear_core::Error> {
    let style = match age_group {
        AvatarAgeGroup::Teen => &*JONNA_KIDS_STYLE,
        AvatarAgeGroup::YoungAdult | AvatarAgeGroup::Adult | AvatarAgeGroup::Senior => {
            &*JONNA_STYLE
        }
    };
    let options = build_jonna_options(seed, gender, age_group);
    Avatar::new(style, options)
}

/// Builds validated DiceBear options tailored to `gender` and `age_group`.
pub fn build_jonna_options(seed: &str, gender: AvatarGender, age_group: AvatarAgeGroup) -> Value {
    match age_group {
        AvatarAgeGroup::Teen => build_teen_options(seed, gender),
        _ => build_adult_options(seed, gender, age_group),
    }
}

fn build_teen_options(seed: &str, gender: AvatarGender) -> Value {
    let (hair, clothes, earrings_prob) = match gender {
        AvatarGender::Male => (
            vec![
                "afro", "beanie", "buzz", "cap", "capBack", "cornrows", "cowlick", "crop", "curls",
                "curtains", "fade", "highTop", "locs", "messy", "mop",
            ],
            vec![
                "arches",
                "backpack",
                "block",
                "cardigan",
                "crew",
                "dino",
                "dots",
                "duffleCoat",
                "dungarees",
                "hoodie",
                "jersey",
                "knitVest",
                "kurta",
                "polo",
                "puffer",
                "raglan",
                "ringer",
                "roundCollar",
                "scarf",
                "star",
                "tank",
                "turtleneck",
                "zigzag",
            ],
            0,
        ),
        AvatarGender::Female => (
            vec![
                "afro",
                "beanieLong",
                "bob",
                "bobPart",
                "bowBand",
                "boxBraids",
                "braid",
                "bucketHatBob",
                "capLong",
                "catBeanie",
                "clips",
                "coiledKnots",
                "cornrows",
                "curly",
                "curlyBob",
                "fringe",
                "headband",
                "headscarf",
                "headwrap",
                "locs",
                "long",
                "lowPigtails",
                "pigtails",
                "ponytail",
                "puffs",
                "shag",
                "spaceBuns",
                "sunHat",
                "topKnot",
                "twinBraids",
                "wavy",
            ],
            vec![
                "arches",
                "backpack",
                "block",
                "cardigan",
                "crew",
                "dots",
                "duffleCoat",
                "dungarees",
                "heart",
                "hoodie",
                "jersey",
                "knitVest",
                "kurta",
                "pinafore",
                "pinstripe",
                "polo",
                "puffer",
                "raglan",
                "ringer",
                "roundCollar",
                "scarf",
                "star",
                "tank",
                "turtleneck",
                "zigzag",
            ],
            40,
        ),
        AvatarGender::Other => (
            vec![
                "afro",
                "beanie",
                "beanieLong",
                "bob",
                "bobPart",
                "boxBraids",
                "braid",
                "bucketHat",
                "buzz",
                "cap",
                "capLong",
                "coiledKnots",
                "cornrows",
                "crop",
                "curls",
                "curly",
                "curlyBob",
                "curtains",
                "fade",
                "fringe",
                "headband",
                "highTop",
                "locs",
                "long",
                "messy",
                "mop",
                "ponytail",
                "puffs",
                "shag",
                "spaceBuns",
                "topKnot",
                "wavy",
            ],
            vec![
                "arches",
                "backpack",
                "block",
                "cardigan",
                "crew",
                "dots",
                "duffleCoat",
                "dungarees",
                "hoodie",
                "jersey",
                "knitVest",
                "kurta",
                "polo",
                "puffer",
                "raglan",
                "ringer",
                "roundCollar",
                "scarf",
                "star",
                "tank",
                "turtleneck",
                "zigzag",
            ],
            15,
        ),
    };

    json!({
        "seed": seed,
        "size": 256,
        "hairVariant": hair,
        "clothesVariant": clothes,
        "eyebrowsVariant": ["lifted", "raised", "soft", "tiny"],
        "eyesVariant": [
            "aside", "asleep", "downturned", "happy", "round",
            "sparkle", "squeezed", "tapered", "upward", "wink"
        ],
        "mouthVariant": ["aside", "beam", "content", "flat", "gap", "grin", "laugh", "smile", "teeth"],
        "detailsVariant": ["blush", "dimples", "freckles", "mole"],
        "detailsProbability": 35,
        "earringsVariant": ["hoop", "stud"],
        "earringsProbability": earrings_prob,
        "glassesVariant": ["panto", "square"],
        "glassesProbability": 15,
        "hairColor": [
            "#1f191c", "#2c282b", "#2f1f1b", "#3d241a", "#4a2c1f",
            "#553422", "#65402a", "#a2733f", "#d8ab52"
        ]
    })
}

fn build_adult_options(seed: &str, gender: AvatarGender, age_group: AvatarAgeGroup) -> Value {
    let hair = match (gender, age_group) {
        (AvatarGender::Male, AvatarAgeGroup::YoungAdult) => vec![
            "afro", "beanie", "buzz", "cap", "cornrows", "crop", "curls", "curtains", "fade",
            "highTop", "locs", "mop", "quiff", "sidePart", "swoop", "undercut",
        ],
        (AvatarGender::Male, AvatarAgeGroup::Adult) => vec![
            "afro",
            "bald",
            "bucketHat",
            "buzz",
            "cap",
            "cornrows",
            "crop",
            "curls",
            "curtains",
            "fade",
            "highTop",
            "locs",
            "mop",
            "quiff",
            "sidePart",
            "swoop",
            "undercut",
        ],
        (AvatarGender::Male, AvatarAgeGroup::Senior | AvatarAgeGroup::Teen) => vec![
            "afro", "bald", "balding", "buzz", "cornrows", "crop", "curls", "fade", "receding",
            "sidePart",
        ],
        (AvatarGender::Female, AvatarAgeGroup::YoungAdult) => vec![
            "afro",
            "beanieLong",
            "beret",
            "bob",
            "bobPart",
            "boxBraids",
            "braid",
            "bucketHatBob",
            "capLong",
            "coiledKnots",
            "cornrows",
            "curly",
            "curlyBob",
            "fringe",
            "halfUp",
            "headband",
            "headscarf",
            "headwrap",
            "locs",
            "long",
            "lowBun",
            "ponytail",
            "puffs",
            "shag",
            "spaceBuns",
            "sunHat",
            "topKnot",
            "twinBraids",
            "wavy",
        ],
        (AvatarGender::Female, AvatarAgeGroup::Adult) => vec![
            "afro",
            "beanieLong",
            "beret",
            "bob",
            "bobPart",
            "boxBraids",
            "braid",
            "coiledKnots",
            "cornrows",
            "curly",
            "curlyBob",
            "fringe",
            "halfUp",
            "headband",
            "headscarf",
            "headwrap",
            "locs",
            "long",
            "lowBun",
            "ponytail",
            "puffs",
            "shag",
            "sunHat",
            "topKnot",
            "wavy",
        ],
        (AvatarGender::Female, AvatarAgeGroup::Senior | AvatarAgeGroup::Teen) => vec![
            "afro",
            "bob",
            "bobPart",
            "boxBraids",
            "braid",
            "coiledKnots",
            "cornrows",
            "curly",
            "curlyBob",
            "headband",
            "headscarf",
            "headwrap",
            "locs",
            "long",
            "lowBun",
            "ponytail",
            "sunHat",
            "wavy",
        ],
        (AvatarGender::Other, AvatarAgeGroup::YoungAdult | AvatarAgeGroup::Adult) => vec![
            "afro",
            "beanie",
            "beret",
            "bob",
            "bobPart",
            "boxBraids",
            "braid",
            "buzz",
            "cap",
            "coiledKnots",
            "cornrows",
            "crop",
            "curls",
            "curly",
            "curlyBob",
            "curtains",
            "fade",
            "fringe",
            "halfUp",
            "headband",
            "headwrap",
            "highTop",
            "locs",
            "long",
            "lowBun",
            "mop",
            "ponytail",
            "puffs",
            "quiff",
            "shag",
            "sidePart",
            "topKnot",
            "undercut",
            "wavy",
        ],
        (AvatarGender::Other, AvatarAgeGroup::Senior | AvatarAgeGroup::Teen) => vec![
            "afro",
            "bald",
            "bob",
            "bobPart",
            "buzz",
            "coiledKnots",
            "cornrows",
            "crop",
            "curls",
            "curlyBob",
            "fade",
            "headwrap",
            "locs",
            "lowBun",
            "sidePart",
            "wavy",
        ],
    };

    let clothes = match (gender, age_group) {
        (AvatarGender::Male, AvatarAgeGroup::YoungAdult) => vec![
            "block",
            "cardigan",
            "crew",
            "dots",
            "dungarees",
            "grid",
            "hoodie",
            "knitVest",
            "kurta",
            "polo",
            "ringer",
            "roundCollar",
            "shirt",
            "tank",
            "turtleneck",
            "varsity",
            "vee",
            "wideStripe",
            "zigzag",
        ],
        (AvatarGender::Male, _) => vec![
            "blazer",
            "bowTie",
            "cardigan",
            "crew",
            "knitVest",
            "kurta",
            "pinstripe",
            "polo",
            "roundCollar",
            "scarf",
            "scrubs",
            "shirt",
            "tie",
            "turtleneck",
            "vee",
            "workVest",
        ],
        (AvatarGender::Female, AvatarAgeGroup::YoungAdult) => vec![
            "block",
            "cardigan",
            "crew",
            "dots",
            "dungarees",
            "grid",
            "hoodie",
            "knitVest",
            "kurta",
            "polo",
            "ringer",
            "roundCollar",
            "scarf",
            "scoop",
            "shirt",
            "tank",
            "turtleneck",
            "varsity",
            "vee",
            "wideStripe",
            "wrap",
            "zigzag",
        ],
        (AvatarGender::Female, _) => vec![
            "apron",
            "blazer",
            "cardigan",
            "crew",
            "dots",
            "knitVest",
            "kurta",
            "pinstripe",
            "polo",
            "roundCollar",
            "scarf",
            "scoop",
            "scrubs",
            "shirt",
            "turtleneck",
            "vee",
            "wrap",
        ],
        (AvatarGender::Other, AvatarAgeGroup::YoungAdult) => vec![
            "block",
            "cardigan",
            "crew",
            "dots",
            "dungarees",
            "grid",
            "hoodie",
            "knitVest",
            "kurta",
            "polo",
            "ringer",
            "roundCollar",
            "scarf",
            "shirt",
            "tank",
            "turtleneck",
            "varsity",
            "vee",
            "wideStripe",
            "zigzag",
        ],
        (AvatarGender::Other, _) => vec![
            "blazer",
            "cardigan",
            "crew",
            "knitVest",
            "kurta",
            "pinstripe",
            "polo",
            "roundCollar",
            "scarf",
            "shirt",
            "turtleneck",
            "vee",
            "workVest",
            "wrap",
        ],
    };

    let eyes = match gender {
        AvatarGender::Male => vec![
            "aside",
            "asleep",
            "downturned",
            "happy",
            "round",
            "tapered",
            "upturned",
            "upward",
            "wink",
        ],
        AvatarGender::Female => vec![
            "aside", "asleep", "happy", "lashes", "round", "tapered", "upturned", "upward", "wink",
        ],
        AvatarGender::Other => vec![
            "aside", "asleep", "happy", "round", "tapered", "upturned", "upward", "wink",
        ],
    };

    let mouth = match gender {
        AvatarGender::Male | AvatarGender::Other => vec![
            "aside", "beam", "cheer", "content", "flat", "grin", "laugh", "smile",
        ],
        AvatarGender::Female => vec![
            "aside",
            "beam",
            "cheer",
            "content",
            "fullLips",
            "grin",
            "laugh",
            "lips",
            "smile",
            "smilingFullLips",
        ],
    };

    let glasses = match gender {
        AvatarGender::Male => vec!["browline", "panto", "square"],
        AvatarGender::Female | AvatarGender::Other => vec!["browline", "catEye", "panto", "square"],
    };

    let (facial_hair_prob, earrings_prob) = match (gender, age_group) {
        (AvatarGender::Male, AvatarAgeGroup::YoungAdult) => (25, 0),
        (AvatarGender::Male, AvatarAgeGroup::Adult) => (45, 0),
        (AvatarGender::Male, AvatarAgeGroup::Senior | AvatarAgeGroup::Teen) => (65, 0),
        (AvatarGender::Female, AvatarAgeGroup::YoungAdult) => (0, 60),
        (AvatarGender::Female, _) => (0, 65),
        (AvatarGender::Other, AvatarAgeGroup::YoungAdult) => (10, 25),
        (AvatarGender::Other, AvatarAgeGroup::Adult) => (15, 25),
        (AvatarGender::Other, AvatarAgeGroup::Senior | AvatarAgeGroup::Teen) => (20, 30),
    };

    let (details, details_prob, glasses_prob, hair_colors) = match age_group {
        AvatarAgeGroup::YoungAdult => (
            vec!["blush", "dimples", "freckles", "mole"],
            30,
            20,
            vec![
                "#241d22", "#2c282b", "#2f1f1b", "#3c231b", "#4a2c1f", "#553422", "#642025",
                "#65402a", "#9b3025", "#9c7443", "#d9ad5c",
            ],
        ),
        AvatarAgeGroup::Adult | AvatarAgeGroup::Teen => (
            vec!["dimples", "freckles", "mole", "fineLines"],
            25,
            30,
            vec![
                "#241d22", "#2c282b", "#2f1f1b", "#3c231b", "#4a2c1f", "#553422", "#65402a",
                "#9c7443",
            ],
        ),
        AvatarAgeGroup::Senior => (
            vec!["fineLines", "wrinkles", "mole"],
            75,
            60,
            vec!["#2c282b", "#605a68", "#85818f", "#aab3c7"],
        ),
    };

    json!({
        "seed": seed,
        "size": 256,
        "hairVariant": hair,
        "clothesVariant": clothes,
        "eyebrowsVariant": ["bold", "flat", "lifted", "raised", "soft"],
        "eyesVariant": eyes,
        "mouthVariant": mouth,
        "detailsVariant": details,
        "detailsProbability": details_prob,
        "facialHairProbability": facial_hair_prob,
        "earringsProbability": earrings_prob,
        "glassesVariant": glasses,
        "glassesProbability": glasses_prob,
        "hairColor": hair_colors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_birth_date_to_age_groups() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 5).expect("valid date");
        assert_eq!(
            age_group_from_birth_date(NaiveDate::from_ymd_opt(2010, 6, 1), today),
            AvatarAgeGroup::Teen
        );
        assert_eq!(
            age_group_from_birth_date(NaiveDate::from_ymd_opt(2007, 1, 1), today),
            AvatarAgeGroup::Teen
        );
        assert_eq!(
            age_group_from_birth_date(NaiveDate::from_ymd_opt(2000, 1, 1), today),
            AvatarAgeGroup::YoungAdult
        );
        assert_eq!(
            age_group_from_birth_date(NaiveDate::from_ymd_opt(1985, 1, 1), today),
            AvatarAgeGroup::Adult
        );
        assert_eq!(
            age_group_from_birth_date(NaiveDate::from_ymd_opt(1960, 1, 1), today),
            AvatarAgeGroup::Senior
        );
        assert_eq!(
            age_group_from_birth_date(None, today),
            AvatarAgeGroup::Adult
        );
    }

    #[test]
    fn generates_valid_jonna_svgs_across_all_genders_and_age_groups() {
        let genders = [
            AvatarGender::Male,
            AvatarGender::Female,
            AvatarGender::Other,
        ];
        let groups = [
            AvatarAgeGroup::Teen,
            AvatarAgeGroup::YoungAdult,
            AvatarAgeGroup::Adult,
            AvatarAgeGroup::Senior,
        ];

        for gender in genders {
            for group in groups {
                for idx in 0..8 {
                    let seed = format!("user-seed-{idx}");
                    let avatar = render_avatar(&seed, gender, group)
                        .expect("DiceBear avatar rendering should succeed");
                    let svg = avatar.to_svg();
                    assert!(
                        svg.starts_with("<svg ") && svg.contains("</svg>"),
                        "Expected valid SVG for {:?}/{:?}",
                        gender,
                        group
                    );
                    let uri = avatar.to_data_uri();
                    assert!(uri.starts_with("data:image/svg+xml;charset=utf-8,%3Csvg"));
                }
            }
        }
    }

    #[test]
    fn teenager_avatar_uses_younger_jonna_kids_style_and_no_facial_hair() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 5).expect("valid date");
        let teen_dob = NaiveDate::from_ymd_opt(2010, 5, 14);
        let senior_dob = NaiveDate::from_ymd_opt(1958, 5, 14);

        let teen_group = age_group_from_birth_date(teen_dob, today);
        let senior_group = age_group_from_birth_date(senior_dob, today);
        assert_eq!(teen_group, AvatarAgeGroup::Teen);
        assert_eq!(senior_group, AvatarAgeGroup::Senior);

        let teen_opts = build_jonna_options("same-seed", AvatarGender::Male, teen_group);
        let senior_opts = build_jonna_options("same-seed", AvatarGender::Male, senior_group);
        assert!(teen_opts.get("facialHairProbability").is_none());
        assert_eq!(senior_opts["facialHairProbability"], json!(65));

        let teen_avatar =
            render_avatar("same-seed", AvatarGender::Male, teen_group).expect("teen avatar");
        let senior_avatar =
            render_avatar("same-seed", AvatarGender::Male, senior_group).expect("senior avatar");
        assert_ne!(teen_avatar.to_svg(), senior_avatar.to_svg());

        let senior_has_facial_hair = (0..20).any(|i| {
            let seed = format!("senior-male-{i}");
            let av = render_avatar(&seed, AvatarGender::Male, AvatarAgeGroup::Senior)
                .expect("senior avatar");
            av.to_json()["options"]
                .get("facialHairVariant")
                .is_some_and(|v| !v.is_null())
        });
        assert!(senior_has_facial_hair);

        for i in 0..20 {
            let seed = format!("teen-male-{i}");
            let av = render_avatar(&seed, AvatarGender::Male, AvatarAgeGroup::Teen)
                .expect("teen avatar");
            assert!(
                av.to_json()["options"]
                    .get("facialHairVariant")
                    .is_none_or(Value::is_null)
            );
        }

        let senior_hair_colors: Vec<String> = (0..20)
            .filter_map(|i| {
                let seed = format!("senior-male-{i}");
                let av = render_avatar(&seed, AvatarGender::Male, AvatarAgeGroup::Senior)
                    .expect("senior avatar");
                av.to_json()["options"]
                    .get("hairColor")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            })
            .collect();
        assert!(!senior_hair_colors.is_empty());
        assert!(
            senior_hair_colors
                .iter()
                .all(|c| ["#2c282b", "#605a68", "#85818f", "#aab3c7"].contains(&c.as_str()))
        );
    }

    #[test]
    fn female_avatar_never_renders_facial_hair() {
        for group in [
            AvatarAgeGroup::Teen,
            AvatarAgeGroup::YoungAdult,
            AvatarAgeGroup::Adult,
            AvatarAgeGroup::Senior,
        ] {
            for i in 0..10 {
                let seed = format!("female-user-{i}");
                let avatar =
                    render_avatar(&seed, AvatarGender::Female, group).expect("female avatar");
                let resolved = avatar.to_json();
                assert!(
                    resolved["options"]
                        .get("facialHairVariant")
                        .is_none_or(Value::is_null)
                );
            }
        }
    }
}
