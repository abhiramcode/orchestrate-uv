//! `uv cache …`: argument builders, the size parser and the **approximate** per-package breakdown
//! (docs/UV_INTEGRATION.md → Cache specifics).
//!
//! The breakdown is a read-only walk of uv's cache. Its layout is internal to uv, so this module only
//! claims to understand what it has seen (verified on 0.11.26 and 0.13.13, see tests):
//! ```text
//! <cache>/archive-v0/<id>/…                      unpacked wheels (the bulk of the bytes)
//! <cache>/wheels-v8/pypi/<pkg>/<ver>-<tags>      pointer to archive-v0/<id>: a text file on Windows, a symlink on Unix
//! <cache>/wheels-v8/index/<hash>/<pkg>/…         same, for other indexes
//! <cache>/sdists-v9/pypi/<pkg>/<ver>/…           source distributions and their builds
//! <cache>/simple-v28, environments-v2, …         index metadata, temporary environments, …
//! ```
//! Anything not recognised is still counted, under "Other". If no `archive-v*` / `wheels-v*` bucket
//! exists at all, the breakdown is reported as unavailable instead of guessing.
//!
//! **Old bucket versions.** After a uv upgrade the cache keeps the previous version's buckets (e.g. `wheels-v6`
//! next to `wheels-v8`). `uv cache clean <pkg>` only touches the *current* buckets, while `uv cache prune` removes
//! the old ones and the unpacked wheels only they point to (verified with uv 0.13.13). So only the newest version
//! of each bucket kind is attributed to packages; older ones are reported as `stale_bytes` ("Clean up" frees them).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::uv::user_command;

pub const SIZE_ARGS: [&str; 2] = ["cache", "size"];
pub const PRUNE_ARGS: [&str; 2] = ["cache", "prune"];

/// `uv cache clean [PKG...]`; empty = the whole cache.
pub fn clean_args(packages: &[String]) -> Vec<String> {
    let mut args = vec!["cache".to_string(), "clean".to_string()];
    args.extend(packages.iter().cloned());
    args
}

/// Package names as uv accepts them for `cache clean` (no flags, no paths).
pub fn validate_package(input: &str) -> AppResult<String> {
    let value = input.trim();
    let ok = !value.is_empty()
        && value.len() <= 200
        && !value.starts_with('-')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if ok {
        Ok(value.to_string())
    } else {
        Err(AppError::InvalidInput {
            field: "packages".into(),
            reason: format!("'{value}' isn't a valid package name"),
        })
    }
}

/// `uv cache size` prints the raw byte count on stdout.
pub fn parse_size(stdout: &str) -> AppResult<u64> {
    stdout.trim().parse().map_err(|_| AppError::ParseFailed {
        what: "uv cache size".into(),
        detail: format!("expected a byte count, got {:?}", stdout.trim()),
    })
}

// ------------------------------------------------------------------ models
//
// Byte counts are `u64` in Rust and JSON. They are typed `u32` for specta only so the generated TS type is
// `number` (specta forbids u64; f64 becomes `number | null`). JS numbers are exact up to 2^53 bytes.

/// `get_cache_summary` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CacheSummary {
    /// From `uv cache size`; `None` when this uv can't report it.
    #[cfg_attr(feature = "specta", specta(type = Option<u32>))]
    pub total_bytes: Option<u64>,
    pub prune_command: String,
    pub clean_all_command: String,
}

/// One package's share of the cache (approximate).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CachePackage {
    /// Normalized package name (what `uv cache clean` takes).
    pub name: String,
    #[cfg_attr(feature = "specta", specta(type = u32))]
    pub bytes: u64,
    /// Versions seen in the cache, sorted.
    pub versions: Vec<String>,
    pub remove_command: String,
}

/// Bytes that don't belong to one package (index metadata, temporary environments, …).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CacheCategory {
    pub label: String,
    #[cfg_attr(feature = "specta", specta(type = u32))]
    pub bytes: u64,
}

/// `get_cache_breakdown` result. Always approximate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "status"
)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum CacheBreakdown {
    Available {
        /// Largest first.
        packages: Vec<CachePackage>,
        /// Largest first.
        other: Vec<CacheCategory>,
        /// Everything the walk counted.
        #[cfg_attr(feature = "specta", specta(type = u32))]
        scanned_bytes: u64,
        /// Left over from older uv versions (old buckets and the unpacked wheels only they use).
        /// `uv cache prune` removes it; `uv cache clean <pkg>` doesn't. Also listed in `other`.
        #[cfg_attr(feature = "specta", specta(type = u32))]
        stale_bytes: u64,
    },
    Unavailable {
        reason: String,
    },
}

// ------------------------------------------------------------------ scan

fn bucket_kind(name: &str) -> Option<(&str, u32)> {
    let (kind, ver) = name.rsplit_once("-v")?;
    Some((kind, ver.parse().ok()?))
}

/// Read-only walk of the cache directory. Blocking: call from `spawn_blocking`.
pub fn scan(cache_dir: &Path) -> CacheBreakdown {
    let Ok(entries) = std::fs::read_dir(cache_dir) else {
        return CacheBreakdown::Unavailable {
            reason: "The cache folder doesn't exist yet or can't be read.".into(),
        };
    };
    let buckets: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    let recognised = buckets
        .iter()
        .any(|(n, _)| matches!(bucket_kind(n), Some(("archive" | "wheels", _))));
    if !recognised {
        let empty = buckets.is_empty();
        return if empty {
            CacheBreakdown::Available {
                packages: Vec::new(),
                other: Vec::new(),
                scanned_bytes: 0,
                stale_bytes: 0,
            }
        } else {
            CacheBreakdown::Unavailable {
                reason:
                    "This version of uv lays out its cache in a way this app doesn't recognise."
                        .into(),
            }
        };
    }

    let mut pkgs: BTreeMap<String, PkgAcc> = BTreeMap::new();
    let mut other: BTreeMap<&'static str, u64> = BTreeMap::new();
    // "archive-v0/<id>" → bytes, filled after the pointers are known.
    let mut archives: HashMap<String, u64> = HashMap::new();
    let mut scanned = 0u64;
    // Newest version present per bucket kind = the one this uv uses.
    let mut newest: HashMap<&str, u32> = HashMap::new();
    for (name, _) in &buckets {
        if let Some((kind, v)) = bucket_kind(name) {
            let e = newest.entry(kind).or_insert(v);
            *e = (*e).max(v);
        }
    }
    let mut stale = 0u64;
    // Unpacked wheels that old `wheels-v*` buckets point to.
    let mut stale_refs: BTreeSet<String> = BTreeSet::new();

    for (name, path) in &buckets {
        let kind = bucket_kind(name);
        if let Some((k, v)) = kind
            && k != "archive"
            && v < newest[k]
        {
            let bytes = dir_size(path);
            stale += bytes;
            scanned += bytes;
            if k == "wheels" {
                for (_, pkg_dir) in package_dirs(path) {
                    stale_refs.extend(
                        read_dir_sorted(&pkg_dir)
                            .iter()
                            .filter_map(|(_, p)| pointer_target(p)),
                    );
                }
            }
            continue;
        }
        match kind {
            Some(("archive", _)) => {
                for entry in read_dir_sorted(path) {
                    let bytes = dir_size(&entry.1);
                    archives.insert(format!("{name}/{}", entry.0), bytes);
                }
            }
            Some((kind @ ("wheels" | "sdists"), _)) => {
                let mut attributed = 0;
                for (pkg, pkg_dir) in package_dirs(path) {
                    let acc = pkgs.entry(pkg).or_default();
                    let bytes = dir_size(&pkg_dir);
                    acc.bytes += bytes;
                    attributed += bytes;
                    for (entry, entry_path) in read_dir_sorted(&pkg_dir) {
                        if kind == "wheels" {
                            if let Some(target) = pointer_target(&entry_path) {
                                acc.archives.insert(target);
                                acc.versions.insert(version_of(&entry));
                            }
                        } else if entry_path.is_dir() && !entry.starts_with('.') {
                            acc.versions.insert(entry);
                        }
                    }
                }
                // Wheels/sdists from URLs, paths, git (keyed by hashes, not names) and lock files.
                let total = dir_size(path);
                scanned += total;
                let unattributed = total.saturating_sub(attributed);
                if unattributed > 0 {
                    *other
                        .entry("Other wheels and builds (URLs, Git, local paths)")
                        .or_default() += unattributed;
                }
            }
            kind => {
                let bytes = dir_size(path);
                let label = if name.starts_with(".tmp") {
                    "Leftover temporary files"
                } else {
                    category_label(kind.map(|k| k.0))
                };
                *other.entry(label).or_default() += bytes;
                scanned += bytes;
            }
        }
    }

    // Each unpacked wheel counts once, for the first package that points at it.
    let mut claimed = BTreeSet::new();
    let mut packages: Vec<CachePackage> = pkgs
        .into_iter()
        .map(|(name, acc)| {
            let mut bytes = acc.bytes;
            for a in acc.archives {
                if let Some(size) = archives.get(&a)
                    && claimed.insert(a)
                {
                    bytes += size;
                }
            }
            CachePackage {
                remove_command: user_command(&clean_args(std::slice::from_ref(&name))),
                versions: acc.versions.into_iter().filter(|v| !v.is_empty()).collect(),
                name,
                bytes,
            }
        })
        .filter(|p| p.bytes > 0)
        .collect();
    let mut unclaimed = 0u64;
    for (id, bytes) in &archives {
        if claimed.contains(id) {
            continue;
        }
        if stale_refs.contains(id) {
            stale += bytes;
        } else {
            unclaimed += bytes;
        }
    }
    scanned += archives.values().sum::<u64>();
    if unclaimed > 0 {
        *other
            .entry("Unpacked wheels no package points to")
            .or_default() += unclaimed;
    }
    if stale > 0 {
        *other.entry(STALE_LABEL).or_default() += stale;
    }

    packages.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    let mut other: Vec<CacheCategory> = other
        .into_iter()
        .filter(|(_, b)| *b > 0)
        .map(|(label, bytes)| CacheCategory {
            label: label.into(),
            bytes,
        })
        .collect();
    other.sort_by_key(|c| std::cmp::Reverse(c.bytes));
    CacheBreakdown::Available {
        packages,
        other,
        scanned_bytes: scanned,
        stale_bytes: stale,
    }
}

pub const STALE_LABEL: &str = "Left over from older uv versions";

#[derive(Default)]
struct PkgAcc {
    bytes: u64,
    archives: BTreeSet<String>,
    versions: BTreeSet<String>,
}

fn category_label(kind: Option<&str>) -> &'static str {
    match kind {
        Some("simple") => "Package index metadata",
        Some("environments") => "Temporary environments (uvx, uv run --with)",
        Some("builds") => "Build environments",
        Some("interpreter") => "Python interpreter info",
        Some("git") => "Git checkouts",
        Some("python") => "Python downloads",
        _ => "Other",
    }
}

/// `<bucket>/pypi/<pkg>` and `<bucket>/index/<hash>/<pkg>`.
fn package_dirs(bucket: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for (source, source_dir) in read_dir_sorted(bucket) {
        match source.as_str() {
            "pypi" => out.extend(
                read_dir_sorted(&source_dir)
                    .into_iter()
                    .filter(|(_, p)| p.is_dir()),
            ),
            "index" => {
                for (_, index_dir) in read_dir_sorted(&source_dir) {
                    out.extend(
                        read_dir_sorted(&index_dir)
                            .into_iter()
                            .filter(|(_, p)| p.is_dir()),
                    );
                }
            }
            _ => {}
        }
    }
    out
}

/// A wheel entry's version: `25.12.0-cp312-cp312-win_amd64` → `25.12.0`.
fn version_of(entry: &str) -> String {
    entry.split('-').next().unwrap_or_default().to_string()
}

/// `archive-vN/<id>` for a pointer entry (symlink, or a small text file on Windows); else `None`.
fn pointer_target(path: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    let target = if meta.file_type().is_symlink() {
        std::fs::read_link(path)
            .ok()?
            .to_string_lossy()
            .into_owned()
    } else if meta.is_file() && meta.len() < 512 {
        std::fs::read_to_string(path).ok()?
    } else {
        return None;
    };
    let target = target.trim().replace('\\', "/");
    let mut parts = target.rsplit('/');
    let id = parts.next().filter(|s| !s.is_empty())?;
    let bucket = parts.next()?;
    matches!(bucket_kind(bucket), Some(("archive", _))).then(|| format!("{bucket}/{id}"))
}

fn read_dir_sorted(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    out.sort();
    out
}

/// Total file size under `path`, not following links (a link counts as itself, not its target).
/// Uses the directory listing's metadata, which on Windows avoids opening every file.
fn dir_size(path: &Path) -> u64 {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => {}
        Ok(m) => return m.len(),
        Err(_) => return 0,
    }
    let mut total = 0;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                stack.push(entry.path());
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, bytes: usize) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![b'x'; bytes]).unwrap();
    }

    fn pointer(path: &Path, target: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, target).unwrap();
    }

    /// Mirrors the real layout seen on Windows with uv 0.13.13 (both old and new buckets present).
    fn fake_cache(root: &Path) {
        std::fs::write(root.join("CACHEDIR.TAG"), b"Signature").unwrap();
        write(&root.join("archive-v0/AAA/black/__init__.py"), 1000);
        write(&root.join("archive-v0/BBB/click/core.py"), 300);
        write(&root.join("archive-v0/ORPHAN/x.py"), 50);
        pointer(
            &root.join("wheels-v8/pypi/black/25.12.0-cp312-cp312-win_amd64"),
            "archive-v0/AAA",
        );
        write(
            &root.join("wheels-v8/pypi/black/25.12.0-cp312-cp312-win_amd64.msgpack"),
            10,
        );
        pointer(
            &root.join("wheels-v6/pypi/click/8.1.7-py3-none-any"),
            "archive-v0/BBB",
        );
        // Two versions pointing at the same unpacked wheel count it once.
        pointer(
            &root.join("wheels-v8/pypi/click/8.1.7-py3-none-any"),
            "archive-v0/BBB",
        );
        write(
            &root.join("sdists-v9/pypi/langdetect/1.0.9/src/a.tar.gz"),
            200,
        );
        write(&root.join("wheels-v8/url/abcdef/pkg.whl"), 7);
        write(&root.join("simple-v28/pypi/black.rkyv"), 40);
        write(&root.join("environments-v2/case1/lib.py"), 20);
        write(&root.join("weird-v1/thing"), 3);
        write(&root.join(".tmpXYZ/partial"), 5);
        // Only in the old bucket (like torch on the dev machine after uv 0.11 → 0.13): `uv cache clean torch`
        // finds nothing there, `uv cache prune` removes it. Must not be offered as a package row.
        write(&root.join("archive-v0/OLDTORCH/torch/lib.dll"), 5000);
        pointer(
            &root.join("wheels-v6/pypi/torch/2.12.1-cp311-cp311-win_amd64"),
            "archive-v0/OLDTORCH",
        );
        write(&root.join("simple-v21/pypi/torch.rkyv"), 30);
    }

    #[test]
    fn attributes_unpacked_wheels_to_packages() {
        let tmp = tempfile::tempdir().unwrap();
        fake_cache(tmp.path());
        let CacheBreakdown::Available {
            packages,
            other,
            scanned_bytes,
            stale_bytes,
        } = scan(tmp.path())
        else {
            panic!("expected a breakdown");
        };
        let by_name: BTreeMap<_, _> = packages.iter().map(|p| (p.name.as_str(), p)).collect();
        let black = by_name["black"];
        assert_eq!(black.bytes, 1000 + 10 + "archive-v0/AAA".len() as u64);
        assert_eq!(black.versions, ["25.12.0"]);
        assert_eq!(black.remove_command, "uv cache clean black");
        // click is in both buckets: the current entry owns the unpacked wheel; the old pointer is stale.
        let click = by_name["click"];
        assert_eq!(click.bytes, 300 + "archive-v0/BBB".len() as u64);
        assert!(!by_name.contains_key("torch"), "only in an old bucket");
        // Old bucket contents (two pointers + index metadata) and the unpacked wheel only they use.
        let old_buckets = ("archive-v0/BBB".len() + "archive-v0/OLDTORCH".len() + 30) as u64;
        assert_eq!(stale_bytes, 5000 + old_buckets);
        assert_eq!(by_name["langdetect"].bytes, 200);
        assert_eq!(by_name["langdetect"].versions, ["1.0.9"]);
        assert_eq!(packages[0].name, "black", "largest first");

        let other: BTreeMap<_, _> = other.iter().map(|c| (c.label.as_str(), c.bytes)).collect();
        assert_eq!(other["Unpacked wheels no package points to"], 50);
        assert_eq!(other["Package index metadata"], 40);
        assert_eq!(other["Temporary environments (uvx, uv run --with)"], 20);
        assert_eq!(other["Other wheels and builds (URLs, Git, local paths)"], 7);
        assert_eq!(other["Other"], 3);
        assert_eq!(other["Leftover temporary files"], 5);
        assert_eq!(other[STALE_LABEL], stale_bytes);

        // Everything under the cache dir is counted exactly once (except the top-level tag file).
        let tag = "Signature".len() as u64;
        assert_eq!(scanned_bytes, dir_size(tmp.path()) - tag);
    }

    #[cfg(unix)]
    #[test]
    fn follows_symlink_pointers_on_unix() {
        let tmp = tempfile::tempdir().unwrap();
        write(&tmp.path().join("archive-v0/AAA/m.py"), 100);
        let link = tmp.path().join("wheels-v8/pypi/m/1.0-py3-none-any");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(tmp.path().join("archive-v0/AAA"), &link).unwrap();
        let CacheBreakdown::Available { packages, .. } = scan(tmp.path()) else {
            panic!()
        };
        assert_eq!(packages[0].name, "m");
        assert!(packages[0].bytes >= 100);
    }

    #[cfg(windows)]
    #[test]
    fn follows_symlink_pointers_on_unix() {
        // Windows caches use text pointer files (covered above); symlinks need privileges here.
    }

    #[test]
    fn unknown_layouts_are_unavailable_and_empty_caches_are_empty() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(matches!(
            scan(tmp.path()),
            CacheBreakdown::Available {
                scanned_bytes: 0,
                ..
            }
        ));
        write(&tmp.path().join("blobs/abc"), 10);
        assert!(matches!(
            scan(tmp.path()),
            CacheBreakdown::Unavailable { .. }
        ));
        assert!(matches!(
            scan(&tmp.path().join("missing")),
            CacheBreakdown::Unavailable { .. }
        ));
    }

    #[test]
    fn parses_size_and_validates_packages() {
        assert_eq!(
            parse_size(include_str!("../../tests/fixtures/0.13.13/cache_size.txt")).unwrap(),
            7_903_461_000
        );
        assert!(parse_size("7.4GiB").is_err());
        assert_eq!(validate_package(" black ").unwrap(), "black");
        assert!(validate_package("--force").is_err());
        assert!(validate_package("../x").is_err());
        assert_eq!(
            user_command(&clean_args(&["black".into(), "click".into()])),
            "uv cache clean black click"
        );
    }

    /// Manual check against a real cache: .
    #[test]
    #[ignore = "reads a real cache from UVD_SCAN_DIR"]
    fn real_cache() {
        let dir = std::env::var("UVD_SCAN_DIR").expect("set UVD_SCAN_DIR");
        let started = std::time::Instant::now();
        let result = scan(Path::new(&dir));
        println!("scan took {:?}", started.elapsed());
        match result {
            CacheBreakdown::Available {
                packages,
                other,
                scanned_bytes,
                stale_bytes,
            } => {
                println!("stale (removed by prune): {stale_bytes}");
                println!("scanned {scanned_bytes} bytes, {} packages", packages.len());
                for p in packages.iter().take(10) {
                    println!("{:>14} {} {:?}", p.bytes, p.name, p.versions);
                }
                for c in &other {
                    println!("{:>14} [{}]", c.bytes, c.label);
                }
                let pkg_sum: u64 = packages.iter().map(|p| p.bytes).sum();
                println!(
                    "packages {pkg_sum}, other {}",
                    other.iter().map(|c| c.bytes).sum::<u64>()
                );
            }
            CacheBreakdown::Unavailable { reason } => println!("unavailable: {reason}"),
        }
    }
}
