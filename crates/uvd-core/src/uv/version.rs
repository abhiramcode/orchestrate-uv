//! `uv self version --output-format json`.

use serde::Deserialize;

use crate::error::{AppError, AppResult};

/// Arguments for the version query.
pub const ARGS: [&str; 4] = ["self", "version", "--output-format", "json"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UvVersion {
    /// As reported, e.g. "0.11.26".
    pub version: String,
    pub semver: Option<semver::Version>,
    pub commit_hash: Option<String>,
    pub target_triple: Option<String>,
}

#[derive(Deserialize)]
struct Raw {
    version: String,
    #[serde(default)]
    commit_info: Option<RawCommit>,
    #[serde(default)]
    target_triple: Option<String>,
}

#[derive(Deserialize)]
struct RawCommit {
    #[serde(default)]
    commit_hash: Option<String>,
}

pub fn parse(stdout: &str) -> AppResult<UvVersion> {
    let raw: Raw =
        serde_json::from_str(stdout.trim()).map_err(|e| AppError::parse("uv version", e))?;
    Ok(UvVersion {
        semver: parse_semver(&raw.version),
        commit_hash: raw.commit_info.and_then(|c| c.commit_hash),
        target_triple: raw.target_triple,
        version: raw.version,
    })
}

/// Lenient semver parse ("0.11.26", "0.12.0-rc.1", "0.11.26+3" all work).
pub fn parse_semver(text: &str) -> Option<semver::Version> {
    semver::Version::parse(text.trim()).ok().or_else(|| {
        let core: String = text
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        semver::Version::parse(&core).ok()
    })
}

/// Whether `found` satisfies the minimum. Unknown versions are given the benefit of the doubt.
pub fn meets_minimum(found: &UvVersion, minimum: &str) -> bool {
    match (&found.semver, parse_semver(minimum)) {
        (Some(found), Some(min)) => found >= &min,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_fixture_0_11_26() {
        let v = parse(include_str!(
            "../../tests/fixtures/0.11.26/self_version.json"
        ))
        .unwrap();
        assert_eq!(v.version, "0.11.26");
        assert_eq!(v.semver, Some(semver::Version::new(0, 11, 26)));
        assert_eq!(v.target_triple.as_deref(), Some("x86_64-pc-windows-msvc"));
        assert!(v.commit_hash.unwrap().starts_with("396ef7ce4"));
    }

    #[test]
    fn parses_real_fixture_0_13_13() {
        let v = parse(include_str!(
            "../../tests/fixtures/0.13.13/self_version.json"
        ))
        .unwrap();
        assert_eq!(v.semver, Some(semver::Version::new(0, 13, 13)));
        assert!(v.commit_hash.unwrap().starts_with("f213d1e48"));
    }

    #[test]
    fn tolerates_missing_optional_fields() {
        let v = parse(r#"{"package_name":"uv","version":"0.9.3"}"#).unwrap();
        assert_eq!(v.version, "0.9.3");
        assert_eq!(v.commit_hash, None);
    }

    #[test]
    fn rejects_garbage_with_parse_error() {
        assert!(matches!(
            parse("uv 0.11.26"),
            Err(AppError::ParseFailed { .. })
        ));
    }

    #[test]
    fn minimum_version_check() {
        let v = parse(r#"{"version":"0.11.26"}"#).unwrap();
        assert!(meets_minimum(&v, "0.9.0"));
        assert!(!meets_minimum(&v, "0.12.0"));
        let odd = parse(r#"{"version":"0.12.0-dev+abc"}"#).unwrap();
        assert!(meets_minimum(&odd, "0.9.0"));
    }
}
