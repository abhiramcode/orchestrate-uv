//! Update check and diagnostics against the real uv (ROADMAP 6.2 / 6.5). Ignored by default: it runs uv
//! and contacts GitHub. Changes nothing (`uv self update --dry-run`).
//!
//! ```text
//! UVD_E2E_WORK=A:/uvd-fixture-tmp cargo test -p uvd-core --test e2e_shell -- --ignored --nocapture
//! ```

use std::path::PathBuf;
use std::sync::Arc;

use uvd_core::Core;
use uvd_core::core::{CorePaths, ShellInfo};
use uvd_core::uv::self_update::UvUpdateState;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "runs the real uv and contacts GitHub; set UVD_E2E_WORK"]
async fn update_check_and_diagnostics() {
    let work = PathBuf::from(std::env::var("UVD_E2E_WORK").expect("UVD_E2E_WORK"));
    let tmp = tempfile::tempdir_in(&work).unwrap();
    let core = Core::new(
        CorePaths {
            config_dir: tmp.path().join("config"),
            data_dir: tmp.path().join("data"),
        },
        Arc::new(|_| {}),
    );

    let check = core.check_uv_update().await.unwrap();
    println!("update check: {check:?}");
    assert_ne!(check.state, UvUpdateState::Unknown, "{:?}", check.error);

    let text = core
        .diagnostics(&ShellInfo {
            app_name: "Orchestrate uv".into(),
            app_version: "test".into(),
            log_dir: Some("<logs>".into()),
        })
        .await;
    println!("{text}");
    assert!(text.contains("version: "), "{text}");
    assert!(text.contains("cache: "), "{text}");
}
