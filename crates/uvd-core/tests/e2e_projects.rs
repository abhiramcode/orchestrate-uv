//! End-to-end check of the Projects backend with the real uv (ROADMAP Phase 5 exit, minus the clicking).
//! Ignored by default: it runs uv, may hit the package index, and writes into a throwaway copy of the projects.
//!
//! ```text
//! UVD_E2E_PROJECTS=A:/uvd-fixture-tmp/proj UVD_E2E_WORK=A:/uvd-fixture-tmp \
//!   cargo test -p uvd-core --test e2e_projects -- --ignored --nocapture
//! ```
//! `UVD_E2E_PROJECTS` is copied (without `.venv`) into a fresh folder under `UVD_E2E_WORK`; the original is untouched.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use uvd_core::Core;
use uvd_core::core::CorePaths;
use uvd_core::operations::{OpStatus, Operation};
use uvd_core::projects::manifest::DepKind;
use uvd_core::uv::project::{DepTarget, EnvStatus, LockStatus};

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name == ".venv" {
            continue;
        }
        let target = to.join(&name);
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

async fn wait(core: &Core, op: Operation) -> Operation {
    let start = Instant::now();
    loop {
        let current = core
            .list_operations()
            .into_iter()
            .find(|o| o.id == op.id)
            .expect("operation listed");
        if current.status.is_finished() {
            println!("  [{:?}] {}", current.status, current.command);
            if current.status != OpStatus::Succeeded {
                for line in core.operation_log(current.id).unwrap() {
                    println!("    | {}", line.text);
                }
            }
            return current;
        }
        assert!(
            start.elapsed() < Duration::from_secs(600),
            "op timed out: {}",
            op.command
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

async fn dep_names(core: &Core, path: &str) -> Vec<String> {
    let d = core.get_project(path).await.unwrap();
    d.groups
        .iter()
        .flat_map(|g| {
            g.deps
                .iter()
                .map(move |dep| format!("{}:{}", g.name, dep.name))
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "runs the real uv against a throwaway copy; set UVD_E2E_PROJECTS / UVD_E2E_WORK"]
async fn projects_exit_flow() {
    let source = PathBuf::from(std::env::var("UVD_E2E_PROJECTS").expect("UVD_E2E_PROJECTS"));
    let work = PathBuf::from(std::env::var("UVD_E2E_WORK").expect("UVD_E2E_WORK"));
    let tmp = tempfile::tempdir_in(&work).unwrap();
    let root = tmp.path().join("proj");
    copy_tree(&source, &root);

    let paths = CorePaths {
        config_dir: tmp.path().join("config"),
        data_dir: tmp.path().join("data"),
    };
    let core = Core::new(paths, Arc::new(|_| {}));

    // 1. Add the folder; the scan finds the workspace (with 2 members) and solo.
    core.add_watch_root(root.to_str().unwrap()).unwrap();
    let overview = core.list_projects().await.unwrap();
    assert_eq!(overview.roots.len(), 1);
    let nodes = &overview.roots[0].projects;
    let names: Vec<_> = nodes
        .iter()
        .map(|n| n.summary.name.clone().unwrap_or_default())
        .collect();
    println!("scan: {names:?}");
    let ws = nodes
        .iter()
        .find(|n| n.summary.is_workspace_root)
        .expect("workspace");
    assert_eq!(ws.members.len(), 2, "workspace members");
    let solo = nodes
        .iter()
        .find(|n| !n.summary.is_workspace_root)
        .expect("solo");
    let solo_path = solo.summary.path.clone();
    let member_path = ws.members[0].path.clone();

    // 2. Statuses: the workspace lock is current, solo's is stale; no .venv yet.
    for path in [&ws.summary.path, &member_path, &solo_path] {
        let s = core.get_project_status(path).await.unwrap();
        println!(
            "status {path}: lock={:?} env={:?} changes={} err={:?}",
            s.lock,
            s.env,
            s.changes.len(),
            s.error
        );
        // solo's pyproject.toml gained `colorama` after uv.lock was written (`uv lock --check` agrees).
        let expected = if *path == solo_path {
            LockStatus::Outdated
        } else {
            LockStatus::UpToDate
        };
        assert_eq!(s.lock, expected, "{path}");
        assert_eq!(s.env, EnvStatus::Missing, "{path}");
    }

    // 3. Add then remove a main dependency (uv add also syncs, creating .venv).
    assert!(
        core.project_add_preview("idna", None)
            .unwrap()
            .ends_with("add idna")
    );
    let op = wait(
        &core,
        core.project_add(&solo_path, "idna", None).await.unwrap(),
    )
    .await;
    assert_eq!(op.status, OpStatus::Succeeded);
    let deps = dep_names(&core, &solo_path).await;
    assert!(deps.contains(&":idna".to_string()), "{deps:?}");
    let detail = core.get_project(&solo_path).await.unwrap();
    let idna = detail.groups[0]
        .deps
        .iter()
        .find(|d| d.name == "idna")
        .unwrap();
    println!("idna locked at {:?}", idna.locked);
    assert!(idna.locked.is_some());

    let op = wait(
        &core,
        core.project_remove(&solo_path, "idna", None).await.unwrap(),
    )
    .await;
    assert_eq!(op.status, OpStatus::Succeeded);
    assert!(
        !dep_names(&core, &solo_path)
            .await
            .contains(&":idna".to_string())
    );

    // 4. Same for a dependency group.
    let dev = DepTarget {
        kind: DepKind::Group,
        name: "dev".into(),
    };
    let op = wait(
        &core,
        core.project_add(&solo_path, "pluggy>=1", Some(&dev))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(op.status, OpStatus::Succeeded);
    assert!(
        dep_names(&core, &solo_path)
            .await
            .contains(&"dev:pluggy".to_string())
    );
    let op = wait(
        &core,
        core.project_remove(&solo_path, "pluggy", Some(&dev))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(op.status, OpStatus::Succeeded);
    assert!(
        !dep_names(&core, &solo_path)
            .await
            .contains(&"dev:pluggy".to_string())
    );

    // 5. Sync solo and a workspace member; both end in sync with packages in the env.
    for path in [&solo_path, &member_path] {
        let op = wait(&core, core.project_sync(path).await.unwrap()).await;
        assert_eq!(op.status, OpStatus::Succeeded);
        let s = core.get_project_status(path).await.unwrap();
        let pkgs = core.list_env_packages(path).await.unwrap();
        println!(
            "after sync {path}: lock={:?} env={:?} python={:?} packages={}",
            s.lock,
            s.env,
            s.env_python,
            pkgs.len()
        );
        assert_eq!(s.env, EnvStatus::InSync);
        assert!(!pkgs.is_empty());
    }

    // 6. Lock after an edit made outside the app: status says outdated, Lock fixes it.
    let pyproject = Path::new(&solo_path).join("pyproject.toml");
    let text = std::fs::read_to_string(&pyproject).unwrap();
    std::fs::write(
        &pyproject,
        text.replace("\"colorama\"", "\"colorama>=0.4\""),
    )
    .unwrap();
    let s = core.get_project_status(&solo_path).await.unwrap();
    println!("after external edit: lock={:?}", s.lock);
    assert_eq!(s.lock, LockStatus::Outdated);
    let op = wait(&core, core.project_lock(&solo_path).await.unwrap()).await;
    assert_eq!(op.status, OpStatus::Succeeded);
    assert_eq!(
        core.get_project_status(&solo_path).await.unwrap().lock,
        LockStatus::UpToDate
    );

    // 7. Opening a folder is validated (docs/SECURITY.md → paths): it must exist.
    assert!(core.openable_folder(&solo_path).is_ok());
    let missing = work.join("no-such-folder-uvd");
    assert!(core.openable_folder(missing.to_str().unwrap()).is_err());
    println!("ok");
}
