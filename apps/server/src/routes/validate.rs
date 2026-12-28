//! Rules for what users type. The server applies them; client checks are a convenience.

use rust_decimal::Decimal;

use crate::{error::ApiError, services::journeys::JourneyLink};

pub const PASSWORD_MIN: usize = 10;
pub const PASSWORD_MAX: usize = 128;

pub fn email(value: &str) -> Result<String, ApiError> {
    let value = value.trim();
    let valid = value.len() <= 254
        && !value.chars().any(char::is_whitespace)
        && value
            .split_once('@')
            .is_some_and(|(name, host)| !name.is_empty() && !host.is_empty());
    if valid {
        Ok(value.to_owned())
    } else {
        Err(ApiError::field("email", "Enter a valid email address."))
    }
}

pub fn new_password(field: &'static str, value: &str) -> Result<(), ApiError> {
    let length = value.chars().count();
    if length < PASSWORD_MIN {
        Err(ApiError::field(field, "Use at least 10 characters."))
    } else if length > PASSWORD_MAX {
        Err(ApiError::field(field, "Use at most 128 characters."))
    } else {
        Ok(())
    }
}

/// A trimmed name of 1 to 80 characters.
pub fn name(field: &'static str, value: &str) -> Result<String, ApiError> {
    let value = value.trim();
    if (1..=80).contains(&value.chars().count()) && !value.chars().any(char::is_control) {
        Ok(value.to_owned())
    } else {
        Err(ApiError::field(field, "Use 1 to 80 characters."))
    }
}

pub fn timezone(value: &str) -> Result<String, ApiError> {
    value
        .parse::<chrono_tz::Tz>()
        .map(|_| value.to_owned())
        .map_err(|_| ApiError::field("timezone", "Unknown timezone."))
}

/// The icons the app offers. The names are Lucide's.
pub const ICONS: [&str; 12] = [
    "target",
    "book",
    "code",
    "video",
    "dumbbell",
    "graduation-cap",
    "wrench",
    "cpu",
    "pen",
    "music",
    "languages",
    "heart",
];

/// The accent colours the app offers.
pub const ACCENTS: [&str; 8] = [
    "indigo", "blue", "teal", "green", "amber", "orange", "rose", "violet",
];

/// Trimmed text with a length in characters. Line breaks are allowed.
pub fn text(
    field: &'static str,
    value: &str,
    min: usize,
    max: usize,
    message: &'static str,
) -> Result<String, ApiError> {
    let value = value.trim();
    let control = |c: char| c.is_control() && !matches!(c, '\n' | '\r' | '\t');
    if (min..=max).contains(&value.chars().count()) && !value.chars().any(control) {
        Ok(value.to_owned())
    } else {
        Err(ApiError::field(field, message))
    }
}

pub fn choice(field: &'static str, value: String, allowed: &[&str]) -> Result<String, ApiError> {
    if allowed.contains(&value.as_str()) {
        Ok(value)
    } else {
        Err(ApiError::field(field, "Unknown choice."))
    }
}

/// A plain decimal number such as `26` or `2.5`.
pub fn decimal(field: &'static str, value: &str) -> Result<Decimal, ApiError> {
    let value = value.trim();
    (value.len() <= 20)
        .then(|| Decimal::from_str_exact(value).ok())
        .flatten()
        .ok_or_else(|| ApiError::field(field, "Enter a number."))
}

/// Only web addresses: the app may open them in the browser.
pub fn link(title: &str, url: &str) -> Result<JourneyLink, ApiError> {
    let url = url.trim();
    let web = ["https://", "http://"]
        .iter()
        .any(|scheme| url.len() > scheme.len() && url.starts_with(scheme));
    if !web || url.len() > 2000 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(ApiError::field(
            "links",
            "Links start with https:// or http://.",
        ));
    }
    let title = title.trim();
    let title = if title.is_empty() {
        url.chars().take(120).collect()
    } else {
        text("links", title, 1, 120, "That link name is too long.")?
    };
    Ok(JourneyLink {
        title,
        url: url.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_what_users_type() {
        assert_eq!(email(" a@b.co ").unwrap(), "a@b.co");
        for bad in ["", "a", "@b.co", "a@", "a b@c.d"] {
            assert!(email(bad).is_err(), "{bad:?}");
        }
        assert!(new_password("password", "123456789").is_err());
        assert!(new_password("password", "1234567890").is_ok());
        assert!(name("display_name", "   ").is_err());
        assert!(timezone("Asia/Kolkata").is_ok());
        assert!(timezone("Mars/Olympus").is_err());
        assert!(decimal("x", "2.5").is_ok());
        for bad in ["", "1e9", "two", "1.0000000000000000000000001"] {
            assert!(decimal("x", bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            link("", "https://a.example").unwrap().title,
            "https://a.example"
        );
        for bad in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "https://",
            "https://a b",
        ] {
            assert!(link("", bad).is_err(), "{bad:?}");
        }
    }
}
