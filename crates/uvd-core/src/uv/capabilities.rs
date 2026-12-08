//! Feature gates by uv version (docs/UV_INTEGRATION.md → Version handling).
//!
//! `MINIMUM_UV_VERSION` gates the app as a whole; this gates individual features that are newer,
//! experimental, or whose output format we have only verified on some versions.
//! Rule: `since` is the **oldest version we have verified** the feature on (fixtures or a manual
//! check), not a guess from changelogs. Unverified versions degrade to "unavailable", never to errors.

use semver::Version;
use serde::Serialize;

/// One gated feature.
pub struct Gate {
    /// Oldest verified uv version.
    pub since: &'static str,
    /// Versions the feature was checked on (kept for maintainers; see tests/fixtures).
    pub verified_on: &'static [&'static str],
    /// `--preview-features <name>` needed to use it without a warning, if it is experimental.
    pub preview_feature: Option<&'static str>,
}

/// `uv cache size`: experimental; prints a warning unless `--preview-features cache-size` is passed.
pub const CACHE_SIZE: Gate = Gate {
    since: "0.11.26",
    verified_on: &["0.11.26", "0.13.13"],
    preview_feature: Some("cache-size"),
};

/// Approximate per-package cache breakdown: the cache *layout* (`archive-v0`, `wheels-v6`/`v8`,
/// `sdists-v9`, pointer files) was checked against real caches written by these versions.
pub const CACHE_BREAKDOWN: Gate = Gate {
    since: "0.11.26",
    verified_on: &["0.11.26", "0.13.13"],
    preview_feature: None,
};

/// `uv tool list --outdated`.
pub const TOOL_OUTDATED: Gate = Gate {
    since: "0.13.13",
    verified_on: &["0.13.13"],
    preview_feature: None,
};

/// What the located uv supports. Sent to the UI inside `UvStatus`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Capabilities {
    pub cache_size: bool,
    pub cache_breakdown: bool,
    pub tool_outdated: bool,
}

impl Capabilities {
    pub fn for_version(version: &Version) -> Self {
        Self {
            cache_size: allows(&CACHE_SIZE, version),
            cache_breakdown: allows(&CACHE_BREAKDOWN, version),
            tool_outdated: allows(&TOOL_OUTDATED, version),
        }
    }
}

fn allows(gate: &Gate, version: &Version) -> bool {
    let since = Version::parse(gate.since).expect("valid gate version");
    // Pre-releases of a verified version count as that version.
    let v = Version::new(version.major, version.minor, version.patch);
    v >= since
}

/// Extra global args to use a gated feature (e.g. silence its preview warning).
pub fn preview_args(gate: &Gate) -> Vec<String> {
    gate.preview_feature
        .map(|f| vec!["--preview-features".to_string(), f.to_string()])
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn gates_follow_the_oldest_verified_version() {
        assert!(!Capabilities::for_version(&v("0.10.0")).cache_size);
        assert!(Capabilities::for_version(&v("0.11.26")).cache_size);
        assert!(Capabilities::for_version(&v("0.13.13")).cache_size);
        assert!(Capabilities::for_version(&v("0.11.26-rc.1")).cache_size);
    }

    #[test]
    fn gate_versions_are_consistent() {
        // Add new gates here too.
        let gates: &[&Gate] = &[&CACHE_SIZE, &CACHE_BREAKDOWN, &TOOL_OUTDATED];
        for gate in gates {
            let since = v(gate.since);
            assert!(gate.verified_on.iter().any(|x| v(x) == since));
            assert!(gate.verified_on.iter().all(|x| v(x) >= since));
        }
    }

    #[test]
    fn preview_features_become_args() {
        assert_eq!(
            preview_args(&CACHE_SIZE),
            ["--preview-features", "cache-size"]
        );
    }
}
