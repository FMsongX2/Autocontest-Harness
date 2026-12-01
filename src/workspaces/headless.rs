use std::fs::{self, File};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::{Open, Workspace, shell_join};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::registry::Entry;

pub struct Headless;

const SIGTERM: i32 = 15;
const ESRCH: i32 = 3;

unsafe extern "C" {
    fn setsid() -> i32;
    fn kill(pid: i32, sig: i32) -> i32;
}

/// `pid:<pid>[/<start>]:<log>` → the pid.
pub fn pid_of(handle: &str) -> Result<i32> {
    Ok(parse(handle)?.0)
}

/// `pid:<pid>[/<start>]:<log>` → (pid, start time recorded at launch). Handles written before the
/// start time was recorded have none.
fn parse(handle: &str) -> Result<(i32, Option<&str>)> {
    let rest = handle.strip_prefix("pid:").ok_or_else(|| Error(format!("headless handle이 아니다: {handle}")))?;
    let head = rest.split(':').next().unwrap_or_default();
    let (pid, start) = match head.split_once('/') {
        Some((pid, start)) => (pid, Some(start).filter(|s| !s.is_empty())),
        None => (head, None),
    };
    match pid.parse::<i32>() {
        Ok(pid) if pid > 1 => Ok((pid, start)),
        _ => crate::bail!("headless handle의 pid가 잘못됐다: {handle}"),
    }
}

/// `pid:<pid>[/<start>]:<log>` → the log path (tail needs it and the trait only passes the handle).
fn log_path(handle: &str) -> Result<PathBuf> {
    let rest = handle.strip_prefix("pid:").ok_or_else(|| Error(format!("headless handle이 아니다: {handle}")))?;
    match rest.split_once(':') {
        Some((_, log)) if !log.is_empty() => Ok(PathBuf::from(log)),
        _ => crate::bail!("headless handle에 로그 경로가 없다: {handle}"),
    }
}

/// The start time of `pid` as `ps -o lstart=` prints it, with spaces and colons replaced so it fits
/// in the handle. `None` also covers denied or failed observation, not just a missing process.
pub fn start_time(pid: i32) -> Option<String> {
    let pid = pid.to_string();
    let out = crate::process::output("ps", &["-o", "lstart=", "-p", &pid], None, crate::process::LOCAL).ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let words: Vec<&str> = text.split_whitespace().collect();
    (out.status.success() && !words.is_empty()).then(|| words.join("_").replace(':', "."))
}

/// Whether `pid` has exited and only waits to be reaped (`ps` state `Z`).
fn zombie(pid: i32) -> Option<bool> {
    let pid = pid.to_string();
    let out = crate::process::output("ps", &["-o", "stat=", "-p", &pid], None, crate::process::LOCAL).ok()?;
    let state = String::from_utf8_lossy(&out.stdout);
    (out.status.success() && !state.trim().is_empty()).then(|| state.trim_start().starts_with('Z'))
}

fn group_present(pid: i32) -> Result<bool> {
    // SAFETY: signal 0 observes the group without signalling it.
    if unsafe { kill(-pid, 0) } == 0 {
        return Ok(true);
    }
    let err = std::io::Error::last_os_error();
    if err.raw_os_error() == Some(ESRCH) {
        Ok(false)
    } else {
        Err(Error(format!("headless 세션(pid {pid}) 관측 실패: {err}")))
    }
}

fn terminate_group(pid: i32) -> Result<()> {
    // SAFETY: the caller checked the leader's recorded identity before signalling the group.
    if unsafe { kill(-pid, SIGTERM) } != 0 {
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() != Some(ESRCH) {
            crate::bail!("headless 세션(pid {pid}) 종료 실패: {err}");
        }
    }
    Ok(())
}

fn close_with(
    handle: &str,
    present: impl Fn(i32) -> Result<bool>,
    observe: impl Fn(i32) -> Option<String>,
    terminate: impl Fn(i32) -> Result<()>,
) -> Result<()> {
    let (pid, recorded) = parse(handle)?;
    if !present(pid)? {
        return Ok(());
    }
    match (recorded, observe(pid)) {
        (Some(expected), Some(actual)) if expected != actual => Ok(()),
        (Some(_), Some(_)) => terminate(pid),
        _ => crate::bail!("headless 세션(pid {pid}) identity_unverified: 시작 시각을 검증하지 못해 종료하지 않는다"),
    }
}

impl Workspace for Headless {
    fn name(&self) -> &'static str {
        "headless"
    }

    fn available(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        false
    }

    fn create(&self, _entry: &Entry, _config: &Config) -> Result<Option<String>> {
        Ok(None)
    }

    /// Detached in a new session with stdin closed; stdout and stderr go to `.harness/session.log`.
    fn open(&self, spec: &Open<'_>) -> Result<String> {
        // A known-unavailable observer is a precondition failure before any runner starts.
        if start_time(std::process::id() as i32).is_none() {
            crate::bail!("headless identity_observer_unavailable: ps로 프로세스 시작 시각을 확인할 수 없다");
        }
        let meta = spec.cwd.join(".harness");
        fs::create_dir_all(&meta)?;
        let log = meta.join("session.log");
        let out = File::options().create(true).append(true).open(&log)?;
        let err = out.try_clone()?;
        let mut command = Command::new("sh");
        command
            .arg("-c")
            .arg(shell_join(&spec.argv))
            .current_dir(&spec.cwd)
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err);
        // SAFETY: setsid is async-signal-safe and touches no memory of the parent.
        unsafe {
            command.pre_exec(|| if setsid() < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) });
        }
        let child = command.spawn().map_err(|e| Error(format!("headless 실행 실패: {e}")))?;
        let pid = child.id();
        // The start time lets `close` tell this session from a later process that reused the pid.
        // If observation becomes unavailable after spawn, retain the handle so the launch is not
        // silently replayed. is_open reports unknown and close refuses the unverifiable identity.
        let start = i32::try_from(pid).ok().and_then(start_time).map(|s| format!("/{s}")).unwrap_or_default();
        Ok(format!("pid:{pid}{start}:{}", log.display()))
    }

    fn tail(&self, handle: &str, lines: usize) -> Result<String> {
        let log = log_path(handle)?;
        let text = fs::read_to_string(&log).map_err(|e| Error(format!("{}: {e}", log.display())))?;
        let rows: Vec<&str> = text.trim_end().lines().collect();
        Ok(rows[rows.len().saturating_sub(lines)..].join("\n"))
    }

    /// SIGTERM to the session's process group (`sh -c` and the runner under it) if it still runs.
    /// Never a bare pid: when the pid now belongs to a process with another start time, the session
    /// is gone and the handle is stale, which counts as closed.
    fn close(&self, handle: &str) -> Result<()> {
        close_with(handle, group_present, start_time, terminate_group)
    }

    /// The session's process group still has members and its leader is the recorded process and
    /// not merely an unreaped exit (a zombie left to the process that started it).
    fn is_open(&self, handle: &str) -> Result<Option<bool>> {
        let (pid, start) = parse(handle)?;
        if !group_present(pid)? {
            return Ok(Some(false));
        }
        match (start, start_time(pid)) {
            (Some(expected), Some(actual)) if expected != actual => Ok(Some(false)),
            (Some(_), Some(_)) => Ok(zombie(pid).map(|z| !z)),
            _ => Ok(None),
        }
    }

    fn remove_workspace(&self, _workspace_id: &str) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn close_never_signals_unknown_legacy_or_reused_identity() {
        let signals = Cell::new(0);
        let terminate = |_| {
            signals.set(signals.get() + 1);
            Ok(())
        };
        for (handle, observed, refused) in [
            ("pid:42/old:/log", None, true),
            ("pid:42:/log", Some("now".to_string()), true),
            ("pid:42/old:/log", Some("now".to_string()), false),
        ] {
            assert_eq!(close_with(handle, |_| Ok(true), |_| observed.clone(), terminate).is_err(), refused);
        }
        assert!(
            close_with("pid:42/old:/log", |_| Err(Error("denied".into())), |_| Some("old".into()), terminate).is_err()
        );
        close_with("pid:42/old:/log", |_| Ok(false), |_| None, terminate).unwrap();
        assert_eq!(signals.get(), 0);
        close_with("pid:42/old:/log", |_| Ok(true), |_| Some("old".into()), terminate).unwrap();
        assert_eq!(signals.get(), 1);
    }
}
