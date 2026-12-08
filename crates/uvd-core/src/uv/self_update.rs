//! `uv self update --dry-run`: is a newer uv available? (standalone installs only)
//!
//! uv prints the result on stderr as text (no JSON). Formats, from uv's `commands/self_update.rs`
//! (identical in 0.9.0 and 0.13.13):
//! - `success: You're already on version v0.13.13 of uv (the latest version).`
//! - `You're on the latest version of uv (v0.13.13)` (custom-mirror installs)
//! - `Would update uv from v0.13.13 to v0.14.0` (or `… to the latest version` for custom mirrors)

use serde::Serialize;

/// Arguments for the check. Contacts GitHub (or the configured mirror); changes nothing.
pub const CHECK_ARGS: [&str; 3] = ["self", "update", "--dry-run"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum UvUpdateState {
    UpToDate,
    Available,
    /// This install can't self-update (package manager), or uv's answer wasn't recognised / the check failed.
    Unknown,
}

/// `check_uv_update` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct UvUpdateCheck {
    pub state: UvUpdateState,
    /// The newer version, when uv names it (e.g. "0.14.0").
    pub latest: Option<String>,
    /// Why the state is unknown, if it is.
    pub error: Option<String>,
}

impl UvUpdateCheck {
    pub fn unknown(reason: impl Into<String>) -> Self {
        Self {
            state: UvUpdateState::Unknown,
            latest: None,
            error: Some(reason.into()),
        }
    }
}

/// Parse the dry-run's stderr (stdout is empty).
pub fn parse_check(output: &str) -> UvUpdateCheck {
    for line in output.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("Would update uv from ") {
            let latest = rest
                .split_once(" to ")
                .map(|(_, to)| to.trim().trim_end_matches('.'))
                .and_then(|to| to.strip_prefix('v'))
                .map(str::to_string);
            return UvUpdateCheck {
                state: UvUpdateState::Available,
                latest,
                error: None,
            };
        }
        if line.contains("already on version") || line.starts_with("You're on the latest version") {
            return UvUpdateCheck {
                state: UvUpdateState::UpToDate,
                latest: None,
                error: None,
            };
        }
    }
    UvUpdateCheck::unknown("uv's answer wasn't recognised")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/tests/fixtures/0.13.13/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn up_to_date() {
        let c = parse_check(&fixture("self_update_dry_run_latest.txt"));
        assert_eq!(c.state, UvUpdateState::UpToDate);
        assert_eq!(c.latest, None);
    }

    #[test]
    fn update_available_names_the_version() {
        let c = parse_check(&fixture("self_update_dry_run_available.txt"));
        assert_eq!(c.state, UvUpdateState::Available);
        assert_eq!(c.latest.as_deref(), Some("0.14.0"));
    }

    #[test]
    fn custom_mirror_formats() {
        let c = parse_check("Would update uv from v0.13.13 to the latest version\n");
        assert_eq!(c.state, UvUpdateState::Available);
        assert_eq!(c.latest, None);
        let c = parse_check("You're on the latest version of uv (v0.13.13)\n");
        assert_eq!(c.state, UvUpdateState::UpToDate);
    }

    #[test]
    fn anything_else_is_unknown() {
        assert_eq!(
            parse_check("info: Checking for updates...\n").state,
            UvUpdateState::Unknown
        );
    }
}
