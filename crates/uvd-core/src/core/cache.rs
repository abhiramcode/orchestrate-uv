//! Cache manager service (docs/ROADMAP.md → Phase 4; docs/UV_INTEGRATION.md → Cache specifics).
//! Reads go through uv (size) or a read-only walk (breakdown); every change is a uv command.

use super::Core;
use crate::error::{AppError, AppResult};
use crate::operations::{OpKind, OpRequest, Operation};
use crate::uv::cache::{self, CacheBreakdown, CacheSummary};
use crate::uv::capabilities::{self, CACHE_SIZE};
use crate::uv::{DISK_TIMEOUT, dirs, user_command};

/// Every cache operation queues on this resource key.
const RESOURCE: &str = "cache";

impl Core {
    /// Total size (from `uv cache size`, when this uv supports it) and the commands the page offers.
    pub async fn cache_summary(&self) -> AppResult<CacheSummary> {
        let uv = self.uv().await?;
        let total_bytes = if self.capabilities_of(&uv).await?.cache_size {
            let mut args: Vec<String> = cache::SIZE_ARGS.iter().map(|s| s.to_string()).collect();
            args.extend(capabilities::preview_args(&CACHE_SIZE));
            match uv
                .query_with_timeout(self.runner.as_ref(), args, DISK_TIMEOUT)
                .await
            {
                Ok(out) => Some(cache::parse_size(&out.stdout)?),
                // "Unavailable", not an error: the feature is experimental in uv.
                Err(AppError::UvFailed { .. }) => None,
                Err(e) => return Err(e),
            }
        } else {
            None
        };
        Ok(CacheSummary {
            total_bytes,
            prune_command: user_command(&cache::PRUNE_ARGS),
            clean_all_command: user_command(&cache::clean_args(&[])),
        })
    }

    /// Approximate per-package sizes from a read-only walk of the cache (off the async runtime).
    pub async fn cache_breakdown(&self) -> AppResult<CacheBreakdown> {
        let uv = self.uv().await?;
        if !self.capabilities_of(&uv).await?.cache_breakdown {
            return Ok(CacheBreakdown::Unavailable {
                reason: "The per-package breakdown needs a newer uv.".into(),
            });
        }
        let Some(dir) = uv
            .query_path(self.runner.as_ref(), dirs::CACHE.args)
            .await?
        else {
            return Ok(CacheBreakdown::Unavailable {
                reason: "uv didn't report a cache folder.".into(),
            });
        };
        tokio::task::spawn_blocking(move || cache::scan(&dir))
            .await
            .map_err(|e| AppError::Io {
                path: None,
                message: format!("cache scan failed: {e}"),
            })
    }

    /// `uv cache prune`: removes unused entries only.
    pub async fn cache_prune(&self) -> AppResult<Operation> {
        let uv = self.uv().await?;
        Ok(self.ops.start(OpRequest {
            kind: OpKind::CachePrune,
            title: "Clean up unused cache entries".into(),
            resource: RESOURCE.into(),
            steps: vec![uv.command(cache::PRUNE_ARGS)],
            // Stopping uv halfway through deleting could leave a half-removed entry behind.
            cancellable: false,
        }))
    }

    /// `uv cache clean [PKG...]`; an empty list clears the whole cache.
    pub async fn cache_clean(&self, packages: &[String]) -> AppResult<Operation> {
        let packages = packages
            .iter()
            .map(|p| cache::validate_package(p))
            .collect::<AppResult<Vec<_>>>()?;
        let uv = self.uv().await?;
        let title = match packages.as_slice() {
            [] => "Clear the whole cache".to_string(),
            [one] => format!("Remove {one} from the cache"),
            many => format!("Remove {} packages from the cache", many.len()),
        };
        Ok(self.ops.start(OpRequest {
            kind: OpKind::CacheClean,
            title,
            resource: RESOURCE.into(),
            steps: vec![uv.command(cache::clean_args(&packages))],
            cancellable: false,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use crate::env::EnvMap;
    use crate::operations::OpKind;
    use crate::runner::{FakeResponse, FakeRunner};
    use crate::uv::cache::CacheBreakdown;

    fn runner(cache_dir: &std::path::Path, version_fixture: &'static str) -> FakeRunner {
        FakeRunner::new()
            .on(
                &["cache", "size"],
                FakeResponse::ok(include_str!("../../tests/fixtures/0.13.13/cache_size.txt")),
            )
            .on(
                &["cache", "dir"],
                FakeResponse::ok(format!("{}\n", cache_dir.display())),
            )
            .on(&["cache", "prune"], FakeResponse::ok("Removed 3 files"))
            .on(&["cache", "clean"], FakeResponse::ok("Removed 3 files"))
            .on(&["self", "version"], FakeResponse::ok(version_fixture))
    }

    const V13: &str = include_str!("../../tests/fixtures/0.13.13/self_version.json");

    #[tokio::test]
    async fn summary_uses_uv_cache_size_with_the_preview_flag() {
        let tmp = tempfile::tempdir().unwrap();
        let core = core_with(runner(tmp.path(), V13), EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        let summary = core.cache_summary().await.unwrap();
        assert_eq!(summary.total_bytes, Some(7_903_461_000));
        assert_eq!(summary.prune_command, "uv cache prune");
        assert_eq!(summary.clean_all_command, "uv cache clean");
    }

    #[tokio::test]
    async fn size_failure_or_old_uv_is_unavailable_not_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let failing = FakeRunner::new()
            .on(
                &["cache", "size"],
                FakeResponse::fail(2, "error: unrecognized subcommand"),
            )
            .on(&["self", "version"], FakeResponse::ok(V13));
        let core = core_with(failing, EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        assert_eq!(core.cache_summary().await.unwrap().total_bytes, None);

        let old = FakeRunner::new().on(
            &["self", "version"],
            FakeResponse::ok(r#"{"package_name":"uv","version":"0.10.0","commit_info":null}"#),
        );
        let core = core_with(old, EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        assert_eq!(core.cache_summary().await.unwrap().total_bytes, None);
        assert!(matches!(
            core.cache_breakdown().await.unwrap(),
            CacheBreakdown::Unavailable { .. }
        ));
    }

    #[tokio::test]
    async fn breakdown_scans_the_cache_uv_reports() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("cache");
        std::fs::create_dir_all(cache.join("archive-v0/AAA")).unwrap();
        std::fs::write(cache.join("archive-v0/AAA/m.py"), [0u8; 64]).unwrap();
        std::fs::create_dir_all(cache.join("wheels-v8/pypi/m")).unwrap();
        std::fs::write(
            cache.join("wheels-v8/pypi/m/1.0-py3-none-any"),
            "archive-v0/AAA",
        )
        .unwrap();
        let core = core_with(runner(&cache, V13), EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        let CacheBreakdown::Available { packages, .. } = core.cache_breakdown().await.unwrap()
        else {
            panic!("expected a breakdown");
        };
        assert_eq!(packages[0].name, "m");
        assert_eq!(packages[0].versions, ["1.0"]);
    }

    #[tokio::test]
    async fn prune_and_clean_are_validated_non_cancellable_operations() {
        let tmp = tempfile::tempdir().unwrap();
        let core = core_with(runner(tmp.path(), V13), EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));

        let op = core.cache_prune().await.unwrap();
        assert_eq!(
            (op.kind, op.resource.as_str(), op.cancellable),
            (OpKind::CachePrune, "cache", false)
        );

        let op = core.cache_clean(&[]).await.unwrap();
        assert!(op.command.ends_with("cache clean"));
        let op = core
            .cache_clean(&[" black ".into(), "click".into()])
            .await
            .unwrap();
        assert!(op.command.ends_with("cache clean black click"));
        assert_eq!(op.kind, OpKind::CacheClean);
        assert!(core.cache_clean(&["--force".into()]).await.is_err());
    }
}
