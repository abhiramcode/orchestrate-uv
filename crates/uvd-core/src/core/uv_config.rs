//! Changing settings in the user `uv.toml` (docs/ROADMAP.md → 4.4; docs/SECURITY.md → Filesystem).

use serde::Serialize;

use super::Core;
use crate::config::{self, UvConfigChange, UvConfigKey};
use crate::error::{AppError, AppResult};
use crate::operations::{OpKind, OpRequest, Operation};
use crate::uv::{cache, dirs, user_command};

/// `set_uv_config_value` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct UvConfigSaved {
    pub change: UvConfigChange,
    /// The cache folder uv used before, when the save moved it. Its contents stay until cleaned.
    pub previous_cache_dir: Option<String>,
    /// `uv cache clean --cache-dir <previous>`, for the confirmation.
    pub clean_previous_command: Option<String>,
}

fn clean_previous_args(dir: &str) -> Vec<String> {
    let mut args = cache::clean_args(&[]);
    args.extend(["--cache-dir".to_string(), dir.to_string()]);
    args
}

impl Core {
    /// What `set_uv_config_value` would write (diff, backup, env overrides). Writes nothing.
    pub async fn preview_uv_config_change(
        &self,
        key: UvConfigKey,
        value: &str,
    ) -> AppResult<UvConfigChange> {
        let env = self.env().await;
        Ok(config::plan_change(&env, key, value)?.0)
    }

    /// Write the previewed change to the user `uv.toml` (backup first; refused if the file changed since `base`).
    pub async fn set_uv_config_value(
        &self,
        key: UvConfigKey,
        value: &str,
        base: &str,
    ) -> AppResult<UvConfigSaved> {
        let env = self.env().await;
        let uv = self.uv().await?;
        let runner = self.runner.as_ref();
        let before = match key {
            UvConfigKey::CacheDir => uv.query_path(runner, dirs::CACHE.args).await?,
        };
        let change = config::apply_change(&env, key, value, base)?;
        let after = match key {
            UvConfigKey::CacheDir => uv.query_path(runner, dirs::CACHE.args).await?,
        };
        let previous = before.filter(|b| after.as_ref() != Some(b));
        *self.previous_cache_dir.lock().expect("previous cache lock") = previous.clone();
        let previous = previous.map(|p| p.display().to_string());
        Ok(UvConfigSaved {
            clean_previous_command: previous
                .as_deref()
                .map(|p| user_command(&clean_previous_args(p))),
            previous_cache_dir: previous,
            change,
        })
    }

    /// Clear the cache folder uv used before the last move (only that folder, and only through uv).
    pub async fn cache_clean_previous(&self) -> AppResult<Operation> {
        let dir = self
            .previous_cache_dir
            .lock()
            .expect("previous cache lock")
            .clone()
            .ok_or_else(|| AppError::InvalidInput {
                field: "cache".into(),
                reason: "There's no previous cache folder to clean.".into(),
            })?;
        let uv = self.uv().await?;
        let dir = dir.display().to_string();
        Ok(self.ops.start(OpRequest {
            kind: OpKind::CacheClean,
            title: "Clear the old cache folder".into(),
            resource: "cache".into(),
            steps: vec![uv.command(clean_previous_args(&dir))],
            cancellable: false,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use crate::config::UvConfigKey;
    use crate::env::EnvMap;
    use crate::runner::{FakeResponse, FakeRunner};

    #[tokio::test]
    async fn saving_a_new_cache_dir_offers_cleaning_the_old_one() {
        let tmp = tempfile::tempdir().unwrap();
        let new_dir = tmp.path().join("new-cache");
        std::fs::create_dir(&new_dir).unwrap();
        let old = tmp.path().join("old-cache");
        let new = dunce::canonicalize(&new_dir).unwrap();
        // `uv cache dir` reports the old folder, then (after the write) the new one.
        let runner = FakeRunner::new()
            .on(&["cache", "clean"], FakeResponse::ok("Removed"))
            .then(FakeResponse::ok(format!(
                "{}
",
                old.display()
            )))
            .then(FakeResponse::ok(format!(
                "{}
",
                new.display()
            )));
        let env = EnvMap::from([(
            "UV_CONFIG_FILE".into(),
            tmp.path().join("uv.toml").into_os_string(),
        )]);
        let core = core_with(runner, env, None);
        with_override(&core, &fake_uv(tmp.path()));

        assert!(
            core.cache_clean_previous().await.is_err(),
            "nothing to clean before a move"
        );
        let preview = core
            .preview_uv_config_change(UvConfigKey::CacheDir, new_dir.to_str().unwrap())
            .await
            .unwrap();
        let saved = core
            .set_uv_config_value(
                UvConfigKey::CacheDir,
                new_dir.to_str().unwrap(),
                &preview.base,
            )
            .await
            .unwrap();
        assert_eq!(
            saved.previous_cache_dir.as_deref(),
            Some(old.to_str().unwrap())
        );
        assert!(
            saved
                .clean_previous_command
                .unwrap()
                .contains("--cache-dir")
        );

        let op = core.cache_clean_previous().await.unwrap();
        assert!(op.command.contains("cache clean --cache-dir"));
        assert!(!op.cancellable);
    }
}
