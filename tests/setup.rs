//! Setup: `ach init` scaffolding, `ach config` edits, per-agent model choices.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use harness::config;
use harness::runners::omp;
use serde_json::{Value, json};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-setup-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn config_set_validates_before_writing_and_unset_restores_the_default() {
    let dir = scratch("config");
    let file = dir.join("config.json");

    config::set_at(&file, "schedule.cron", json!("0 9,21 * * *")).unwrap();
    config::set_at(&file, "auto_launch", json!(true)).unwrap();
    config::set_at(&file, "model_by_level.3", json!("provider/model:high")).unwrap();
    config::set_at(&file, "agent_models.ContestJudge", json!("provider/strong:high")).unwrap();
    assert_eq!(config::get_at(&file, Some("schedule.cron")).unwrap(), "0 9,21 * * *");
    // Setting one key of a map keeps its other keys (from the file and from the defaults).
    assert_eq!(config::get_at(&file, Some("schedule.scheduler")).unwrap(), "orca");
    assert_eq!(config::get_at(&file, Some("auto_launch")).unwrap(), true);
    assert_eq!(config::get_at(&file, Some("agent_models.ContestJudge")).unwrap(), "provider/strong:high");
    assert_eq!(mode(&file), 0o600);

    // Invalid values, unknown keys and malformed keys are refused and leave the file as it was.
    let before = std::fs::read(&file).unwrap();
    for (key, value) in [
        ("schedule.cron", json!("0 25 * * *")),
        ("workspace", json!("screen")),
        ("workspce", json!("tmux")),
        ("max_running", json!("six")),
        ("model_by_level.9", json!("x")),
        ("schedule..cron", json!("0 1 * * *")),
    ] {
        assert!(config::set_at(&file, key, value.clone()).is_err(), "{key} = {value}");
        assert_eq!(std::fs::read(&file).unwrap(), before, "{key} changed the file");
    }

    // `null` keeps the key in the file: `ach install` reads it as "remove that override".
    config::set_at(&file, "agent_models.ContestJudge", Value::Null).unwrap();
    assert_eq!(config::load_at(&file).unwrap().agent_models.get("ContestJudge"), Some(&None));

    config::unset_at(&file, "schedule.cron").unwrap();
    assert_eq!(config::get_at(&file, Some("schedule.cron")).unwrap(), "0 */6 * * *");
    assert!(config::unset_at(&file, "schedule.cron").is_err(), "nothing left to unset");
    assert!(config::get_at(&file, Some("no_such_key")).is_err());
}

#[test]
fn delegation_requires_explicit_grant_and_can_be_scoped_and_revoked() {
    let dir = scratch("delegation");
    let file = dir.join("config.json");
    assert!(config::set_at(&file, "delegation.enabled", json!(true)).is_err());
    assert!(!file.exists(), "an invalid grant must not be written");
    config::set_at(
        &file,
        "delegation",
        json!({
            "enabled": true,
            "granted_at": "2026-10-20T00:00:00+09:00",
            "note": "Explicit test delegation",
            "contest_ids": ["contest-a"],
            "allow_personalization": true
        }),
    )
    .unwrap();
    let cfg = config::load_at(&file).unwrap();
    assert!(cfg.delegation.covers("contest-a"));
    assert!(!cfg.delegation.covers("contest-b"));
    config::set_at(&file, "delegation.enabled", json!(false)).unwrap();
    assert!(!config::load_at(&file).unwrap().delegation.covers("contest-a"));
    let before = std::fs::read(&file).unwrap();
    assert!(
        config::set_at(
            &file,
            "delegation",
            json!({
                "enabled": true, "granted_at": "yesterday", "note": "Invalid date"
            })
        )
        .is_err()
    );
    assert_eq!(std::fs::read(&file).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn contest_sessions_cannot_change_delegation() {
    let dir = scratch("delegation-session");
    std::fs::create_dir_all(dir.join("harness/prompts")).unwrap();
    std::fs::write(dir.join("harness/prompts/launch.md"), "fixture").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ach"))
        .env("ACH_HOME", &dir)
        .env("ACH_SESSION", "contest-a")
        .args([
            "config",
            "set",
            "delegation",
            r#"{"enabled":true,"granted_at":"2026-10-20T00:00:00Z","note":"self grant"}"#,
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(!dir.join("data/config.json").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn omp_overrides_change_only_the_named_agents() {
    let current = json!({"reviewer": "x/review", "ContestJudge": "x/old", "ReferenceScout": "x/ref"});
    let current = current.as_object().unwrap().clone();
    let models: BTreeMap<String, Option<String>> = [
        ("ContestJudge", Some("x/new:high")),
        ("ContestGate", Some("x/gate")),
        ("ReferenceScout", None),
        ("OpenSourceScout", Some("  ")),
    ]
    .into_iter()
    .map(|(name, model)| (name.to_string(), model.map(str::to_string)))
    .collect();
    let merged = omp::merge_overrides(&current, &models);
    assert_eq!(
        Value::Object(merged),
        json!({"reviewer": "x/review", "ContestJudge": "x/new:high", "ContestGate": "x/gate"}),
        "a blank or null choice removes the harness override; other agents' overrides stay"
    );
}

#[test]
fn agent_models_must_name_real_agents() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut value = config::defaults();
    value["agent_models"] = json!({"ContestJudge": "x/y", "ContestJugde": "x/y"});
    let cfg: config::Config = serde_json::from_value(value).unwrap();
    assert_eq!(harness::install::unknown_agents(&cfg, &root).unwrap(), vec!["ContestJugde".to_string()]);
}

/// `git -C <dir> <args>` with a throwaway identity; trimmed stdout.
fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn doctor_ignores_commits_that_change_only_documentation() {
    let dir = scratch("docs-only");
    let write = |path: &str, text: &str| {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    let commit = |message: &str| {
        git_in(&dir, &["add", "-A"]);
        git_in(&dir, &["commit", "-q", "-m", message]);
        git_in(&dir, &["rev-parse", "--short=12", "HEAD"])
    };
    git_in(&dir, &["init", "-q", "-b", "main"]);
    write("src/main.rs", "fn main() {}\n");
    write("harness/prompts/launch.md", "a\n");
    let built = commit("build");
    for doc in ["README.md", "README_ko.md", "CONTRIBUTING_ko.md", "CHANGELOG.md", "docs/CONTRACT.md"] {
        write(doc, "text\n");
    }
    commit("docs");
    assert!(harness::doctor::docs_only_since(&dir, &built));
    write("harness/prompts/launch.md", "b\n");
    commit("prompt");
    assert!(!harness::doctor::docs_only_since(&dir, &built), "prompts tell agents which commands exist");
    assert!(!harness::doctor::docs_only_since(&dir, "0123456789ab"), "a commit the clone does not have");
}

#[test]
fn doctor_reports_uncommitted_runtime_inputs_even_when_head_matches() {
    use harness::doctor::{Level, checkout_version};
    let dir = scratch("doctor-dirty");
    git_in(&dir, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(dir.join(".gitignore"), "data/\n").unwrap();
    git_in(&dir, &["add", "-A"]);
    git_in(&dir, &["commit", "-q", "-m", "build"]);
    let built = git_in(&dir, &["rev-parse", "--short=12", "HEAD"]);
    assert_eq!(checkout_version(&dir, &built, "test").level, Level::Ok);
    std::fs::write(dir.join("README.md"), "documentation\n").unwrap();
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("data/config.json"), "{}\n").unwrap();
    assert_eq!(checkout_version(&dir, &built, "test").level, Level::Ok);
    std::fs::write(dir.join("src/main.rs"), "fn main() { todo!() }\n").unwrap();
    assert_eq!(checkout_version(&dir, &built, "test").level, Level::Warn, "unstaged code");
    git_in(&dir, &["add", "src/main.rs"]);
    assert_eq!(checkout_version(&dir, &built, "test").level, Level::Warn, "staged code");
    git_in(&dir, &["commit", "-q", "-m", "changed"]);
    let built = git_in(&dir, &["rev-parse", "--short=12", "HEAD"]);
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::write(dir.join("scripts/new-helper.sh"), "true\n").unwrap();
    let index = std::fs::read(dir.join(".git/index")).unwrap();
    let index_modified = std::fs::metadata(dir.join(".git/index")).unwrap().modified().unwrap();
    assert_eq!(checkout_version(&dir, &built, "test").level, Level::Warn, "untracked helper");
    assert_eq!(std::fs::read(dir.join(".git/index")).unwrap(), index);
    assert_eq!(std::fs::metadata(dir.join(".git/index")).unwrap().modified().unwrap(), index_modified);
}

#[test]
fn doctor_directory_check_preserves_existing_probe_and_symlink_target() {
    use harness::doctor::{Level, contests_root_check};
    let root = scratch("doctor-probe");
    let dir = root.join("contests");
    std::fs::create_dir(&dir).unwrap();
    let probe = dir.join(".harness-doctor-probe");
    std::fs::write(&probe, b"existing file").unwrap();
    assert_eq!(contests_root_check(&dir).level, Level::Ok);
    assert_eq!(std::fs::read(&probe).unwrap(), b"existing file");
    std::fs::remove_file(&probe).unwrap();
    let target = root.join("other-file");
    std::fs::write(&target, b"must survive").unwrap();
    std::os::unix::fs::symlink(&target, &probe).unwrap();
    assert_eq!(contests_root_check(&dir).level, Level::Ok);
    assert!(probe.is_symlink());
    assert_eq!(std::fs::read(&target).unwrap(), b"must survive");
    assert_eq!(contests_root_check(&root.join("missing")).level, Level::Warn);
    assert!(!root.join("missing").exists());
}

#[test]
fn doctor_creates_no_registry_lock_or_probe_in_an_existing_data_directory() {
    let root = checkout("doctor-read-only");
    let contests = root.join("contests");
    std::fs::create_dir(&contests).unwrap();
    std::fs::write(
        root.join("data/config.json"),
        json!({"contests_root": contests, "workspace": "headless"}).to_string(),
    )
    .unwrap();
    let registry = root.join("data/registry.json");
    std::fs::write(&registry, "{\"version\":1,\"contests\":{}}\n").unwrap();
    let before = std::fs::read(&registry).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ach"))
        .args(["doctor", "--json"])
        .env("ACH_HOME", &root)
        .env("HOME", &root)
        .env("PATH", root.join("no-executables"))
        .env_remove("ACH_SESSION")
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["checks"].as_array().unwrap().iter().any(|c| c["name"] == "registry" && c["level"] == "ok"));
    assert_eq!(std::fs::read(&registry).unwrap(), before);
    assert!(!root.join("data/registry.lock").exists());
    assert!(!contests.join(".harness-doctor-probe").exists());
}

/// A checkout with the repository's prompts and agents and its own empty `data/`.
fn checkout(name: &str) -> PathBuf {
    let base = scratch(name);
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = base.join("checkout");
    std::fs::create_dir_all(root.join("data")).unwrap();
    for dir in ["harness", "agents", "skills"] {
        std::os::unix::fs::symlink(repo.join(dir), root.join(dir)).unwrap();
    }
    for example in ["config.example.json", "profile.example.md"] {
        std::fs::copy(repo.join("data").join(example), root.join("data").join(example)).unwrap();
    }
    root
}

#[test]
fn init_creates_private_files_once_and_never_overwrites() {
    let root = checkout("init");
    // A fresh clone's `data/` gets the umask's mode, which lets other users list it.
    std::fs::set_permissions(root.join("data"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let run = || {
        let out = Command::new(env!("CARGO_BIN_EXE_ach"))
            .args(["init", "--json"])
            .env("ACH_HOME", &root)
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let first = run();
    let created: Vec<&str> = first["created"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(created.iter().any(|p| p.ends_with("data/config.json")), "{first}");
    assert!(created.iter().any(|p| p.ends_with("data/profile.md")), "{first}");
    assert_eq!(mode(&root.join("data/config.json")), 0o600);
    assert_eq!(first["tightened"], json!([root.join("data").display().to_string()]), "{first}");
    assert_eq!(mode(&root.join("data")), 0o700);
    assert_eq!(mode(&root.join("data/profile.md")), 0o600);
    assert!(first["checks"].as_array().is_some_and(|c| !c.is_empty()));
    assert!(first["next"].as_str().unwrap().ends_with("INIT.md"));

    // The user's edits survive a second run, which creates nothing.
    std::fs::write(root.join("data/config.json"), "{\"workspace\": \"tmux\"}\n").unwrap();
    let second = run();
    assert_eq!(second["created"], json!([]), "{second}");
    assert_eq!(second["tightened"], json!([]), "{second}");
    assert_eq!(std::fs::read_to_string(root.join("data/config.json")).unwrap(), "{\"workspace\": \"tmux\"}\n");
}
