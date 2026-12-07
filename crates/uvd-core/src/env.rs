//! The user's *effective* environment for running uv (docs/PLATFORM_SUPPORT.md → Environment capture).
//!
//! GUI apps on macOS/Linux launched from the Dock or a desktop launcher don't inherit the login
//! shell's `PATH` / `UV_*` variables. There we run the login shell once (no user input, fixed
//! arguments) and parse its environment. Windows GUI apps already get the user environment.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};

/// Environment variables, sorted for stable output.
pub type EnvMap = BTreeMap<OsString, OsString>;

/// The environment uv should run with.
pub async fn capture() -> EnvMap {
    let process: EnvMap = std::env::vars_os().collect();

    #[cfg(unix)]
    {
        match login_shell_env().await {
            Some(mut shell_env) => {
                // The shell's view wins for everything it defines. Keep process-only vars (e.g. DISPLAY).
                for (k, v) in process {
                    shell_env.entry(k).or_insert(v);
                }
                return shell_env;
            }
            None => tracing::warn!(
                "could not read the login shell environment; using the process environment"
            ),
        }
    }

    process
}

/// Look up a variable case-insensitively on Windows, exactly elsewhere.
pub fn get<'a>(env: &'a EnvMap, key: &str) -> Option<&'a OsStr> {
    if cfg!(windows) {
        env.iter()
            .find(|(k, _)| k.to_string_lossy().eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_os_str())
    } else {
        env.get(OsStr::new(key)).map(OsString::as_os_str)
    }
}

#[cfg(unix)]
async fn login_shell_env() -> Option<EnvMap> {
    use std::time::Duration;

    use crate::runner::{CancellationToken, CommandRunner, CommandSpec, TokioRunner};

    let shell = std::env::var_os("SHELL")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/bin/sh".into());
    // Fixed arguments, no user input: -i (interactive, so rc files run), -l (login), -c 'env -0'.
    let spec = CommandSpec::new(shell)
        .args(["-ilc", "env -0"])
        .timeout(Duration::from_secs(5));
    let out = TokioRunner::new()
        .run(spec, CancellationToken::new(), None)
        .await
        .ok()?;
    if !out.success() {
        return None;
    }
    let parsed = parse_env_nul(out.stdout.as_bytes());
    (!parsed.is_empty()).then_some(parsed)
}

/// Parse `env -0` output (NUL-separated `KEY=VALUE` records).
pub fn parse_env_nul(bytes: &[u8]) -> EnvMap {
    bytes
        .split(|b| *b == 0)
        .filter_map(|record| {
            let record = String::from_utf8_lossy(record);
            let record = record.trim_start_matches('\n');
            let (k, v) = record.split_once('=')?;
            (!k.is_empty() && !k.contains(char::is_whitespace)).then(|| (k.into(), v.into()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nul_separated_env() {
        let env = parse_env_nul(b"PATH=/usr/bin:/bin\0UV_CACHE_DIR=/data/uv cache\0MULTI=a\nb\0\0");
        assert_eq!(env.get(OsStr::new("PATH")).unwrap(), "/usr/bin:/bin");
        assert_eq!(
            env.get(OsStr::new("UV_CACHE_DIR")).unwrap(),
            "/data/uv cache"
        );
        assert_eq!(env.get(OsStr::new("MULTI")).unwrap(), "a\nb");
        assert_eq!(env.len(), 3);
    }

    #[test]
    fn ignores_shell_noise_before_records() {
        // Interactive shells may print banners; they end up glued to the first record.
        let env = parse_env_nul(b"HOME=/home/me\0not a record\0X=1\0");
        assert_eq!(env.len(), 2);
    }

    #[test]
    fn get_is_case_insensitive_on_windows_only() {
        let mut env = EnvMap::new();
        env.insert("Path".into(), "C:\\bin".into());
        assert_eq!(get(&env, "Path"), Some(OsStr::new("C:\\bin")));
        assert_eq!(get(&env, "PATH").is_some(), cfg!(windows));
    }

    #[tokio::test]
    async fn capture_returns_something() {
        let env = capture().await;
        assert!(get(&env, "PATH").is_some());
    }
}
