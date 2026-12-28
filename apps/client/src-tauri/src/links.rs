//! `momentum://` links. A link can come from any web page or program, so it may
//! only open a screen, never change anything.

use url::Url;
use uuid::Uuid;

const SCREENS: [&str; 7] = [
    "today", "journeys", "focus", "journal", "insights", "ideas", "inbox",
];

/// The screen a link asks for, or nothing if it asks for anything else.
pub fn route(link: &Url) -> Option<String> {
    if link.scheme() != "momentum" || link.query().is_some() || link.fragment().is_some() {
        return None;
    }
    let screen = link.host_str()?;
    let rest = link.path().trim_matches('/');
    if rest.is_empty() {
        return SCREENS.contains(&screen).then(|| format!("/{screen}"));
    }
    // One journey, named by its id.
    let id = Uuid::parse_str(rest).ok()?;
    (screen == "journeys").then(|| format!("/journeys/{id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opens(link: &str) -> Option<String> {
        route(&Url::parse(link).unwrap())
    }

    #[test]
    fn only_screens_can_be_opened() {
        assert_eq!(opens("momentum://today").as_deref(), Some("/today"));
        assert_eq!(opens("momentum://focus/").as_deref(), Some("/focus"));
        assert_eq!(
            opens("momentum://journeys/01a2ba65-3eb5-7161-9ec7-c9e58404fe37").as_deref(),
            Some("/journeys/01a2ba65-3eb5-7161-9ec7-c9e58404fe37")
        );
        for link in [
            "https://today",
            "momentum://settings",
            "momentum://today?run=1",
            "momentum://journeys/new",
            "momentum://today/01a2ba65-3eb5-7161-9ec7-c9e58404fe37",
            "momentum://journeys/../settings",
        ] {
            assert_eq!(opens(link), None, "{link}");
        }
    }
}
