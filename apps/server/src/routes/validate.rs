//! Rules for what users type. The server applies them; client checks are a convenience.

use crate::error::ApiError;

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
    }
}
