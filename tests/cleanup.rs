//! Cleanup after a confirmed submission against stub `orca` and `gh` commands and local bare remotes: the scheduled
//! sweep (`ach tick`) cleans what is provably finished, closes only shells proven untouched,
//! keeps every receipt, hash and record, never touches a shell with work in it or an unresolved
//! submission, closes only the session of a contest with a follow-up, and after a restart finishes
//! only the closes that were left owed. Nothing here touches the real `data/`, Orca or `~/.Trash`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};

use chrono::{DateTime, Duration, FixedOffset, Utc};
use harness::clean::{self, Options, PENDING_CLOSE};
use harness::ledger::{self, Ledger};
use harness::readiness::sha256_file;
use harness::registry::{self, Entry, HistoryItem, NewEntry, new_entry};
use harness::workspaces::orca::{idle_default_shell, owner_comment};
use serde_json::{Value, json};

/// `orca` stub over `state.json` next to it: `{workspaces: {id: comment}, terminals: [listed
/// terminal], reads: {handle: read result}}`. `terminal close` marks a handle closed and
/// `worktree rm` a workspace removed; both then drop out of `terminal list`, and `terminal show`
/// answers `connected: false` for them. Every call is logged to `orca.log`.
const ORCA: &str = r#"#!/usr/bin/env python3
import json, os, sys
here = os.path.dirname(os.path.abspath(__file__))
args = sys.argv[1:]
with open(os.path.join(here, 'orca.log'), 'a') as log:
    log.write(' '.join(args) + '\n')
path = os.path.join(here, 'state.json')
state = json.load(open(path)) if os.path.exists(path) else {}
workspaces, terminals, reads = state.get('workspaces', {}), state.get('terminals', []), state.get('reads', {})
def mark(kind, key):
    return os.path.join(here, kind + '-' + key.replace('/', '_').replace(':', '_'))
def gone(t):
    return os.path.exists(mark('closed', t['handle'])) or os.path.exists(mark('removed', t['worktreeId']))
def arg(name):
    return args[args.index(name) + 1] if name in args else ''
def ok(result):
    print(json.dumps({'ok': True, 'result': result}))
def err(code):
    print(json.dumps({'ok': False, 'error': {'code': code}}))
cmd = ' '.join(args[:2])
if cmd == 'worktree show':
    ws = arg('--worktree')[3:]
    if ws in workspaces and not os.path.exists(mark('removed', ws)):
        ok({'worktree': {'id': ws, 'comment': workspaces[ws]}})
    else:
        err('selector_not_found')
elif cmd == 'worktree rm':
    open(mark('removed', arg('--worktree')[3:]), 'w').close()
    ok({})
elif cmd == 'terminal list':
    ws = arg('--worktree')[3:]
    ok({'terminals': [t for t in terminals if t['worktreeId'] == ws and not gone(t)], 'truncated': False})
elif cmd == 'terminal read':
    handle = arg('--terminal')
    ok({'terminal': reads[handle]}) if handle in reads else err('terminal_not_found')
elif cmd == 'terminal show':
    found = [t for t in terminals if t['handle'] == arg('--terminal')]
    ok({'terminal': {'connected': not gone(found[0])}}) if found else err('terminal_handle_stale')
elif cmd == 'terminal close':
    open(mark('closed', arg('--terminal')), 'w').close()
    ok({})
else:
    ok({})
"#;

/// `gh` stub: a release is the folder `gh-state/<owner>__<name>/<tag>/` next to it and an asset a
/// file in it. `release upload` fails while `gh-fail` exists; while `gh-corrupt` exists the API
/// reports a digest that matches no file. Every call is logged to `gh.log`.
const GH: &str = r#"#!/usr/bin/env python3
import hashlib, json, os, shutil, sys
here = os.path.dirname(os.path.abspath(__file__))
args = sys.argv[1:]
with open(os.path.join(here, 'gh.log'), 'a') as log:
    log.write(' '.join(args) + '\n')
def arg(name):
    return args[args.index(name) + 1] if name in args else ''
def release(repo, tag):
    return os.path.join(here, 'gh-state', repo.replace('/', '__'), tag)
cmd = args[:2]
if cmd == ['release', 'view']:
    sys.exit(0 if os.path.isdir(release(arg('-R'), args[2])) else 1)
elif cmd == ['release', 'create']:
    os.makedirs(release(arg('-R'), args[2]))
elif cmd == ['release', 'upload']:
    if os.path.exists(os.path.join(here, 'gh-fail')):
        sys.stderr.write('upload failed\n')
        sys.exit(1)
    for path in args[args.index('--clobber') + 1:]:
        shutil.copyfile(path, os.path.join(release(arg('-R'), args[2]), os.path.basename(path)))
elif args[0] == 'api':
    _, owner, name, _, _, tag = args[1].split('/')
    target = release(owner + '/' + name, tag)
    assets = []
    for asset in sorted(os.listdir(target)):
        data = open(os.path.join(target, asset), 'rb').read()
        digest = '0' * 64 if os.path.exists(os.path.join(here, 'gh-corrupt')) else hashlib.sha256(data).hexdigest()
        assets.append({'name': asset, 'size': len(data), 'digest': 'sha256:' + digest})
    print(json.dumps({'assets': assets}))
"#;

struct Stubs {
    dir: PathBuf,
}

/// Stub `orca` first on PATH, a temporary `HOME` (no `~/.Trash`, so folders go to `data/trash`)
/// and `ACH_HOME`. Set once, before any test of this binary reads the environment.
static STUBS: LazyLock<Stubs> = LazyLock::new(|| {
    let dir = std::env::temp_dir().join(format!("harness-cleanup-stubs-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("home")).unwrap();
    fs::create_dir_all(dir.join("ach-home/data")).unwrap();
    for (name, script) in [("orca", ORCA), ("gh", GH)] {
        fs::write(dir.join(name), script).unwrap();
        fs::set_permissions(dir.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap_or_default());
    // SAFETY: runs once, inside the LazyLock, before any test of this binary reads the environment.
    unsafe {
        std::env::set_var("PATH", path);
        std::env::set_var("HOME", dir.join("home"));
        std::env::set_var("ACH_HOME", dir.join("ach-home"));
        std::env::remove_var("ACH_SESSION");
    }
    Stubs { dir }
});

/// The tests share one registry and one stub state, so they run one at a time, each from a clean
/// stub state.
fn setup() -> (&'static Stubs, MutexGuard<'static, ()>) {
    static SERIAL: Mutex<()> = Mutex::new(());
    let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = &*STUBS;
    for file in fs::read_dir(&stubs.dir).unwrap() {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let marker = name.starts_with("closed-") || name.starts_with("removed-") || name.starts_with("gh-");
        if (marker || name == "state.json") && path.is_file() {
            fs::remove_file(path).unwrap();
        } else if name == "gh-state" {
            fs::remove_dir_all(path).unwrap();
        }
    }
    fs::write(stubs.dir.join("orca.log"), "").unwrap();
    // Each test starts from an empty registry and ledger and the default configuration; the sweep
    // looks at every entry.
    let data = harness::paths::data();
    for file in ["registry.json", "submissions.json", "config.json"] {
        let _ = fs::remove_file(data.join(file));
    }
    (stubs, guard)
}

fn orca_log(stubs: &Stubs) -> String {
    fs::read_to_string(stubs.dir.join("orca.log")).unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn kst_now() -> DateTime<FixedOffset> {
    Utc::now().with_timezone(&harness::text::kst())
}

fn stamp(at: DateTime<FixedOffset>) -> String {
    at.format("%Y-%m-%dT%H:%M%:z").to_string()
}

const RECEIPT: &[u8] = b"receipt screenshot bytes";
const BRIEF_TOP: &str = "Current assignment: individual entry. Report progress to the main session.";

/// One contest folder: committed and pushed, with a receipt kept under `.private/submissions/a1/`
/// (as `ach submit` keeps it) and the harness brief prepended to `CONTEST.md` without a commit.
struct Contest {
    id: String,
    folder: PathBuf,
    workspace: String,
    receipt_sha: String,
}

fn contest(tag: &str) -> Contest {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("harness-cleanup-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let remote = root.join("remote.git");
    let folder = root.join(format!("Contest-{tag}-{n}"));
    fs::create_dir_all(folder.join("submission")).unwrap();
    git(&root, &["init", "-q", "--bare", remote.to_str().unwrap()]);
    git(&folder, &["init", "-q", "-b", "main"]);
    fs::write(folder.join(".gitignore"), ".private/\n").unwrap();
    let committed = "# Contest\n\n| 하네스 id | x |\n";
    fs::write(folder.join("CONTEST.md"), committed).unwrap();
    fs::write(folder.join("submission/final.pdf"), "final").unwrap();
    git(&folder, &["add", "-A"]);
    git(&folder, &["commit", "-q", "-m", "Final"]);
    git(&folder, &["remote", "add", "origin", remote.to_str().unwrap()]);
    git(&folder, &["push", "-q", "-u", "origin", "main"]);
    let receipt_sha = format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(RECEIPT));
    let kept = folder.join(".private/submissions/a1");
    fs::create_dir_all(&kept).unwrap();
    fs::write(kept.join(format!("{receipt_sha}.png")), RECEIPT).unwrap();
    fs::write(folder.join(".private/controller-brief.md"), format!("{BRIEF_TOP}\n\n# 실행 인계: Contest\n")).unwrap();
    fs::write(folder.join("CONTEST.md"), format!("{BRIEF_TOP}\n\n\n---\n\n{committed}")).unwrap();
    let id = format!("manual-cleanup-{tag}-{n}");
    let workspace = format!("repo::{}::workspace:01a13e24-bbc2-764a-b27c-5f3d2d0c{n:04}", root.display());
    Contest { id, folder, workspace, receipt_sha }
}

/// The registry entry of `c` in `state`, `minutes` after it entered that state, with a confirmed
/// receipt (attempt `a1`), readiness that rules out a follow-up, a ledger item and an Orca session.
fn stored(c: &Contest, state: &str, minutes: i64, followup: bool) -> Entry {
    let mut e = new_entry(NewEntry {
        id: &c.id,
        title: "정리 시험 공모전",
        url: &format!("https://example.com/{}", c.id),
        source: "manual",
        organizer: "주최",
        deadline: None,
        categories: vec![],
        note: None,
    });
    e.state = state.into();
    e.folder = Some(c.folder.display().to_string());
    e.session = Some(
        json!({"workspace": "orca", "workspace_id": c.workspace, "runner": "omp", "handle": format!("{}-agent", c.id)}),
    );
    let at = stamp(kst_now() - Duration::minutes(minutes));
    e.history.push(HistoryItem::new(
        at.clone(),
        Some("awaiting_approval".into()),
        "submitted",
        "agent",
        "제출 확인: 시도 a1",
    ));
    if state != "submitted" {
        e.history.push(HistoryItem::new(at.clone(), Some("submitted".into()), state, "agent", "후속 일정"));
    }
    e.extra.insert("submission_readiness".into(), json!({"seq": 1, "followup_required": followup}));
    let proof = json!([{"path": format!(".private/submissions/a1/{}.png", c.receipt_sha), "sha256": c.receipt_sha}]);
    e.extra.insert(
        "submission_txn".into(),
        json!({"attempts": [{"attempt_id": "a1", "status": "confirmed",
            "confirmation": {"receipt": "R-1", "confirmed_at": at, "proof": proof, "review_needed": false}}]}),
    );
    e.submissions.push(json!({"at": at, "method": "폼", "receipt": "R-1", "files": ["submission/final.pdf"],
        "attempt_id": "a1", "proof_sha256": [c.receipt_sha]}));
    registry::write(|reg| {
        reg.contests.insert(e.id.clone(), e.clone());
        Ok(())
    })
    .unwrap();
    let item = ledger::from_submit(&e, "폼", "R-1", &["submission/final.pdf".to_string()], "");
    ledger::write_at(&ledger::path(), |l: &mut Ledger| {
        l.upsert(item);
        Ok(())
    })
    .unwrap();
    e
}

fn current(id: &str) -> Entry {
    registry::read(|reg| Ok(reg.get(id)?.clone())).unwrap()
}

fn terminal(handle: &str, workspace: &str, title: &str, agent: Option<&str>) -> Value {
    json!({"handle": handle, "worktreeId": workspace, "title": title, "connected": true, "agentIdentity": agent})
}

fn read(lines: &[&str]) -> Value {
    json!({"status": "running", "tail": lines, "truncated": false, "limited": false})
}

const PROMPT: &str = "user@host Hackerton %";

/// `state.json` for the stub: each contest's workspace (owned by it), its agent and the given
/// extra terminals with their reads.
fn orca_state(stubs: &Stubs, contests: &[&Contest], extra: &[(Value, Value)]) {
    let mut workspaces = serde_json::Map::new();
    let mut terminals = Vec::new();
    let mut reads = serde_json::Map::new();
    for c in contests {
        workspaces.insert(c.workspace.clone(), json!(owner_comment(&c.id)));
        let agent = format!("{}-agent", c.id);
        terminals.push(terminal(&agent, &c.workspace, "omp - contest", Some("omp")));
        reads.insert(agent, read(&["agent at work"]));
    }
    for (t, r) in extra {
        reads.insert(t["handle"].as_str().unwrap().to_string(), r.clone());
        terminals.push(t.clone());
    }
    let state = json!({"workspaces": workspaces, "terminals": terminals, "reads": reads});
    fs::write(stubs.dir.join("state.json"), state.to_string()).unwrap();
}

fn ids(result: &Value, key: &str) -> Vec<String> {
    result[key].as_array().unwrap().iter().map(|v| v["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn a_confirmed_submission_is_cleaned_with_its_idle_default_shell_and_keeps_every_receipt() {
    let (stubs, _serial) = setup();
    let c = contest("done");
    let before = stored(&c, "submitted", 45, false);
    let shell = terminal("term-shell-done", &c.workspace, "Terminal 1", None);
    orca_state(stubs, &[&c], &[(shell, read(&[PROMPT, PROMPT]))]);

    let result = clean::sweep(kst_now()).unwrap();
    assert_eq!(ids(&result, "cleaned"), vec![c.id.clone()], "{result}");
    let log = orca_log(stubs);
    assert!(log.contains("terminal close --terminal term-shell-done"), "{log}");
    assert!(log.contains(&format!("terminal close --terminal {}-agent", c.id)), "{log}");
    assert!(log.contains(&format!("worktree rm --worktree id:{}", c.workspace)), "{log}");
    assert!(!c.folder.exists(), "the folder went to the trash");

    // The receipt kept by `ach submit` and the brief-carrying CONTEST.md are in the archive, byte
    // for byte, and every record of the submission is unchanged.
    let archive = harness::paths::data().join("archive").join(&c.id);
    let receipt = archive.join(format!(".private/submissions/a1/{}.png", c.receipt_sha));
    assert_eq!(sha256_file(&receipt).unwrap(), c.receipt_sha);
    assert!(fs::read_to_string(archive.join("CONTEST.md")).unwrap().starts_with(BRIEF_TOP));
    let after = current(&c.id);
    assert_eq!(after.state, "submitted");
    assert_eq!(after.submissions, before.submissions);
    assert_eq!(after.extra["submission_txn"], before.extra["submission_txn"]);
    assert!(after.session.is_none() && after.extra.contains_key("folder_removed_at"));
    let item = ledger::load_at(&ledger::path()).unwrap().get(&c.id).cloned().unwrap();
    assert_eq!(item.receipt, "R-1");
    assert_eq!(item.extra["archive"].as_str().unwrap(), archive.display().to_string());

    // A second sweep finds nothing left to do for it.
    fs::write(stubs.dir.join("orca.log"), "").unwrap();
    let again = clean::sweep(kst_now()).unwrap();
    assert!(ids(&again, "cleaned").is_empty() && ids(&again, "sessions_closed").is_empty(), "{again}");
    assert!(!orca_log(stubs).contains(&c.id), "a finished cleanup is not touched again");
}

#[test]
fn a_shell_with_work_in_it_is_never_closed_and_keeps_the_folder() {
    let (stubs, _serial) = setup();
    let c = contest("busy");
    stored(&c, "submitted", 45, false);
    let busy = terminal("term-busy", &c.workspace, "Terminal 1", None);
    orca_state(stubs, &[&c], &[(busy, read(&[PROMPT, &format!("{PROMPT} npm run dev"), "ready on :3000"]))]);

    let result = clean::sweep(kst_now()).unwrap();
    assert!(ids(&result, "cleaned").is_empty(), "{result}");
    let refused = result["refused"].to_string();
    assert!(refused.contains(&c.id) && refused.contains("term-busy"), "{result}");
    let log = orca_log(stubs);
    assert!(!log.contains("terminal close --terminal term-busy"), "{log}");
    assert!(!log.contains("worktree rm"), "{log}");
    assert!(c.folder.join("submission/final.pdf").exists(), "the folder stays");
    let after = current(&c.id);
    assert!(!after.extra.contains_key("folder_removed_at"));
    assert_eq!(after.session.unwrap()["workspace_id"], c.workspace, "the session record is kept for a retry");
}

#[test]
fn only_untouched_default_shells_in_the_contests_own_workspace_are_idle() {
    let ws = "repo::/x::workspace:a";
    let shell = terminal("t", ws, "Terminal 1", None);
    assert!(idle_default_shell(&shell, &read(&[PROMPT, "", PROMPT])));
    // A command typed, output printed, text in the composer, a lost history, a named tab, an agent.
    assert!(!idle_default_shell(&shell, &read(&[&format!("{PROMPT} ls")])));
    assert!(!idle_default_shell(&shell, &read(&[PROMPT, "file.txt", PROMPT])));
    let mut draft = read(&[PROMPT]);
    draft["draft"] = json!("rm -rf build");
    assert!(!idle_default_shell(&shell, &draft));
    let mut lost = read(&[PROMPT]);
    lost["truncated"] = json!(true);
    assert!(!idle_default_shell(&shell, &lost));
    assert!(!idle_default_shell(&shell, &json!({"status": "exited", "tail": [PROMPT], "truncated": false})));
    assert!(!idle_default_shell(&shell, &json!({"status": "running", "tail": [], "truncated": false})));
    assert!(!idle_default_shell(&terminal("t", ws, "dev server", None), &read(&[PROMPT])));
    assert!(!idle_default_shell(&terminal("t", ws, "Terminal 1", Some("omp")), &read(&[PROMPT])));
}

#[test]
fn a_followup_closes_only_the_session_and_open_or_unknown_submissions_keep_everything() {
    let (stubs, _serial) = setup();
    let follow = contest("follow");
    stored(&follow, "followup_pending", 45, true);
    let unknown = contest("unknown");
    let mut e = stored(&unknown, "submitted", 45, false);
    e.extra["submission_txn"]["attempts"]
        .as_array_mut()
        .unwrap()
        .push(json!({"attempt_id": "a2", "status": "unknown", "unknown": {"reason": "timeout"}}));
    registry::write(|reg| {
        reg.contests.insert(e.id.clone(), e.clone());
        Ok(())
    })
    .unwrap();
    let fresh = contest("fresh");
    stored(&fresh, "submitted", 3, false);
    let follow_shell = terminal("term-shell-follow", &follow.workspace, "Terminal 1", None);
    let unknown_shell = terminal("term-shell-unknown", &unknown.workspace, "Terminal 1", None);
    orca_state(
        stubs,
        &[&follow, &unknown, &fresh],
        &[(follow_shell, read(&[PROMPT])), (unknown_shell, read(&[PROMPT]))],
    );

    let result = clean::sweep(kst_now()).unwrap();
    assert_eq!(ids(&result, "sessions_closed"), vec![follow.id.clone()], "{result}");
    assert!(ids(&result, "cleaned").is_empty(), "{result}");
    let log = orca_log(stubs);
    assert!(log.contains("terminal close --terminal term-shell-follow"), "{log}");
    assert!(log.contains(&format!("worktree rm --worktree id:{}", follow.workspace)), "{log}");
    assert!(follow.folder.join("submission/final.pdf").exists(), "a follow-up keeps its folder");
    let kept = current(&follow.id);
    assert_eq!(kept.state, "followup_pending");
    assert!(!kept.extra.contains_key("folder_removed_at"));
    assert_eq!(kept.session.unwrap()["handle"], Value::Null);

    for (c, what) in [(&unknown, "an unknown attempt"), (&fresh, "a submission inside its grace period")] {
        assert!(!log.contains(&c.id) && !log.contains(&c.workspace), "{what} is not touched: {log}");
        assert!(c.folder.exists(), "{what} keeps its folder");
        assert_eq!(current(&c.id).session.unwrap()["workspace_id"], c.workspace, "{what} keeps its session");
    }
}

#[test]
fn after_a_restart_only_the_close_left_owed_is_finished() {
    let (stubs, _serial) = setup();
    // Cleaned from inside its own session: the record is saved first and the close is owed.
    let own = contest("own");
    stored(&own, "submitted", 45, false);
    let done = contest("done-before");
    stored(&done, "submitted", 45, false);
    let shell = terminal("term-shell-own", &own.workspace, "Terminal 1", None);
    orca_state(stubs, &[&own, &done], &[(shell, read(&[PROMPT]))]);
    let opts = Options { own_session: Some(own.id.clone()), ..Options::default() };
    registry::write(|reg| {
        let entry = reg.get_mut(&own.id)?;
        let outcome = clean::clean(entry, &ledger::path(), &opts)?;
        assert!(outcome.ok, "{outcome:?}");
        Ok(())
    })
    .unwrap();
    let owed = current(&own.id);
    assert!(owed.session.is_none() && owed.extra.contains_key("folder_removed_at"));
    assert_eq!(owed.extra[PENDING_CLOSE]["handle"], format!("{}-agent", own.id));
    let closed_agent = format!("terminal close --terminal {}-agent", own.id);
    assert!(!orca_log(stubs).contains(&closed_agent), "its own terminal is never closed first");

    // The other contest was finished long ago: no session, folder gone.
    registry::write(|reg| {
        let entry = reg.get_mut(&done.id)?;
        entry.session = None;
        entry.extra.insert("folder_removed_at".into(), json!("2026-11-01T00:00+09:00"));
        Ok(())
    })
    .unwrap();
    fs::write(stubs.dir.join("orca.log"), "").unwrap();

    // The process stopped before closing (a restart): the next sweep finishes only that close.
    let result = clean::sweep(kst_now()).unwrap();
    assert_eq!(result["recovered"], json!([{"id": own.id, "closed": true}]), "{result}");
    let log = orca_log(stubs);
    assert!(log.contains(&format!("worktree rm --worktree id:{}", own.workspace)), "{log}");
    assert!(!log.contains(&done.id) && !log.contains(&done.workspace), "the finished contest is untouched: {log}");
    assert!(!current(&own.id).extra.contains_key(PENDING_CLOSE));
    let again = clean::sweep(kst_now()).unwrap();
    assert_eq!(again["recovered"], json!([]), "{again}");
}

/// Point `origin` of `c` at `https://github.com/<slug>.git` while git still reaches the local bare
/// remote (`insteadOf`), as a contest repository on GitHub looks to the harness.
fn github_origin(c: &Contest, slug: &str) {
    let remote = c.folder.parent().unwrap().join("remote.git");
    let url = format!("https://github.com/{slug}.git");
    git(&c.folder, &["config", &format!("url.{}.insteadOf", remote.display()), &url]);
    git(&c.folder, &["remote", "set-url", "origin", &url]);
}

const VIDEO: &str = "submission/영상 최종.mp4";
const SIGNED: &str = "submission/signed-form.pdf";

/// `c` as a submitted contest on GitHub whose submission also holds a video and a signed copy that
/// git ignores; the signed copy is recorded as a personalized copy of the committed form.
fn with_untracked_submission_files(c: &Contest, slug: &str) {
    fs::write(c.folder.join(".gitignore"), ".private/\nsubmission/*.mp4\nsubmission/signed-*\n").unwrap();
    git(&c.folder, &["commit", "-q", "-m", "Ignore large and signed files", ".gitignore"]);
    git(&c.folder, &["push", "-q"]);
    github_origin(c, slug);
    fs::write(c.folder.join(VIDEO), "video bytes").unwrap();
    fs::write(c.folder.join(SIGNED), "signed").unwrap();
    stored(c, "submitted", 45, false);
    registry::write(|reg| {
        let entry = reg.get_mut(&c.id)?;
        entry.submissions[0]["files"] = json!(["submission/final.pdf", VIDEO, SIGNED]);
        entry.extra.insert(
            "submission_readiness".into(),
            json!({"seq": 2, "followup_required": false,
                "artifacts": [{"path": SIGNED, "sha256": "x", "source": "submission/final.pdf"}]}),
        );
        Ok(())
    })
    .unwrap();
    let config = json!({"cleanup": {"remote_assets": true, "purge": true}});
    fs::write(harness::paths::data().join("config.json"), config.to_string()).unwrap();
}

#[test]
fn untracked_submission_files_go_to_the_release_and_the_folder_is_deleted() {
    let (stubs, _serial) = setup();
    let c = contest("remote");
    with_untracked_submission_files(&c, "acme/demo-remote");
    orca_state(stubs, &[&c], &[]);
    let video_sha = sha256_file(&c.folder.join(VIDEO)).unwrap();

    let result = clean::sweep(kst_now()).unwrap();
    assert_eq!(ids(&result, "cleaned"), vec![c.id.clone()], "{result}");
    let url = "https://github.com/acme/demo-remote/releases/tag/ach-submission";
    assert_eq!(result["cleaned"][0]["release"], url, "{result}");
    assert!(result["cleaned"][0]["trash"].is_null(), "deleted, not trashed: {result}");
    assert!(!c.folder.exists());

    // The release holds the video under an ASCII name, and the manifest names its path.
    let release = stubs.dir.join("gh-state/acme__demo-remote/ach-submission");
    let asset = format!("01-{}.mp4", &video_sha[..12]);
    assert_eq!(sha256_file(&release.join(&asset)).unwrap(), video_sha);
    let manifest: Value = serde_json::from_str(&fs::read_to_string(release.join("MANIFEST.json")).unwrap()).unwrap();
    assert_eq!(manifest["files"], json!([{"path": VIDEO, "asset": asset, "bytes": 11, "sha256": video_sha}]));
    assert_eq!(fs::read_dir(&release).unwrap().count(), 2, "the signed copy and the receipt never leave this machine");

    // What may not leave the machine is in the local archive; the uploaded video is not.
    let archive = harness::paths::data().join("archive").join(&c.id);
    assert!(archive.join(SIGNED).is_file() && !archive.join(VIDEO).exists());
    assert!(archive.join(format!(".private/submissions/a1/{}.png", c.receipt_sha)).is_file());
    let after = current(&c.id);
    assert_eq!(after.extra["release"]["url"], url);
    assert_eq!(after.extra["release"]["files"][0]["path"], VIDEO);
    let item = ledger::load_at(&ledger::path()).unwrap().get(&c.id).cloned().unwrap();
    assert_eq!(item.extra["release"]["repo"], "acme/demo-remote");
}

#[test]
fn a_file_the_release_cannot_prove_keeps_the_folder() {
    let (stubs, _serial) = setup();
    for (tag, marker, said) in [("unverified", "gh-corrupt", "SHA-256"), ("upload-failed", "gh-fail", "upload failed")]
    {
        let c = contest(tag);
        with_untracked_submission_files(&c, &format!("acme/{tag}"));
        orca_state(stubs, &[&c], &[]);
        fs::write(stubs.dir.join(marker), "").unwrap();

        let result = clean::sweep(kst_now()).unwrap();
        fs::remove_file(stubs.dir.join(marker)).unwrap();
        assert!(ids(&result, "cleaned").is_empty(), "{result}");
        let problems = result["refused"][0]["problems"].to_string();
        assert!(problems.contains("원격에 보관하지 못해") && problems.contains(said), "{problems}");
        assert!(c.folder.join(VIDEO).is_file());
        let after = current(&c.id);
        assert!(!after.extra.contains_key("folder_removed_at") && !after.extra.contains_key("release"));
        assert!(ledger::load_at(&ledger::path()).unwrap().get(&c.id).unwrap().extra.get("release").is_none());
        registry::write(|reg| {
            reg.contests.clear();
            Ok(())
        })
        .unwrap();
    }
}

#[test]
fn an_abandoned_contest_left_alone_is_cleaned_once_pushed_and_kept_while_it_is_not() {
    let (stubs, _serial) = setup();
    let pushed = contest("skipped-pushed");
    let ahead = contest("skipped-ahead");
    fs::write(ahead.folder.join("notes.md"), "draft").unwrap();
    git(&ahead.folder, &["add", "notes.md"]);
    git(&ahead.folder, &["commit", "-q", "-m", "Draft"]);
    for c in [&pushed, &ahead] {
        // Given up before any submission: no ledger record, and a follow-up flag that no longer matters.
        stored(c, "skipped", 45, true);
        registry::write(|reg| {
            let entry = reg.get_mut(&c.id)?;
            entry.submissions.clear();
            entry.extra.remove("submission_txn");
            Ok(())
        })
        .unwrap();
    }
    fs::remove_file(ledger::path()).unwrap();
    orca_state(stubs, &[&pushed, &ahead], &[]);

    // Committed to minutes ago: someone may still be working there by hand, so the folders stay.
    let soon = clean::sweep(kst_now()).unwrap();
    assert!(ids(&soon, "cleaned").is_empty() && pushed.folder.is_dir(), "{soon}");
    assert!(soon["refused"].as_array().unwrap().iter().all(|r| r["step"] != "clean"), "{soon}");

    let result = clean::sweep(kst_now() + Duration::days(clean::ABANDONED_IDLE_DAYS + 1)).unwrap();
    assert_eq!(ids(&result, "cleaned"), vec![pushed.id.clone()], "{result}");
    assert!(!pushed.folder.exists() && current(&pushed.id).extra.contains_key("folder_removed_at"));
    let refused = result["refused"].as_array().unwrap();
    let kept = refused.iter().find(|r| r["id"] == ahead.id.as_str()).unwrap();
    assert!(kept["problems"].to_string().contains("push 안 된 커밋이 1개"), "{kept}");
    assert!(ahead.folder.join("notes.md").is_file());
}

#[test]
fn a_session_that_finishes_its_own_contest_closes_itself_and_stays_resumable() {
    let (stubs, _serial) = setup();
    let c = contest("self");
    stored(&c, "followup_pending", 0, true);
    orca_state(stubs, &[&c], &[]);

    let closed = clean::close_own(&harness::paths::registry(), &c.id).unwrap();
    assert!(closed.is_some());
    let log = orca_log(stubs);
    assert!(log.contains(&format!("worktree rm --worktree id:{}", c.workspace)), "{log}");
    assert!(
        !log.contains(&format!("terminal close --terminal {}-agent", c.id)),
        "its own terminal goes with the workspace"
    );
    let after = current(&c.id);
    let session = after.session.as_ref().unwrap();
    assert!(session["handle"].is_null() && session["workspace_id"].is_null());
    assert_eq!(session["runner"], "omp", "the runner stays for ach resume");
    assert!(!after.extra.contains_key(PENDING_CLOSE) && c.folder.is_dir());
    assert_eq!(clean::close_own(&harness::paths::registry(), &c.id).unwrap(), None, "nothing left to close");

    // A contest that is still in progress is never closed this way.
    let running = contest("self-running");
    stored(&running, "running", 0, true);
    assert_eq!(clean::close_own(&harness::paths::registry(), &running.id).unwrap(), None);
    assert!(current(&running.id).session.unwrap()["handle"].is_string());
}
