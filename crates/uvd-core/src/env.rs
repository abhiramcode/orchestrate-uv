//! The user's *effective* environment for running uv (docs/PLATFORM_SUPPORT.md → Environment capture).
//!
//! GUI apps on macOS/Linux launched from the Dock or a desktop launcher don't inherit the login
//! shell's `PATH` / `UV_*` variables. There we run the login shell once (no user input, fixed
//! arguments) and parse its environment.
//!
//! On Windows the app usually inherits the user environment, but not always: started by the MSI
//! installer's "Launch" checkbox it gets the elevated installer's environment, which lacks the
//! user's `UV_*` variables (uv then looks in its default directories). So we also read the
//! environment Windows would build at login (`HKLM\…\Session Manager\Environment` + `HKCU\Environment`)
//! and fill in what the process is missing.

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

    #[cfg(windows)]
    {
        let (system, user) = registry::read();
        return fill_from_registry(process, &system, &user);
    }

    #[allow(unreachable_code)]
    process
}

#[cfg_attr(not(windows), allow(dead_code))] // used by capture() on Windows; tested everywhere
/// One variable as stored in the registry.
#[derive(Debug, Clone)]
pub struct RegVar {
    pub name: String,
    pub value: String,
    /// `REG_EXPAND_SZ`: `%NAME%` references are expanded.
    pub expand: bool,
}

#[cfg_attr(not(windows), allow(dead_code))] // used by capture() on Windows; tested everywhere
/// Complete `process` with the login environment described by the registry's `system` and
/// `user` variables. The process keeps its own value for every variable it already has (an
/// override set in a terminal still wins); missing variables are added, and PATH entries the
/// process lacks are appended after its own. Names compare case-insensitively, as on Windows.
pub fn fill_from_registry(mut process: EnvMap, system: &[RegVar], user: &[RegVar]) -> EnvMap {
    // The login environment: system variables, then user ones (user wins, except PATH, which is
    // system PATH followed by user PATH).
    let mut login: Vec<(String, String)> = Vec::new();
    for var in system.iter().chain(user) {
        let value = if var.expand {
            expand_percent(&var.value, |name| {
                lookup_ci(&login, name).or_else(|| {
                    process
                        .iter()
                        .find(|(k, _)| k.to_string_lossy().eq_ignore_ascii_case(name))
                        .map(|(_, v)| v.to_string_lossy().into_owned())
                        // Like Windows' second pass: plain values defined later in the keys.
                        .or_else(|| {
                            user.iter()
                                .chain(system)
                                .find(|r| !r.expand && r.name.eq_ignore_ascii_case(name))
                                .map(|r| r.value.clone())
                        })
                })
            })
        } else {
            var.value.clone()
        };
        match login
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(&var.name))
        {
            Some((_, existing)) if var.name.eq_ignore_ascii_case("PATH") => {
                if !existing.is_empty() && !value.is_empty() {
                    existing.push(';');
                }
                existing.push_str(&value);
            }
            Some((_, existing)) => *existing = value,
            None => login.push((var.name.clone(), value)),
        }
    }

    let mut added = Vec::new();
    for (name, value) in login {
        let key = process
            .keys()
            .find(|k| k.to_string_lossy().eq_ignore_ascii_case(&name))
            .cloned();
        match key {
            Some(key) if name.eq_ignore_ascii_case("PATH") => {
                let current = process[&key].to_string_lossy().into_owned();
                let norm = |e: &str| e.trim_end_matches(['\\', '/']).to_lowercase();
                let have: Vec<String> = current.split(';').map(norm).collect();
                let extra: Vec<&str> = value
                    .split(';')
                    .filter(|e| !e.is_empty() && !have.contains(&norm(e)))
                    .collect();
                if !extra.is_empty() {
                    let mut joined = current.trim_end_matches(';').to_owned();
                    for e in extra {
                        joined.push(';');
                        joined.push_str(e);
                    }
                    process.insert(key, joined.into());
                    added.push(name);
                }
            }
            Some(_) => {}
            None => {
                process.insert(name.clone().into(), value.into());
                added.push(name);
            }
        }
    }
    if !added.is_empty() {
        // Names only: values may be private.
        tracing::info!(variables = ?added, "completed the environment from the registry");
    }
    process
}

#[cfg_attr(not(windows), allow(dead_code))] // used by capture() on Windows; tested everywhere
fn lookup_ci(vars: &[(String, String)], name: &str) -> Option<String> {
    vars.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.clone())
}

#[cfg_attr(not(windows), allow(dead_code))] // used by capture() on Windows; tested everywhere
/// Expand `%NAME%` references; unknown names stay as written (as Windows does).
fn expand_percent(text: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 => {
                let name = &after[..end];
                match lookup(name) {
                    Some(v) => out.push_str(&v),
                    None => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(windows)]
mod registry {
    //! Read-only access to the two registry keys Windows builds the login environment from.

    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_EXPAND_SZ, REG_SZ, RegCloseKey,
        RegEnumValueW, RegOpenKeyExW, RegQueryInfoKeyW,
    };

    use super::RegVar;

    /// (system, user) variables; a key that can't be read gives an empty list.
    pub fn read() -> (Vec<RegVar>, Vec<RegVar>) {
        (
            read_key(
                HKEY_LOCAL_MACHINE,
                r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
            ),
            read_key(HKEY_CURRENT_USER, "Environment"),
        )
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn read_key(root: HKEY, path: &str) -> Vec<RegVar> {
        let mut vars = Vec::new();
        let path = wide(path);
        let mut key: HKEY = std::ptr::null_mut();
        // SAFETY: valid NUL-terminated path and out-pointer; the key is closed below.
        if unsafe { RegOpenKeyExW(root, path.as_ptr(), 0, KEY_READ, &mut key) } != ERROR_SUCCESS {
            return vars;
        }
        let (mut count, mut max_name, mut max_data) = (0u32, 0u32, 0u32);
        // SAFETY: `key` is open; unused out-parameters are null.
        let info = unsafe {
            RegQueryInfoKeyW(
                key,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut count,
                &mut max_name,
                &mut max_data,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if info == ERROR_SUCCESS {
            let mut name = vec![0u16; max_name as usize + 1];
            let mut data = vec![0u8; max_data as usize + 2];
            for index in 0..count {
                let mut name_len = name.len() as u32;
                let mut data_len = data.len() as u32;
                let mut kind = 0u32;
                // SAFETY: buffers are sized from RegQueryInfoKeyW and their lengths passed in.
                let rc = unsafe {
                    RegEnumValueW(
                        key,
                        index,
                        name.as_mut_ptr(),
                        &mut name_len,
                        std::ptr::null(),
                        &mut kind,
                        data.as_mut_ptr(),
                        &mut data_len,
                    )
                };
                if rc != ERROR_SUCCESS || (kind != REG_SZ && kind != REG_EXPAND_SZ) {
                    continue;
                }
                let units: Vec<u16> = data[..data_len as usize]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_le_bytes(*c))
                    .collect();
                let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
                vars.push(RegVar {
                    name: String::from_utf16_lossy(&name[..name_len as usize]),
                    value: String::from_utf16_lossy(&units[..end]),
                    expand: kind == REG_EXPAND_SZ,
                });
            }
        }
        // SAFETY: `key` was opened above.
        unsafe { RegCloseKey(key) };
        vars
    }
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

/// Whether `dir` is one of the entries of PATH in `env` (separators, trailing slashes and, on
/// Windows, case are ignored).
pub fn path_contains(env: &EnvMap, dir: &std::path::Path) -> bool {
    let Some(path) = get(env, "PATH") else {
        return false;
    };
    let norm = |p: &std::path::Path| {
        let mut s = p.to_string_lossy().replace('\\', "/");
        while s.len() > 1 && s.ends_with('/') {
            s.pop();
        }
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    let wanted = norm(dir);
    std::env::split_paths(path).any(|entry| norm(&entry) == wanted)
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
    fn path_contains_ignores_trailing_separators_and_case_on_windows() {
        let (path, dir) = if cfg!(windows) {
            (
                r"C:\Windows;C:\Users\me\.local\bin\",
                r"c:\users\ME\.local\bin",
            )
        } else {
            ("/usr/bin:/home/me/.local/bin/", "/home/me/.local/bin")
        };
        let env = EnvMap::from([("PATH".into(), path.into())]);
        assert!(path_contains(&env, std::path::Path::new(dir)));
        assert!(!path_contains(&env, std::path::Path::new("/opt/nowhere")));
        assert!(!path_contains(&EnvMap::new(), std::path::Path::new(dir)));
    }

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

    fn reg(name: &str, value: &str, expand: bool) -> RegVar {
        RegVar {
            name: name.into(),
            value: value.into(),
            expand,
        }
    }

    #[test]
    fn registry_fills_missing_variables_without_overriding_the_process() {
        // An app started by the elevated MSI installer: no UV_* variables, a system-only PATH.
        let process = EnvMap::from([
            ("Path".into(), r"C:\Windows\system32;C:\Windows".into()),
            ("USERPROFILE".into(), r"C:\Users\me".into()),
            ("UV_CACHE_DIR".into(), r"D:\override".into()),
        ]);
        let system = [
            reg("Path", r"%SystemRoot%\system32;C:\Windows", true),
            reg("SystemRoot", r"C:\Windows", false),
        ];
        let user = [
            reg("Path", r"%USERPROFILE%\.local\bin;C:\Windows\", true),
            reg("UV_PYTHON_INSTALL_DIR", r"A:\py", false),
            reg("UV_CACHE_DIR", r"A:\cache", false),
            reg("TEMP", r"%USERPROFILE%\AppData\Local\Temp", true),
        ];
        let env = fill_from_registry(process, &system, &user);
        let v = |k: &str| {
            env.get(OsStr::new(k))
                .map(|v| v.to_string_lossy().into_owned())
        };
        assert_eq!(v("UV_PYTHON_INSTALL_DIR").as_deref(), Some(r"A:\py"));
        // The process's own value wins.
        assert_eq!(v("UV_CACHE_DIR").as_deref(), Some(r"D:\override"));
        assert_eq!(
            v("TEMP").as_deref(),
            Some(r"C:\Users\me\AppData\Local\Temp")
        );
        // Process PATH first, then only the registry entries it lacked (case/trailing slash ignored).
        assert_eq!(
            v("Path").as_deref(),
            Some(r"C:\Windows\system32;C:\Windows;C:\Users\me\.local\bin")
        );
        assert!(v("PATH").is_none(), "no second PATH key");
    }

    #[test]
    fn percent_expansion_keeps_unknown_names_and_lone_percents() {
        let lookup = |n: &str| (n == "A").then(|| "x".to_owned());
        assert_eq!(expand_percent("%A%\\%B%\\50%", lookup), "x\\%B%\\50%");
        assert_eq!(expand_percent("%%A%", lookup), "%x");
    }

    #[cfg(windows)]
    #[test]
    fn registry_user_variables_reach_an_empty_process_env() {
        let (_, user) = registry::read();
        let env = fill_from_registry(EnvMap::new(), &[], &user);
        for var in user {
            assert!(get(&env, &var.name).is_some(), "{} missing", var.name);
        }
    }

    #[tokio::test]
    async fn capture_returns_something() {
        let env = capture().await;
        assert!(get(&env, "PATH").is_some());
    }
}
