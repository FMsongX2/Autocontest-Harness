//! `ach`: the Autocontest-Harness CLI. Agents call it; it is the only writer of the registry.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::LazyLock;

use clap::{Parser, Subcommand};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use harness::approval::{self, check_submission_policy, delegated_approval, persona_findings};
use harness::error::{Error, Result};
use harness::ledger;
use harness::registry::{self, Entry, NewEntry, STATES};
use harness::{
    amend, board, budget, clean, collect, config, dedupe, evaluation, guard, handoff, install, launch, lifecycle,
    profile, readiness, route, rules, runners, runtime, schedule, sources, submission, text,
};

const EXIT_DUPLICATE: u8 = 3;
/// `0.3.0 (<git sha>)`: the commit tells whether the binary matches the checkout (`ach doctor`).
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (", env!("ACH_GIT_SHA"), ")");
const EXIT_PERSONA: u8 = 4;

#[derive(Parser)]
#[command(name = "ach", version = VERSION, about = "Autocontest-Harness core, called by its agents (docs/CONTRACT.md)")]
struct Cli {
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Machine-readable CLI/controller contract.
    Contract,
    /// Run a managed controller or its brief maintenance command.
    Controller {
        #[arg(value_parser = ["approve", "queue", "briefs"])]
        mode: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Record verified completed work and the next safe action.
    Checkpoint {
        id: String,
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Observe workflow/runtime differences; --apply stores observations, never starts work.
    Reconcile {
        id: Option<String>,
        #[arg(long)]
        apply: bool,
    },
    /// Recover confirmed missing existing work from a verified checkpoint.
    Recover {
        id: String,
        #[arg(long)]
        expected_observation: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Capture official source evidence and review semantic rule changes.
    Rules {
        #[command(subcommand)]
        action: RulesAction,
    },
    /// Independent evaluation packets, measurements, comparisons and observed outcomes.
    Evaluation {
        #[command(subcommand)]
        action: EvaluationAction,
    },
    /// Durable submission intent and uncertainty, before and after external actions.
    Submission {
        #[command(subcommand)]
        action: SubmissionAction,
    },
    /// Collect new contests from the listing sites.
    Collect {
        /// A source name or `all`.
        #[arg(long, default_value = "all")]
        source: String,
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        pages: Option<u32>,
    },
    /// Add contests by hand or from ContestScout: one with --title/--url, or many with --from-file.
    Add {
        #[arg(long, required_unless_present = "from_file", conflicts_with = "from_file")]
        title: Option<String>,
        #[arg(long, required_unless_present = "from_file", conflicts_with = "from_file")]
        url: Option<String>,
        #[arg(long, conflicts_with = "from_file")]
        org: Option<String>,
        /// YYYY-MM-DD (taken as 23:59 KST) or YYYY-MM-DDTHH:MM+09:00.
        #[arg(long, conflicts_with = "from_file")]
        deadline: Option<String>,
        /// Default source (`scout` or `manual`); items in --from-file may set their own.
        #[arg(long, default_value = "manual", value_parser = ["scout", "manual"])]
        source: String,
        #[arg(long, conflicts_with = "from_file")]
        note: Option<String>,
        /// A JSON object or array of objects `{title, url, org?, deadline?, source?, note?, categories?}`
        /// (written with a file tool, so fetched text never passes through a shell).
        #[arg(long)]
        from_file: Option<PathBuf>,
        #[arg(long)]
        force: bool,
    },
    /// Find registry entries and contest folders that look like the same contest (exit 3 if any).
    DedupeCheck {
        /// The title to check (default with --id: the entry's title).
        #[arg(required_unless_present = "id")]
        title: Option<String>,
        #[arg(long)]
        url: Option<String>,
        /// Leave this entry out and take its title, URL, organizer and deadline (flags override).
        #[arg(long)]
        id: Option<String>,
        #[arg(long)]
        org: Option<String>,
        #[arg(long)]
        deadline: Option<String>,
    },
    /// List contests.
    List {
        #[arg(long, value_parser = STATES.to_vec())]
        state: Option<String>,
        #[arg(long = "type")]
        kind: Option<String>,
    },
    /// Show one entry.
    Show { id: String },
    /// Record a gate result (gate.json).
    Gate {
        id: String,
        #[arg(long)]
        file: PathBuf,
    },
    /// Fill in judging criteria that a recorded gate left empty, from the accepted official rules.
    /// Changes only `gate.criteria`. Refused inside contest sessions (ACH_SESSION set).
    GateCriteria {
        id: String,
        /// The corrected gate.json: the recorded gate with only `criteria` filled in.
        #[arg(long)]
        file: PathBuf,
        /// The work revision the caller reviewed (`ach approval-status`).
        #[arg(long)]
        expected_revision: usize,
        /// The request token the caller reviewed (`ach approval-status`), when the entry has one.
        #[arg(long)]
        expected_request: Option<String>,
        /// The `key` of the one accepted `criteria` rule to use, when the official rules give
        /// separate criteria per division or track. The rows must be that rule's rows exactly.
        #[arg(long, conflicts_with = "assumed_criteria")]
        criteria_key: Option<String>,
        /// The accepted official rules publish no criteria or weights: fill in the criteria every
        /// recorded score used, equal weights within a stage, marked "[가정]" in the gate reasons
        /// (only for a request ready but for its independent evaluation; one per work revision).
        #[arg(long)]
        assumed_criteria: bool,
        /// Check every condition and show the change without writing anything.
        #[arg(long)]
        dry_run: bool,
    },
    /// Create the folder, repository and workspace for a gated contest.
    Route {
        id: String,
        #[arg(long)]
        folder: Option<String>,
        #[arg(long)]
        no_repo: bool,
        #[arg(long)]
        no_workspace: bool,
    },
    /// Start the contest session.
    Launch {
        id: String,
        #[arg(long)]
        dry_run: bool,
        /// Launch even when the level or memory limit is reached.
        #[arg(long)]
        force: bool,
    },
    /// Restart an existing contest session without changing its work revision.
    Restart {
        id: String,
        #[arg(long)]
        restore: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Resume submitted or follow-up work, checking capacity and restoring a real session.
    Resume {
        id: String,
        #[arg(long)]
        restore: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Close an idle session only if the observed state and history still match.
    SessionClose {
        id: String,
        #[arg(long, value_parser = STATES.to_vec())]
        expected_state: String,
        #[arg(long)]
        expected_history: usize,
        #[arg(long)]
        dry_run: bool,
    },
    /// Show the tail of a contest session's screen or log.
    Peek {
        id: String,
        #[arg(long, default_value_t = 40)]
        lines: usize,
    },
    /// Scan a contest folder and its commit messages for persona traces (exit 4 if any).
    Check { id: String },
    /// Record structured submission readiness, or show the current record.
    Readiness {
        id: String,
        #[arg(long)]
        file: Option<PathBuf>,
        /// Bind reviewed personalized copies while retaining the approved original artifacts.
        #[arg(long, requires = "file")]
        personalized: bool,
    },
    /// Current approval validity and eligibility under the active delegation.
    ApprovalStatus { id: String },
    /// Apply the standing delegation to a request that waits for approval: when it covers the
    /// contest and `approval-status` is eligible, record the delegated approval and tell the
    /// recorded contest session through Orca orchestration mail. Without an id: every contest in
    /// `awaiting_approval`. Journaled per request, so nothing is approved or handed off twice.
    /// Refused inside contest sessions (ACH_SESSION set) unless `--dry-run`.
    Handoff {
        id: Option<String>,
        /// Check every condition and show what would happen without writing or sending anything.
        #[arg(long)]
        dry_run: bool,
        /// Send again a handoff whose outcome is unknown or whose retries ran out, for exactly this
        /// request token. Only after confirming that the session never received the message.
        #[arg(long, requires = "id")]
        resend_request: Option<String>,
        /// What triggered this run (recorded with a new request).
        #[arg(long, default_value = "manual")]
        trigger: String,
    },
    /// Move an entry to another state.
    Transition {
        id: String,
        #[arg(value_parser = STATES.to_vec())]
        state: String,
        #[arg(long, conflicts_with = "note_file")]
        note: Option<String>,
        /// Read the note from this file (verbatim), so fetched text never passes through a shell.
        #[arg(long)]
        note_file: Option<PathBuf>,
        #[arg(long, default_value = "agent")]
        by: String,
        /// Enter awaiting_approval despite persona-guard findings, with the reason
        /// (for example a character's line in a story).
        #[arg(long)]
        persona_ok: Option<String>,
        /// Enter awaiting_approval (levels 2-5) without a passing final score, with the reason
        /// (for example the deadline).
        #[arg(long)]
        score_ok: Option<String>,
    },
    /// Record the user's approval: ends a level 5 plan review (`plan_review → running`) or approves
    /// the submission (`awaiting_approval`). Refused inside contest sessions (ACH_SESSION set).
    Approve {
        id: String,
        /// The user's approval message, verbatim, with its time.
        #[arg(long, required_unless_present = "note_file", conflicts_with = "note_file")]
        note: Option<String>,
        /// Read the approval message from this file (verbatim).
        #[arg(long)]
        note_file: Option<PathBuf>,
        #[arg(long, default_value = "user")]
        by: String,
        /// Use the user's active scoped submission delegation (never plan approval).
        #[arg(long, requires = "expected_request")]
        delegated: bool,
        /// Compare-and-set token returned by approval-status.
        #[arg(long, requires = "delegated")]
        expected_request: Option<String>,
    },
    /// Record a ContestJudge score (with --stage and --file) or show the score history.
    Score {
        id: String,
        #[arg(long, value_parser = registry::SCORE_STAGES.to_vec(), requires = "file")]
        stage: Option<String>,
        /// ContestJudge output JSON (`.harness/judge/<stage>-<n>.json`).
        #[arg(long, requires = "stage")]
        file: Option<PathBuf>,
        #[arg(long, conflicts_with = "note_file")]
        note: Option<String>,
        /// Read the note from this file (verbatim), so fetched text never passes through a shell.
        #[arg(long)]
        note_file: Option<PathBuf>,
    },
    /// Confirm an already dispatched submission against verified receipt evidence.
    Submit {
        id: String,
        #[arg(long)]
        attempt: String,
        #[arg(long)]
        file: PathBuf,
    },
    /// List contests already submitted (data/submissions.json), or add/import them.
    Submitted {
        #[command(subcommand)]
        action: Option<SubmittedAction>,
    },
    /// Participant profile, a Markdown file you write yourself (data/profile.md): path, eligibility, show.
    Profile {
        #[command(subcommand)]
        action: ProfileAction,
    },
    /// Close the session and remove the local folder of a finished contest once it is safe
    /// (submitted or closed: recorded in the ledger; always: committed and pushed).
    Clean {
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        id: Option<String>,
        /// Every submitted, closed, skipped or duplicate contest that still has its folder.
        #[arg(long)]
        all: bool,
        #[arg(long)]
        dry_run: bool,
        /// Delete instead of moving to the Trash (config `cleanup.purge` makes it the default).
        #[arg(long)]
        purge: bool,
        /// Skip the safety checks.
        #[arg(long)]
        force: bool,
        /// The session's closing report for the main session, kept in the history note.
        #[arg(long, conflicts_with = "note_file")]
        note: Option<String>,
        /// Read the closing report from this file (verbatim).
        #[arg(long)]
        note_file: Option<PathBuf>,
    },
    /// Remaining quota and recommended workers per provider.
    Budget,
    /// How many sessions can start now (overall and per level).
    Capacity,
    /// Rewrite BOARD.md.
    Board,
    /// One control-loop pass: collect, list what needs a gate, optionally launch, refresh the board.
    Tick {
        #[arg(long)]
        auto_launch: bool,
        #[arg(long)]
        no_collect: bool,
    },
    /// Install agents, the skill and the extension for runner adapters (default: the configured runner).
    Install {
        #[arg(long = "runner")]
        runners: Vec<String>,
        /// Every compiled-in runner whose CLI is installed.
        #[arg(long)]
        all: bool,
    },
    /// Open the main interface session (persona + harness role) at the repository root.
    Chat {
        #[arg(long)]
        runner: Option<String>,
        #[arg(long)]
        workspace: Option<String>,
    },
    /// Run the scheduled automation once with the configured runner (what launchd starts).
    Autorun,
    /// Check that this checkout, its config, the tools it calls and the scheduled run are ready.
    Doctor,
    /// Create the files a new checkout needs (data/, config.json, profile.md from the examples;
    /// existing files are kept), then run the doctor. An agent continues with INIT.md.
    Init,
    /// Read or change data/config.json; every change is validated before it is written.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// The harness agents: default model, the model chosen in `agent_models`, and what the runner
    /// applies now.
    Agents,
    /// Install, remove or inspect the scheduled run (config `schedule`: cron, scheduler, scout_hours).
    Schedule {
        #[command(subcommand)]
        action: ScheduleAction,
    },
}

#[derive(Subcommand)]
enum RulesAction {
    Capture {
        id: String,
        #[arg(long)]
        file: PathBuf,
    },
    Review {
        id: String,
        #[arg(long)]
        file: PathBuf,
    },
    Acknowledge {
        id: String,
        #[arg(long, value_parser = ["gate", "plan", "final"])]
        stage: String,
        #[arg(long)]
        file: PathBuf,
    },
    Status {
        id: String,
    },
}

#[derive(Subcommand)]
enum EvaluationAction {
    Prepare {
        id: String,
        #[arg(long)]
        file: PathBuf,
    },
    Record {
        id: String,
        #[arg(long)]
        file: PathBuf,
    },
    Report {
        id: String,
    },
    Outcome {
        id: String,
        #[arg(long)]
        file: PathBuf,
    },
    Calibration,
}

#[derive(Subcommand)]
enum SubmissionAction {
    Intent {
        id: String,
        #[arg(long)]
        file: PathBuf,
    },
    Start {
        id: String,
        #[arg(long)]
        attempt: String,
    },
    Unknown {
        id: String,
        #[arg(long)]
        attempt: String,
        #[arg(long)]
        file: PathBuf,
    },
    Resolve {
        id: String,
        #[arg(long)]
        attempt: String,
        #[arg(long)]
        file: PathBuf,
    },
    Status {
        id: String,
    },
}

#[derive(Subcommand)]
enum ConfigAction {
    /// The config file path.
    Path,
    /// The effective value of a dotted key (defaults + file), or the whole config.
    Get { key: Option<String> },
    /// Set a dotted key (`schedule.cron`, `agent_models.ContestJudge`). The value is read as JSON
    /// when it parses (numbers, true/false, null, "...", [...], {...}), otherwise as a string.
    Set { key: String, value: String },
    /// Remove a key from the file so its default applies again.
    Unset { key: String },
}

#[derive(Subcommand)]
enum ScheduleAction {
    /// Create or update the scheduled run on the scheduler with `schedule.cron`.
    Install {
        /// `orca`, `launchd` or `cron` (default: config `schedule.scheduler`).
        #[arg(long)]
        scheduler: Option<String>,
    },
    /// Remove the scheduled run from the scheduler.
    Remove {
        /// `orca`, `launchd` or `cron` (default: config `schedule.scheduler`).
        #[arg(long)]
        scheduler: Option<String>,
    },
    /// The configured schedule and what Orca and launchd actually have.
    Status,
}

#[derive(Subcommand)]
enum SubmittedAction {
    /// Record a contest submitted outside the harness.
    Add {
        #[arg(long)]
        title: String,
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        org: Option<String>,
        /// YYYY-MM-DD or YYYY-MM-DDTHH:MM+09:00 (default: now).
        #[arg(long)]
        date: Option<String>,
        #[arg(long)]
        method: Option<String>,
        #[arg(long)]
        receipt: Option<String>,
        #[arg(long)]
        folder: Option<String>,
        #[arg(long)]
        note: Option<String>,
    },
    /// Copy submitted contests from the registry once (existing keys are skipped).
    Import,
}

#[derive(Subcommand)]
enum ProfileAction {
    /// The profile file path and whether it exists.
    Path,
    /// The `## 참가 자격` section only (what ContestGate reads; no personal details).
    Eligibility,
    /// The whole profile, personal details included: only for a contest whose submission the user
    /// approved (`ach approve`) or that is already submitted.
    Show {
        /// The contest id the details are for (inside a contest session: its own id).
        #[arg(long = "for")]
        for_id: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    // --help and --version never get here (clap answers them); every command needs the checkout.
    // Doctor reports a missing checkout itself, with the fix.
    let result = if matches!(cli.command, Command::Doctor) {
        run(&cli)
    } else {
        harness::paths::checked_root().and_then(|_| run(&cli))
    };
    match result {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("오류: {err}");
            ExitCode::from(1)
        }
    }
}

/// Print the text (or JSON) on stdout. A reader that went away (`| head`) is not an error: the
/// work is already done, so the rest of the output is dropped quietly.
fn emit(json_mode: bool, payload: &impl Serialize, text: Option<String>) -> Result<()> {
    use std::io::Write;
    let out = match text {
        Some(text) if !json_mode => text,
        _ => serde_json::to_string_pretty(payload)?,
    };
    let mut stdout = std::io::stdout().lock();
    match writeln!(stdout, "{out}").and_then(|()| stdout.flush()) {
        Err(err) if err.kind() != std::io::ErrorKind::BrokenPipe => Err(err.into()),
        _ => Ok(()),
    }
}

fn line(e: &Entry) -> String {
    line_at(e, e.id.chars().count())
}

/// One row per entry with the id column as wide as the longest id.
fn rows<'a>(entries: impl IntoIterator<Item = &'a Entry> + Clone) -> Vec<String> {
    let width = entries.clone().into_iter().map(|e| e.id.chars().count()).max().unwrap_or(0);
    entries.into_iter().map(|e| line_at(e, width)).collect()
}

fn line_at(e: &Entry, id_width: usize) -> String {
    let level = e.level.map(|l| format!("L{l}")).unwrap_or_else(|| "-".into());
    let today = chrono::Utc::now().with_timezone(&text::kst()).date_naive();
    let dday = board::dday(e.deadline.as_deref(), today);
    let title: String = e.title.chars().take(60).collect();
    let kind = e.kind.as_deref().unwrap_or("-");
    format!("{:<id_width$} {:<17} {:<7} {:<8} {:<3} {}", e.id, e.state, dday, kind, level, title)
}

/// A string field of a JSON result for text output: `-` when it is missing or null.
fn shown(value: &Value) -> &str {
    value.as_str().filter(|s| !s.is_empty()).unwrap_or("-")
}

/// `\n경고: …` for each string in the result's `warnings`.
fn warning_lines(result: &Value) -> String {
    let warnings = result["warnings"].as_array().map(Vec::as_slice).unwrap_or_default();
    warnings.iter().filter_map(Value::as_str).map(|w| format!("\n경고: {w}")).collect()
}

/// The contents of a `--*-file` option, verbatim; errors name the file.
fn read_file(path: &std::path::Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|err| Error(format!("{}: {err}", path.display())))
}

/// `--note`/`--note-file` (they are mutually exclusive).
fn note_value(note: &Option<String>, file: &Option<PathBuf>) -> Result<Option<String>> {
    match file {
        Some(path) => read_file(path).map(Some),
        None => Ok(note.clone()),
    }
}

fn run(cli: &Cli) -> Result<u8> {
    let json_mode = cli.json;
    if matches!(
        &cli.command,
        Command::Collect { .. }
            | Command::Add { .. }
            | Command::Gate { .. }
            | Command::Route { .. }
            | Command::Launch { dry_run: false, .. }
    ) && config::load()?.new_work_frozen
    {
        return Err(Error(
            "신규 공모전 작업이 동결됐다(new_work_frozen). 사용자가 해제하기 전에는 시작하지 않는다".into(),
        ));
    }
    match &cli.command {
        Command::Contract => {
            emit(
                json_mode,
                &json!({
                    "protocol": harness::CONTROL_PROTOCOL,
                    "version": env!("CARGO_PKG_VERSION"),
                    "capabilities": ["readiness", "reconcile", "checkpoint", "recover", "rules", "evaluation",
                        "submission_transactions", "managed_controllers", "new_work_freeze", "delegated_handoff",
                        "finished_cleanup", "workflow_evidence", "remote_assets", "self_close"]
                }),
                None,
            )?;
            Ok(0)
        }
        Command::Controller { mode, args } => {
            let status = std::process::Command::new("python3")
                .args(["-B", "-u", "-m", "controllers", mode])
                .args(args)
                .current_dir(harness::paths::root())
                .env("ACH_HOME", harness::paths::root())
                .env("ACH_BIN", std::env::current_exe()?)
                .status()?;
            Ok(status.code().and_then(|code| u8::try_from(code).ok()).unwrap_or(1))
        }
        Command::Checkpoint { id, file } => {
            if file.is_some()
                && std::env::var(launch::SESSION_ENV).is_ok_and(|session| !session.is_empty() && session != *id)
            {
                return Err(Error(format!("{id}: 다른 공모전 세션은 이 checkpoint를 기록할 수 없다")));
            }
            let result = match file {
                Some(file) => mutate_json(id, file, runtime::checkpoint)?,
                None => registry::read(|reg| Ok(runtime::summary(reg.get(id)?)))?,
            };
            emit(json_mode, &result, None)?;
            Ok(0)
        }
        Command::Reconcile { id, apply } => {
            emit(json_mode, &runtime::reconcile(id.as_deref(), *apply)?, None)?;
            Ok(0)
        }
        Command::Recover { id, expected_observation, dry_run } => {
            emit(json_mode, &runtime::recover(id, expected_observation, &config::load()?, *dry_run)?, None)?;
            Ok(0)
        }
        Command::Rules { action } => {
            let result = match action {
                RulesAction::Capture { id, file } => {
                    let raw: Value = serde_json::from_str(&read_file(file)?)?;
                    let base = registry::read(|reg| Ok(reg.get(id)?.clone()))?;
                    let mut work = base.clone();
                    let result = rules::capture(&mut work, &raw)?;
                    registry::write(|reg| {
                        let current = reg.get_mut(id)?;
                        if current.extra.get("rules") != base.extra.get("rules") {
                            return Err(Error("공고 근거가 수집 중 바뀌었다. 최신 상태를 확인한다".into()));
                        }
                        registry::merge_work(current, &base, work)
                    })?;
                    result
                }
                RulesAction::Review { id, file } => mutate_json(id, file, rules::review)?,
                RulesAction::Acknowledge { id, stage, file } => {
                    mutate_json(id, file, |entry, raw| rules::acknowledge(entry, stage, raw))?
                }
                RulesAction::Status { id } => registry::read(|reg| Ok(rules::status(reg.get(id)?)))?,
            };
            emit(json_mode, &result, None)?;
            if let RulesAction::Review { id, .. } | RulesAction::Acknowledge { id, .. } = action {
                delegated_handoff(id, "rules");
            }
            Ok(0)
        }
        Command::Evaluation { action } => {
            let result = match action {
                EvaluationAction::Prepare { id, file } => mutate_json(id, file, evaluation::prepare)?,
                EvaluationAction::Record { id, file } => mutate_json(id, file, evaluation::record)?,
                EvaluationAction::Report { id } => registry::read(|reg| Ok(evaluation::report(reg.get(id)?)))?,
                EvaluationAction::Outcome { id, file } => mutate_json(id, file, evaluation::outcome)?,
                EvaluationAction::Calibration => registry::read(|reg| Ok(evaluation::calibration(reg)))?,
            };
            emit(json_mode, &result, None)?;
            Ok(0)
        }
        Command::Submission { action } => {
            let result = match action {
                SubmissionAction::Intent { id, file } => mutate_json(id, file, |entry, raw| {
                    check_submission_policy(&config::load()?, entry)?;
                    submission::intent(entry, raw)
                })?,
                SubmissionAction::Start { id, attempt } => registry::write(|reg| {
                    let entry = reg.get_mut(id)?;
                    check_submission_policy(&config::load()?, entry)?;
                    submission::start(entry, attempt)
                })?,
                SubmissionAction::Unknown { id, attempt, file } => {
                    mutate_json(id, file, |entry, raw| submission::unknown(entry, attempt, raw))?
                }
                SubmissionAction::Resolve { id, attempt, file } => {
                    mutate_json(id, file, |entry, raw| submission::resolve(entry, attempt, raw))?
                }
                SubmissionAction::Status { id } => registry::read(|reg| Ok(submission::status(reg.get(id)?)))?,
            };
            emit(json_mode, &result, None)?;
            Ok(0)
        }
        Command::Collect { source, pages } => {
            let cfg = config::load()?;
            if source != "all" && sources::find(source).is_none() {
                let names: Vec<&str> = sources::SOURCES.iter().map(|s| s.name).collect();
                return Err(Error(format!("알 수 없는 출처: {source} (가능: {}, all)", names.join(", "))));
            }
            let report = collect::collect(&cfg, source, pages.unwrap_or(cfg.collect_pages))?;
            let new_lines = rows(&report.new);
            let seen: Vec<String> = report.seen.iter().map(|(k, v)| format!("{k} {v}")).collect();
            let mut lines = vec![
                format!(
                    "새 공고 {}건, 병합 {}건, 중복 {}건",
                    report.added.len(),
                    report.merged.len(),
                    report.duplicates.len()
                ),
                format!("출처별 목록: {}", seen.join(", ")),
            ];
            lines.extend(new_lines.iter().cloned());
            lines.extend(report.errors.iter().map(|e| format!("오류: {e}")));
            let mut payload = serde_json::to_value(&report)?;
            payload["new"] = json!(new_lines);
            emit(json_mode, &payload, Some(lines.join("\n")))?;
            let failed = !report.errors.is_empty() && report.added.is_empty() && report.merged.is_empty();
            Ok(u8::from(failed))
        }
        Command::Add { title, url, org, deadline, source, note, from_file, force } => {
            let items = match from_file {
                Some(path) => add_specs_from_file(path, source)?,
                None => {
                    let spec = AddSpec {
                        title: title.clone().unwrap_or_default(),
                        url: url.clone().unwrap_or_default(),
                        org: org.clone(),
                        deadline: deadline.clone(),
                        source: None,
                        note: note.clone(),
                        categories: Vec::new(),
                    };
                    vec![add_item(spec, source)?]
                }
            };
            let cfg = config::load()?;
            let submitted = ledger::load_at(&ledger::path())?;
            let outcomes = registry::write(|reg| {
                Ok(items.into_iter().map(|item| add_one(reg, &cfg, &submitted, item, *force)).collect::<Vec<_>>())
            })?;
            let held = outcomes.iter().any(|o| matches!(o, Added::Held { .. }));
            if from_file.is_none() {
                match outcomes.into_iter().next() {
                    Some(Added::Entry(entry)) => emit(json_mode, &entry, Some(format!("추가: {}", line(&entry))))?,
                    Some(Added::Held { matches, .. }) => {
                        let listing = serde_json::to_string_pretty(&matches)?;
                        emit(
                            json_mode,
                            &json!({"duplicate": true, "matches": matches}),
                            Some(format!(
                                "같은 공모전으로 보이는 항목이 있어 추가하지 않았다(--force로 강제):\n{listing}"
                            )),
                        )?;
                    }
                    None => {}
                }
            } else {
                let added: Vec<&Entry> =
                    outcomes.iter().filter_map(|o| if let Added::Entry(e) = o { Some(&**e) } else { None }).collect();
                let duplicates: Vec<Value> = outcomes
                    .iter()
                    .filter_map(|o| match o {
                        Added::Held { title, url, matches } => {
                            Some(json!({"title": title, "url": url, "matches": matches}))
                        }
                        Added::Entry(_) => None,
                    })
                    .collect();
                let mut lines =
                    vec![format!("추가 {}건, 중복으로 보류 {}건(--force로 강제)", added.len(), duplicates.len())];
                lines.extend(rows(added.iter().copied()).into_iter().map(|l| format!("추가: {l}")));
                for dup in &duplicates {
                    lines.push(format!("보류: {} {}", shown(&dup["title"]), serde_json::to_string(&dup["matches"])?));
                }
                emit(json_mode, &json!({"added": added, "duplicates": duplicates}), Some(lines.join("\n")))?;
            }
            Ok(if held { EXIT_DUPLICATE } else { 0 })
        }
        Command::DedupeCheck { title, url, id, org, deadline } => {
            let cfg = config::load()?;
            let submitted = ledger::load_at(&ledger::path())?;
            let matches = registry::read(|reg| {
                let own = id.as_deref().and_then(|i| reg.contests.get(i));
                let title = match (title.as_deref(), own) {
                    (Some(title), _) => title,
                    (None, Some(entry)) => entry.title.as_str(),
                    (None, None) => match id {
                        Some(id) => return Err(Error(format!("레지스트리에 없는 id: {id}"))),
                        None => return Err(Error("제목이나 --id가 필요하다".into())),
                    },
                };
                let query = dedupe::Query {
                    title,
                    url: url.as_deref().or(own.map(|e| e.url.as_str())).unwrap_or(""),
                    include_folders: true,
                    exclude_id: id.as_deref(),
                    strict: false,
                    organizer: org.as_deref().or(own.map(|e| e.organizer.as_str())).unwrap_or(""),
                    deadline: deadline.as_deref().or(own.and_then(|e| e.deadline.as_deref())),
                    submitted: Some(&submitted),
                };
                Ok(dedupe::find_matches(reg, &cfg, &query))
            })?;
            let text = if matches.is_empty() {
                "겹치는 항목 없음".to_string()
            } else {
                matches.iter().map(serde_json::to_string).collect::<std::result::Result<Vec<_>, _>>()?.join("\n")
            };
            emit(json_mode, &json!({"matches": matches}), Some(text))?;
            Ok(if matches.is_empty() { 0 } else { EXIT_DUPLICATE })
        }
        Command::List { state, kind } => {
            let mut rows: Vec<Entry> = registry::read(|reg| {
                Ok(reg
                    .contests
                    .values()
                    .filter(|e| {
                        state.as_ref().is_none_or(|s| &e.state == s)
                            && kind.as_ref().is_none_or(|k| e.kind.as_ref() == Some(k))
                    })
                    .cloned()
                    .collect())
            })?;
            rows.sort_by(|a, b| a.deadline.as_deref().unwrap_or("9999").cmp(b.deadline.as_deref().unwrap_or("9999")));
            let text = if rows.is_empty() { "(없음)".to_string() } else { self::rows(&rows).join("\n") };
            emit(json_mode, &rows, Some(text))?;
            Ok(0)
        }
        Command::Show { id } => {
            let entry = registry::read(|reg| Ok(reg.get(id)?.clone()))?;
            emit(json_mode, &entry, None)?;
            Ok(0)
        }
        Command::Gate { id, file } => {
            let raw = read_file(file)?;
            let gate: Value = serde_json::from_str(&raw).map_err(|err| Error(format!("{}: {err}", file.display())))?;
            let entry = registry::write(|reg| {
                let entry = reg.get_mut(id)?;
                registry::apply_gate(entry, gate, "ContestGate")?;
                Ok(entry.clone())
            })?;
            emit(json_mode, &entry, Some(format!("게이트 기록: {}", line(&entry))))?;
            Ok(0)
        }
        Command::GateCriteria {
            id,
            file,
            expected_revision,
            expected_request,
            criteria_key,
            assumed_criteria,
            dry_run,
        } => {
            let text = read_file(file)?;
            let session = std::env::var(launch::SESSION_ENV).ok();
            let request = amend::Request {
                path: file,
                text: &text,
                expected_revision: *expected_revision,
                expected_request: expected_request.as_deref(),
                criteria_key: criteria_key.as_deref(),
                assumed: *assumed_criteria,
                session: session.as_deref(),
                dry_run: *dry_run,
            };
            let result = if *dry_run {
                registry::read(|reg| amend::gate_criteria(&mut reg.get(id)?.clone(), &request))?
            } else {
                registry::write(|reg| amend::gate_criteria(reg.get_mut(id)?, &request))?
            };
            emit(json_mode, &result, None)?;
            Ok(0)
        }
        Command::Route { id, folder, no_repo, no_workspace } => {
            let cfg = config::load()?;
            let submitted = ledger::load_at(&ledger::path())?;
            // gh/git/orca run on a copy without the registry lock; only a finished route is stored.
            let base = registry::read(|reg| Ok(reg.get(id)?.clone()))?;
            let (_, summary) = route_stored(&base, &cfg, &submitted, folder.as_deref(), !no_repo, !no_workspace)?;
            let mut text = format!(
                "라우팅: {} (저장소 {}, 작업 공간 {})",
                shown(&summary["folder"]),
                shown(&summary["repo"]),
                shown(&summary["workspace_id"]),
            );
            text.push_str(&warning_lines(&summary));
            emit(json_mode, &summary, Some(text))?;
            Ok(0)
        }
        Command::Launch { id, dry_run, force } => {
            let cfg = config::load()?;
            let result = if *dry_run {
                let mut copy = registry::read(|reg| Ok(reg.get(id)?.clone()))?;
                launch::launch(&mut copy, &cfg, true)?
            } else {
                // One launch at a time: the capacity seen here stays true until this one is stored.
                let _guard = registry::launch_guard()?;
                let (base, running) = registry::read(|reg| Ok((reg.get(id)?.clone(), reg.running_by_level())))?;
                if base.state == "routed" && !force {
                    let cap = budget::capacity(&cfg, &running);
                    let free = base.level.and_then(|l| cap["slots_by_level"][l.to_string()].as_u64()).unwrap_or(0);
                    if free == 0 {
                        return Err(Error(format!(
                            "{id}: 진행 중 공모전이 창(max_running {})을 채웠다(진행 중 {running:?}). 넘기려면 --force",
                            cfg.max_running,
                        )));
                    }
                }
                launch_stored(&base, &cfg)?
            };
            let mut text = format!("실행 명령: {}\n세션: {}", shown(&result["command"]), shown(&result["handle"]));
            if let Some(prompt) = result["prompt_text"].as_str() {
                text.push_str(&format!("\n\n{prompt}"));
            }
            text.push_str(&warning_lines(&result));
            emit(json_mode, &result, Some(text))?;
            Ok(0)
        }
        Command::Restart { id, restore, dry_run } => {
            let result = lifecycle::restart(id, &config::load()?, restore.as_deref(), *dry_run)?;
            emit(json_mode, &result, None)?;
            Ok(0)
        }
        Command::Resume { id, restore, dry_run } => {
            let result = lifecycle::resume(id, &config::load()?, restore.as_deref(), *dry_run)?;
            emit(json_mode, &result, None)?;
            Ok(0)
        }
        Command::SessionClose { id, expected_state, expected_history, dry_run } => {
            let result = lifecycle::close_idle(id, expected_state, *expected_history, *dry_run)?;
            emit(json_mode, &result, None)?;
            Ok(0)
        }
        Command::Peek { id, lines } => {
            let entry = registry::read(|reg| Ok(reg.get(id)?.clone()))?;
            let tail = launch::peek(&entry, *lines)?;
            emit(json_mode, &json!({"id": id, "tail": tail}), Some(tail.clone()))?;
            Ok(0)
        }
        Command::Check { id } => {
            let cfg = config::load()?;
            let entry = registry::read(|reg| Ok(reg.get(id)?.clone()))?;
            let terms = guard::terms(&cfg);
            let findings = persona_findings(&cfg, &entry)?;
            let text = if terms.is_empty() {
                "검사할 페르소나 표현이 없다(설정 persona.guard_terms와 persona.call_user가 비어 있음)".to_string()
            } else if findings.is_empty() {
                "페르소나 흔적 없음".to_string()
            } else {
                guard::describe(&findings, 50)
            };
            emit(json_mode, &json!({"id": id, "terms": terms, "findings": findings}), Some(text))?;
            Ok(if findings.is_empty() { 0 } else { EXIT_PERSONA })
        }
        Command::Readiness { id, file, personalized } => {
            let result = if let Some(file) = file {
                let raw: Value = serde_json::from_str(&read_file(file)?)?;
                registry::write(|reg| {
                    let entry = reg.get_mut(id)?;
                    if *personalized {
                        let cfg = config::load()?;
                        if delegated_approval(entry)
                            && (!cfg.delegation.covers(id) || !cfg.delegation.allow_personalization)
                        {
                            return Err(Error(
                                "개인정보·기존 서명 입력은 해당 제출의 명시적 허용 범위가 필요하다".into(),
                            ));
                        }
                        readiness::personalize(entry, &raw)
                    } else {
                        readiness::record(entry, &raw)
                    }
                })?
            } else {
                registry::read(|reg| {
                    Ok(reg.get(id)?.extra.get("submission_readiness").cloned().unwrap_or(Value::Null))
                })?
            };
            emit(json_mode, &result, None)?;
            if file.is_some() && !*personalized {
                delegated_handoff(id, "readiness");
            }
            Ok(0)
        }
        Command::Handoff { id, dry_run, resend_request, trigger } => {
            let session = std::env::var(launch::SESSION_ENV).ok().filter(|s| !s.is_empty());
            if !*dry_run && let Some(session) = &session {
                return Err(Error(format!(
                    "공모전 세션 안(ACH_SESSION={session})에서는 위임 인계를 실행할 수 없다. 상태는 ach handoff <id> --dry-run으로 본다"
                )));
            }
            let options = handoff::Options {
                trigger,
                dry_run: *dry_run,
                resend_request: resend_request.as_deref(),
                origin_session: None,
            };
            let (result, text) = match id {
                Some(id) => {
                    let result = handoff::run(id, &options)?;
                    let text = handoff::describe(&result);
                    (result, text)
                }
                None => {
                    let result = handoff::sweep(&options)?;
                    let lines: Vec<String> =
                        result["results"].as_array().into_iter().flatten().map(handoff::describe).collect();
                    let text = if lines.is_empty() {
                        "승인 대기 중인 공모전 없음".to_string()
                    } else {
                        lines.join("\n")
                    };
                    (result, text)
                }
            };
            emit(json_mode, &result, Some(text))?;
            Ok(0)
        }
        Command::ApprovalStatus { id } => {
            // `handoff` is what the delegated handoff would decide from the same records and files
            // (Orca is not asked), with the `display` state people are shown.
            let result = registry::read(|reg| {
                let cfg = config::load()?;
                let entry = reg.get(id)?;
                let mut status = approval::status(&cfg, entry)?;
                let assessed = handoff::assess(&cfg, entry, &status)?;
                status["handoff"] = json!({
                    "status": assessed["status"],
                    "reasons": assessed["reasons"],
                    "user_approval_request": assessed["user_approval_request"],
                    "display": assessed["display"],
                });
                Ok(status)
            })?;
            emit(json_mode, &result, None)?;
            Ok(0)
        }
        Command::Transition { id, state, note, note_file, by, persona_ok, score_ok } => {
            let mut note = note_value(note, note_file)?.unwrap_or_default();
            let _launch_guard = if state == "running" { Some(registry::launch_guard()?) } else { None };
            if state == "awaiting_approval" {
                let cfg = config::load()?;
                let current = registry::read(|reg| Ok(reg.get(id)?.clone()))?;
                let findings = persona_findings(&cfg, &current)?;
                if !findings.is_empty() {
                    let Some(reason) = persona_ok else {
                        return Err(Error(format!(
                            "{id}: 결과물이나 커밋 메시지에 페르소나 흔적이 있어 제출 승인 단계로 가지 않는다. 지우고 다시 시도한다(작품 속 대사처럼 의도한 표현이면 --persona-ok \"<사유>\"):\n{}",
                            guard::describe(&findings, 20)
                        )));
                    };
                    let exception = format!("페르소나 검사 예외({}건): {reason}", findings.len());
                    note = if note.is_empty() { exception } else { format!("{note} / {exception}") };
                }
            }
            let entry = registry::write(|reg| {
                let current = reg.get(id)?;
                if state == "running" {
                    if matches!(current.state.as_str(), "submitted" | "followup_pending") {
                        return Err(Error(format!(
                            "{id}: 후속 작업은 ach resume으로 용량 확인과 세션 복원을 함께 수행한다"
                        )));
                    }
                    if !registry::IN_PROGRESS.contains(&current.state.as_str()) {
                        ensure_capacity(&config::load()?, &reg.running_by_level(), current)?;
                    }
                }
                if state == "submitted" {
                    return Err(Error(format!("{id}: 제출 기록은 ach submit으로 남긴다")));
                }
                let entry = reg.get_mut(id)?;
                // The score gate runs only for allowed moves, so an illegal move keeps its own error.
                let mut note = note;
                let mut score_override = false;
                if registry::allowed(&entry.state).contains(&state.as_str())
                    && let Some(exception) = registry::score_gate(entry, state, score_ok.as_deref())?
                {
                    score_override = true;
                    note = if note.is_empty() { exception } else { format!("{note} / {exception}") };
                }
                registry::transition(entry, state, by, &note)?;
                if score_override {
                    let revision = registry::revision(entry);
                    if let Some(last) = entry.history.last_mut() {
                        last.extra.insert("score_override".into(), json!(true));
                        last.extra.insert("score_override_revision".into(), json!(revision));
                    }
                }
                Ok(entry.clone())
            })?;
            emit(json_mode, &entry, Some(format!("상태 변경: {}", line(&entry))))?;
            if state == "awaiting_approval" {
                delegated_handoff(id, "transition");
            }
            // A session that finished its own contest closes itself, last.
            if clean::SELF_CLOSING.contains(&state.as_str())
                && std::env::var(launch::SESSION_ENV).ok().as_deref() == Some(id.as_str())
                && let Err(err) = clean::close_own(&harness::paths::registry(), id)
            {
                eprintln!("이 세션을 닫지 못했다(다음 정리 순회가 닫는다): {err}");
            }
            Ok(0)
        }
        Command::Approve { id, note, note_file, by, delegated, expected_request } => {
            let note = note_value(note, note_file)?.unwrap_or_default();
            let session = std::env::var(launch::SESSION_ENV).ok();
            if by == "controller-delegated" && !delegated {
                return Err(Error("컨트롤러 승인은 --delegated와 --expected-request로 기록한다".into()));
            }
            let (entry, stage) = registry::write(|reg| {
                let entry = reg.get_mut(id)?;
                let cfg = config::load()?;
                let stage = if *delegated {
                    approval::approve_delegated(
                        &cfg,
                        entry,
                        &note,
                        session.as_deref(),
                        expected_request.as_deref().unwrap_or(""),
                    )?
                } else {
                    registry::approve(entry, &note, by, session.as_deref())?
                };
                Ok((entry.clone(), stage))
            })?;
            let what = if stage == "plan" { "계획 승인(running으로)" } else { "제출 승인" };
            emit(json_mode, &entry, Some(format!("{what}: {}", line(&entry))))?;
            Ok(0)
        }
        Command::Submit { id, attempt, file } => {
            let raw: Value = serde_json::from_str(&read_file(file)?)?;
            emit(json_mode, &submission::confirm(id, attempt, &raw)?, None)?;
            Ok(0)
        }
        Command::Score { id, stage, file, note, note_file } => {
            let (Some(stage), Some(file)) = (stage, file) else {
                let entry = registry::read(|reg| Ok(reg.get(id)?.clone()))?;
                let text = if entry.scores.is_empty() {
                    format!("{id}: 점수 기록 없음")
                } else {
                    entry.scores.iter().map(score_line).collect::<Vec<_>>().join("\n")
                };
                emit(json_mode, &json!({"id": id, "scores": entry.scores}), Some(text))?;
                return Ok(0);
            };
            let note = note_value(note, note_file)?;
            let raw = read_file(file)?;
            let judge: Value = serde_json::from_str(&raw).map_err(|err| Error(format!("{}: {err}", file.display())))?;
            let shown = file.canonicalize().unwrap_or_else(|_| file.clone());
            let final_rounds = config::load()?.final_rounds;
            let record = registry::write(|reg| {
                registry::record_score(
                    reg.get_mut(id)?,
                    &judge,
                    stage,
                    &shown.to_string_lossy(),
                    note.as_deref().unwrap_or(""),
                    final_rounds,
                )
            })?;
            emit(json_mode, &record, Some(format!("점수 기록: {id} {}", score_line(&record))))?;
            delegated_handoff(id, "score");
            Ok(0)
        }
        Command::Submitted { action } => submitted(json_mode, action.as_ref()),
        Command::Profile { action } => profile_command(json_mode, action),
        Command::Clean { id, all: _, dry_run, purge, force, note, note_file } => {
            let cleanup = config::load()?.cleanup;
            let opts = clean::Options {
                dry_run: *dry_run,
                purge: *purge || cleanup.purge,
                force: *force,
                own_session: std::env::var(launch::SESSION_ENV).ok().filter(|s| !s.is_empty()),
                remote_assets: cleanup.remote_assets,
                note: note_value(note, note_file)?,
                ..clean::Options::default()
            };
            let outcomes = clean::run(&harness::paths::registry(), &ledger::path(), id.as_deref(), &opts)?;
            let lines: Vec<String> = outcomes
                .iter()
                .map(|o| match (o.ok, *dry_run) {
                    (true, true) => format!("{} 정리 가능: {}", o.id, o.actions.join(" / ")),
                    (true, false) => format!("{} 정리함: {}", o.id, o.actions.join(" / ")),
                    (false, _) => format!("{} 정리 안 함: {}", o.id, o.problems.join(" / ")),
                })
                .collect();
            let text = if lines.is_empty() { "정리할 공모전 없음".to_string() } else { lines.join("\n") };
            if id.is_some() {
                emit(json_mode, &outcomes[0], Some(text))?;
            } else {
                emit(json_mode, &outcomes, Some(text))?;
            }
            Ok(u8::from(id.is_some() && !outcomes[0].ok))
        }
        Command::Budget => {
            let cfg = config::load()?;
            let report = budget::usage_report();
            let wins = budget::windows(&report, chrono::Utc::now().timestamp_millis());
            let rec = budget::recommend(&wins, cfg.max_workers);
            let mut lines: Vec<String> = wins
                .iter()
                .map(|w| {
                    format!(
                        "{:<14} {:<22} 남음 {:.0}% 남은시간 {:.0}% pace {}",
                        w.provider,
                        w.window,
                        w.remaining * 100.0,
                        w.time_left * 100.0,
                        w.pace
                    )
                })
                .collect();
            lines.extend(
                rec.iter()
                    .map(|(p, r)| format!("→ {p}: 워커 {}명 ({})", r["workers"], r["mode"].as_str().unwrap_or(""))),
            );
            emit(json_mode, &json!({"windows": wins, "recommendation": rec}), Some(lines.join("\n")))?;
            Ok(0)
        }
        Command::Capacity => {
            let cfg = config::load()?;
            let running = registry::read(|reg| Ok(reg.running_by_level()))?;
            let cap = budget::capacity(&cfg, &running);
            emit(json_mode, &cap, Some(capacity_text(&cap, &running)))?;
            Ok(0)
        }
        Command::Board => {
            let path = registry::read(board::write)?;
            emit(json_mode, &json!({"board": path}), Some(format!("보드 갱신: {}", path.display())))?;
            Ok(0)
        }
        Command::Tick { auto_launch, no_collect } => tick(json_mode, *auto_launch, *no_collect),
        Command::Install { runners: chosen, all } => {
            let cfg = config::load()?;
            let names: Vec<String> = if *all {
                runners::ALL.iter().filter(|r| r.available()).map(|r| r.name().to_string()).collect()
            } else if chosen.is_empty() {
                vec![cfg.runner.clone()]
            } else {
                chosen.clone()
            };
            let done = install::install(&cfg, &names)?;
            emit(json_mode, &done, Some(done.join("\n")))?;
            Ok(0)
        }
        Command::Chat { runner, workspace } => {
            let cfg = config::load()?;
            let result = launch::chat(&cfg, runner.as_deref(), workspace.as_deref())?;
            emit(json_mode, &result, Some(format!("메인 세션: {}", result["handle"].as_str().unwrap_or("-"))))?;
            Ok(0)
        }
        Command::Autorun => {
            let cfg = config::load()?;
            let result = schedule::autorun(&cfg)?;
            emit(json_mode, &result, None)?;
            Ok(u8::from(result["exit_code"].as_i64().is_some_and(|c| c != 0)))
        }
        Command::Doctor => {
            let checks = harness::doctor::run();
            emit(json_mode, &json!({"checks": checks}), Some(harness::doctor::text(&checks)))?;
            Ok(u8::from(checks.iter().any(|c| c.level == harness::doctor::Level::Fail)))
        }
        Command::Init => {
            let report = harness::init::init(&harness::paths::root())?;
            emit(json_mode, &report, Some(harness::init::text(&report)))?;
            Ok(0)
        }
        Command::Config { action } => {
            let path = harness::paths::config_file();
            let (result, text) = match action {
                ConfigAction::Path => (json!({"path": path, "exists": path.exists()}), path.display().to_string()),
                ConfigAction::Get { key } => {
                    let value = config::get_at(&path, key.as_deref())?;
                    let text = match &value {
                        Value::String(s) => s.clone(),
                        other => serde_json::to_string_pretty(other)?,
                    };
                    (value, text)
                }
                ConfigAction::Set { key, value } => {
                    check_delegation_writer(key)?;
                    let parsed = serde_json::from_str(value).unwrap_or_else(|_| Value::String(value.clone()));
                    let shown = serde_json::to_string(&parsed)?;
                    if key == "delegation" || key.starts_with("delegation.") {
                        registry::write(|_| config::set_at(&path, key, parsed))?;
                    } else {
                        config::set_at(&path, key, parsed)?;
                    }
                    (
                        json!({"path": path, "key": key, "value": config::get_at(&path, Some(key))?}),
                        format!("{key} = {shown}"),
                    )
                }
                ConfigAction::Unset { key } => {
                    check_delegation_writer(key)?;
                    if key == "delegation" || key.starts_with("delegation.") {
                        registry::write(|_| config::unset_at(&path, key))?;
                    } else {
                        config::unset_at(&path, key)?;
                    }
                    let value = config::get_at(&path, Some(key)).unwrap_or(Value::Null);
                    let text = format!("{key}: 기본값으로 돌아감({})", serde_json::to_string(&value)?);
                    (json!({"path": path, "key": key, "value": value}), text)
                }
            };
            emit(json_mode, &result, Some(text))?;
            Ok(0)
        }
        Command::Agents => {
            let cfg = config::load()?;
            let runner = runners::get(&cfg.runner)?;
            let applied = runner.agent_models().unwrap_or_default();
            let rows: Vec<Value> = runners::agent_docs(&harness::paths::root())?
                .into_iter()
                .map(|doc| {
                    let configured = cfg.agent_models.get(&doc.name).cloned().flatten();
                    json!({
                        "name": doc.name,
                        "description": doc.description,
                        "default_model": doc.model,
                        "configured": configured,
                        "applied": applied.get(&doc.name),
                    })
                })
                .collect();
            let text = rows
                .iter()
                .map(|r| {
                    let default = r["default_model"]
                        .as_array()
                        .map(|m| m.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "));
                    format!(
                        "{:<17} 기본 {:<20} 설정 {:<36} 적용 {}",
                        shown(&r["name"]),
                        default.unwrap_or_else(|| "-".into()),
                        shown(&r["configured"]),
                        shown(&r["applied"])
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            emit(json_mode, &rows, Some(text))?;
            Ok(0)
        }
        Command::Schedule { action } => {
            let cfg = config::load()?;
            let (result, text) = match action {
                ScheduleAction::Install { scheduler } => (schedule::install(&cfg, scheduler.as_deref())?, None),
                ScheduleAction::Remove { scheduler } => (schedule::remove(&cfg, scheduler.as_deref())?, None),
                ScheduleAction::Status => {
                    let status = schedule::status(&cfg)?;
                    let text = schedule::status_text(&status);
                    (status, Some(text))
                }
            };
            emit(json_mode, &result, text)?;
            Ok(0)
        }
    }
}

/// After a command that can complete a submission request: apply the standing delegation
/// (`handoff::hook`) and tell the caller on stderr what happened. Stdout keeps the command's own
/// output, and the command's result does not depend on the handoff.
fn delegated_handoff(id: &str, trigger: &str) {
    let session = std::env::var(launch::SESSION_ENV).ok();
    if let Some(result) = handoff::hook(id, trigger, session.as_deref()) {
        eprintln!("{}", handoff::describe(&result));
    }
}

fn mutate_json(
    id: &str,
    path: &std::path::Path,
    change: impl FnOnce(&mut Entry, &Value) -> Result<Value>,
) -> Result<Value> {
    let raw: Value = serde_json::from_str(&read_file(path)?)?;
    registry::write(|reg| change(reg.get_mut(id)?, &raw))
}

fn check_delegation_writer(key: &str) -> Result<()> {
    if (key == "delegation" || key.starts_with("delegation.") || key == "new_work_frozen")
        && std::env::var(launch::SESSION_ENV).is_ok_and(|id| !id.is_empty())
    {
        return Err(Error("공모전 세션은 사용자 위임 설정을 변경할 수 없다".into()));
    }
    Ok(())
}

fn ensure_capacity(cfg: &config::Config, running: &std::collections::BTreeMap<u8, usize>, entry: &Entry) -> Result<()> {
    let cap = budget::capacity(cfg, running);
    let free = entry.level.and_then(|level| cap["slots_by_level"][level.to_string()].as_u64()).unwrap_or(0);
    if free == 0 {
        return Err(Error(format!(
            "{}: 지금은 실행 용량이 없다(레벨 {:?}, 여유 {})",
            entry.id, entry.level, cap["slots"]
        )));
    }
    Ok(())
}

/// `시각 단계 총점/목표 판정 · 깎인 기준: 이름 -n, …` (the three largest losses).
fn score_line(score: &Value) -> String {
    let mut losses: Vec<(String, f64)> = score["criteria"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|c| {
                    let lost = c["weight"].as_f64().unwrap_or(0.0) - c["score"].as_f64().unwrap_or(0.0);
                    (c["name"].as_str().unwrap_or("-").to_string(), lost)
                })
                .filter(|(_, lost)| *lost > 0.0)
                .collect()
        })
        .unwrap_or_default();
    losses.sort_by(|a, b| b.1.total_cmp(&a.1));
    let lost: Vec<String> =
        losses.iter().take(3).map(|(name, lost)| format!("{name} -{}", registry::points(*lost))).collect();
    format!(
        "{} {:<5} {} {}{}",
        score["at"].as_str().unwrap_or("-"),
        score["stage"].as_str().unwrap_or("-"),
        registry::score_label(score),
        score["verdict"].as_str().unwrap_or("-"),
        if lost.is_empty() { String::new() } else { format!(" · 깎인 기준: {}", lost.join(", ")) }
    )
}

fn submitted(json_mode: bool, action: Option<&SubmittedAction>) -> Result<u8> {
    let path = ledger::path();
    match action {
        None => {
            let mut items = ledger::load_at(&path)?.submissions;
            items.sort_by(|a, b| a.submitted_at.cmp(&b.submitted_at));
            let dash = |s: &str| if s.is_empty() { "-".to_string() } else { s.to_string() };
            let mut lines = vec![format!("제출 기록 {}건 ({})", items.len(), path.display())];
            lines.extend(items.iter().map(|s| {
                let title: String = s.title.chars().take(60).collect();
                format!(
                    "{:<16} {title} | 방법 {} | 증빙 {}",
                    s.submitted_at.chars().take(16).collect::<String>().replace('T', " "),
                    dash(&s.method),
                    dash(&s.receipt)
                )
            }));
            emit(json_mode, &items, Some(lines.join("\n")))?;
        }
        Some(SubmittedAction::Add { title, url, org, date, method, receipt, folder, note }) => {
            let mut item = ledger::manual(ledger::Manual {
                title,
                url: url.as_deref().unwrap_or(""),
                organizer: org.as_deref().unwrap_or(""),
                date: date.as_deref(),
                method: method.as_deref().unwrap_or(""),
                receipt: receipt.as_deref().unwrap_or(""),
                folder: folder.as_deref(),
                note: note.as_deref().unwrap_or(""),
            })?;
            let added = ledger::write_at(&path, |l| Ok(l.add_manual(&mut item)))?;
            let verb = if added { "추가" } else { "갱신" };
            let text = format!("제출 기록 {verb}: {} {} ({})", item.submitted_at, item.title, item.key);
            emit(json_mode, &json!({"added": added, "submission": item}), Some(text))?;
        }
        Some(SubmittedAction::Import) => {
            let reg = registry::read(|reg| Ok(reg.clone()))?;
            let report = ledger::write_at(&path, |l| Ok(l.import(&reg)))?;
            let mut lines = vec![format!(
                "레지스트리에서 {}건 옮김, 이미 있어 건너뜀 {}건",
                report.added.len(),
                report.skipped.len()
            )];
            lines.extend(report.added.iter().map(|s| format!("- {} {} ({})", s.submitted_at, s.title, s.key)));
            emit(json_mode, &report, Some(lines.join("\n")))?;
        }
    }
    Ok(0)
}

fn profile_command(json_mode: bool, action: &ProfileAction) -> Result<u8> {
    let path = profile::path();
    match action {
        ProfileAction::Path => {
            let text = if path.exists() {
                path.display().to_string()
            } else {
                format!("{} (아직 없음: data/profile.example.md를 복사해 직접 쓴다)", path.display())
            };
            emit(json_mode, &json!({"path": path, "exists": path.exists()}), Some(text))?;
        }
        ProfileAction::Eligibility => {
            let text = profile::read_at(&path)?;
            warn_profile(&path, &text);
            let eligibility = profile::eligibility(&text)?;
            emit(json_mode, &json!({"path": path, "eligibility": eligibility}), Some(eligibility.clone()))?;
        }
        ProfileAction::Show { for_id } => {
            let session = std::env::var(launch::SESSION_ENV).ok();
            registry::read(|reg| {
                let entry = reg.get(for_id)?;
                registry::check_personal_access(entry, session.as_deref())?;
                if entry.state != "submitted" {
                    let cfg = config::load()?;
                    check_submission_policy(&cfg, entry)?;
                    if delegated_approval(entry) && !cfg.delegation.allow_personalization {
                        return Err(Error("위임된 제출의 개인정보 사용 범위가 허용되지 않았다".into()));
                    }
                }
                Ok(())
            })?;
            let text = profile::read_at(&path)?;
            warn_profile(&path, &text);
            emit(json_mode, &json!({"path": path, "text": text}), Some(text.clone()))?;
        }
    }
    Ok(0)
}

/// `[a-z0-9-]` key from the URL; a URL without letters or digits falls back to a hash of the title.
fn slug(url: &str, title: &str) -> String {
    static NON_ALNUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^0-9a-z]+").expect("valid regex"));
    let key: String = NON_ALNUM
        .replace_all(&dedupe::normalize_url(url).to_lowercase(), "-")
        .trim_matches('-')
        .chars()
        .take(48)
        .collect();
    let key = key.trim_end_matches('-');
    if !key.is_empty() {
        return key.to_string();
    }
    let hash = title.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{:08x}", hash as u32)
}

/// One `add` item as given (flags or one object of `--from-file`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddSpec {
    title: String,
    url: String,
    #[serde(default, alias = "organizer")]
    org: Option<String>,
    #[serde(default)]
    deadline: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    categories: Vec<String>,
}

/// A checked `add` item: one-line title, web URL, normalised deadline, known source.
struct AddItem {
    title: String,
    url: String,
    org: String,
    deadline: Option<String>,
    source: String,
    note: Option<String>,
    categories: Vec<String>,
}

fn add_item(spec: AddSpec, default_source: &str) -> Result<AddItem> {
    let title = text::one_line(&spec.title);
    if title.is_empty() {
        return Err(Error("title이 비어 있다".into()));
    }
    let url = spec.url.trim().to_string();
    if url.is_empty() {
        return Err(Error("url이 비어 있다".into()));
    }
    if !text::is_web_url(&url) {
        return Err(Error(format!("url은 http:// 또는 https:// 주소여야 한다: {url}")));
    }
    let deadline = match spec.deadline.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(raw) => Some(text::normalize_deadline(raw).ok_or_else(|| {
            Error(format!("deadline은 YYYY-MM-DD 또는 YYYY-MM-DDTHH:MM+09:00 형식의 실제 날짜여야 한다: {raw}"))
        })?),
        None => None,
    };
    let source = spec.source.unwrap_or_else(|| default_source.to_string());
    if !["scout", "manual"].contains(&source.as_str()) {
        return Err(Error(format!("source는 scout 또는 manual이어야 한다: {source}")));
    }
    Ok(AddItem {
        title,
        url,
        org: spec.org.unwrap_or_default(),
        deadline,
        source,
        note: spec.note,
        categories: spec.categories,
    })
}

/// Every item of an `add --from-file` file, all checked before anything is written.
fn add_specs_from_file(path: &std::path::Path, default_source: &str) -> Result<Vec<AddItem>> {
    let at = |err: &dyn std::fmt::Display| Error(format!("{}: {err}", path.display()));
    let value: Value = serde_json::from_str(&read_file(path)?).map_err(|err| at(&err))?;
    let values = match value {
        Value::Array(values) => values,
        Value::Object(_) => vec![value],
        _ => return Err(at(&"JSON 객체나 객체 배열이어야 한다")),
    };
    if values.is_empty() {
        return Err(at(&"추가할 항목이 없다"));
    }
    values
        .into_iter()
        .enumerate()
        .map(|(i, value)| {
            let spec: AddSpec = serde_json::from_value(value).map_err(|err| at(&format!("[{i}] {err}")))?;
            add_item(spec, default_source).map_err(|err| at(&format!("[{i}] {err}")))
        })
        .collect()
}

enum Added {
    Entry(Box<Entry>),
    Held { title: String, url: String, matches: Vec<Value> },
}

/// Insert one item unless it looks like a contest already known (then it is held back, unless
/// `force`). The id is `<source>-<url slug>`, with `-2`, `-3`, … when that is taken.
fn add_one(
    reg: &mut registry::Registry,
    cfg: &config::Config,
    submitted: &ledger::Ledger,
    item: AddItem,
    force: bool,
) -> Added {
    let query = dedupe::Query {
        title: &item.title,
        url: &item.url,
        include_folders: true,
        exclude_id: None,
        strict: false,
        organizer: "",
        deadline: None,
        submitted: Some(submitted),
    };
    let matches = dedupe::find_matches(reg, cfg, &query);
    if !matches.is_empty() && !force {
        return Added::Held { title: item.title, url: item.url, matches };
    }
    let base = format!("{}-{}", item.source, slug(&item.url, &item.title));
    let mut entry_id = base.clone();
    let mut n = 2;
    while reg.contests.contains_key(&entry_id) {
        entry_id = format!("{base}-{n}");
        n += 1;
    }
    let entry = registry::new_entry(NewEntry {
        id: &entry_id,
        title: &item.title,
        url: &item.url,
        source: &item.source,
        organizer: &item.org,
        deadline: item.deadline,
        categories: item.categories,
        note: item.note,
    });
    reg.contests.insert(entry_id, entry.clone());
    Added::Entry(Box::new(entry))
}

fn capacity_text(cap: &Value, running: &std::collections::BTreeMap<u8, usize>) -> String {
    let now_running: Vec<String> = running.iter().filter(|(_, n)| **n > 0).map(|(l, n)| format!("L{l} {n}")).collect();
    let ram = &cap["ram"];
    let gb = |v: &Value| v.as_f64().map(|n| format!("{n}GB")).unwrap_or_else(|| "알 수 없음".to_string());
    let mut text = format!(
        "새로 띄울 수 있는 세션 {}개(창 {}), 세션 안 권장 워커 {}명\n진행 중 {}({}), 메모리 {} 중 사용자 몫 {}를 뺀 예산 {}, 압박 {}, 한도 기준 {}",
        cap["slots"],
        cap["limits"]["max_running"],
        cap["recommended_workers"],
        cap["running"],
        if now_running.is_empty() { "없음".to_string() } else { now_running.join(" · ") },
        gb(&ram["available_gb"]),
        gb(&ram["reserve_gb"]),
        gb(&ram["budget_gb"]),
        ram["pressure"].as_str().unwrap_or("unknown"),
        cap["limits"]["basis"].as_str().unwrap_or("unknown"),
    );
    for warning in cap["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        text.push_str(&format!("\n참고: {warning}"));
    }
    text
}

fn tick(json_mode: bool, auto_launch: bool, no_collect: bool) -> Result<u8> {
    let cfg = config::load()?;
    let mut report =
        json!({"collect": null, "scout": false, "needs_gate": [], "launched": [], "waiting": [], "errors": []});
    // Requests that became eligible without an event of their own (a submission window that
    // opened, a handoff that was interrupted) are picked up here, also while new work is frozen.
    // A contest session never runs it.
    let in_session = std::env::var(launch::SESSION_ENV).is_ok_and(|session| !session.is_empty());
    let options = handoff::Options { trigger: "tick", dry_run: false, resend_request: None, origin_session: None };
    let (handoffs, handoff_error): (Vec<Value>, Option<String>) = match in_session {
        true => (Vec::new(), None),
        false => match handoff::sweep(&options) {
            Ok(mut swept) => (swept["results"].as_array_mut().map(std::mem::take).unwrap_or_default(), None),
            Err(err) => (Vec::new(), Some(format!("handoff: {err}"))),
        },
    };
    let handoff_lines: Vec<String> = handoffs.iter().map(handoff::describe).collect();
    report["handoff"] = json!(handoffs);
    // Finished contests clean up after themselves here too (frozen or not): owed session closes,
    // `submitted` folders whose receipt is confirmed and need no follow-up, and the sessions of
    // every other finished contest. A contest session never runs it.
    let (cleanup, cleanup_error) = match in_session {
        true => (Value::Null, None),
        false => match clean::sweep(chrono::Utc::now().with_timezone(&harness::text::kst())) {
            Ok(result) => (result, None),
            Err(err) => (Value::Null, Some(format!("cleanup: {err}"))),
        },
    };
    let cleanup_lines = cleanup_lines(&cleanup);
    report["cleanup"] = cleanup;
    let handoff_error: Option<String> = match (handoff_error, cleanup_error) {
        (Some(a), Some(b)) => Some(format!("{a}; {b}")),
        (a, b) => a.or(b),
    };
    if cfg.new_work_frozen {
        report["new_work_frozen"] = json!(true);
        report["errors"] = json!(handoff_error.iter().collect::<Vec<_>>());
        let mut lines = vec!["신규 작업 동결: 수집·게이트·실행을 건너뛴다".to_string()];
        lines.extend(handoff_error.iter().map(|e| format!("오류: {e}")));
        lines.extend(handoff_lines);
        lines.extend(cleanup_lines);
        emit(json_mode, &report, Some(lines.join("\n")))?;
        return Ok(0);
    }
    if !no_collect {
        let result = collect::collect(&cfg, "all", cfg.collect_pages)?;
        report["collect"] = serde_json::to_value(&result)?;
        // The scheduled run reads this to decide whether ContestScout searches the web this time.
        let hour = chrono::Timelike::hour(&chrono::Local::now()) as u8;
        report["scout"] = json!(schedule::scout_at(&cfg.schedule.scout_hours, hour)?);
    }
    let needs_gate: Vec<String> = registry::read(|reg| {
        Ok(reg.contests.values().filter(|e| e.state == "discovered").map(|e| e.id.clone()).collect())
    })?;
    report["needs_gate"] = json!(needs_gate);
    if auto_launch || cfg.auto_launch {
        // One launch pass at a time (shared with `ach launch`), so the capacity measured here
        // holds until every launch below is stored. The registry lock is taken only to read and to
        // store each result; route (gh/git push) and launch run on copies without it.
        let _guard = registry::launch_guard()?;
        let (mut ready, running) = registry::read(|reg| {
            let ready: Vec<Entry> =
                reg.contests.values().filter(|e| e.state == "gate_pass" || e.state == "routed").cloned().collect();
            Ok((ready, reg.running_by_level()))
        })?;
        ready.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| a.deadline.as_deref().unwrap_or("9999").cmp(b.deadline.as_deref().unwrap_or("9999")))
        });
        let cap = budget::capacity(&cfg, &running);
        let mut left = cap["slots"].as_u64().unwrap_or(0);
        report["capacity"] = cap;
        let submitted = ledger::load_at(&ledger::path())?;
        let (mut launched, mut waiting, mut errors, mut warnings) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for base in ready {
            let id = base.id.clone();
            if left == 0 {
                waiting.push(id);
                continue;
            }
            // A finished route is stored even when the launch after it fails: the next tick then
            // only launches.
            let attempt = if base.state == "gate_pass" {
                route_stored(&base, &cfg, &submitted, None, true, true).map(|(routed, summary)| {
                    let found = summary["warnings"].as_array().map(Vec::as_slice).unwrap_or_default();
                    warnings.extend(found.iter().filter_map(Value::as_str).map(|w| format!("{id}: {w}")));
                    routed
                })
            } else {
                Ok(base)
            }
            .and_then(|routed| launch_stored(&routed, &cfg));
            match attempt {
                Ok(mut result) => {
                    result["id"] = json!(id);
                    launched.push(result);
                    left -= 1;
                }
                Err(err) => errors.push(format!("{id}: {err}")),
            }
        }
        report["launched"] = json!(launched);
        report["waiting"] = json!(waiting);
        report["errors"] = json!(errors);
        report["warnings"] = json!(warnings);
    }
    if let (Some(error), Some(errors)) = (handoff_error, report["errors"].as_array_mut()) {
        errors.push(json!(error));
    }
    registry::read(board::write)?;
    let ids = |key: &str| -> Vec<String> {
        report[key]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
            .unwrap_or_default()
    };
    let launched_ids: Vec<String> = report["launched"]
        .as_array()
        .map(|a| a.iter().filter_map(|r| r["id"].as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let gate_ids = ids("needs_gate");
    let errors = ids("errors");
    let mut lines = Vec::new();
    if !errors.is_empty() {
        let attempted = errors.len() + launched_ids.len();
        lines.push(format!("오류 {}건(실행 시도 {attempted}건 중 실패):", errors.len()));
        lines.extend(errors.iter().map(|e| format!("오류: {e}")));
    }
    lines.extend([
        format!(
            "수집: {}",
            if report["collect"].is_null() { "-".to_string() } else { report["collect"]["seen"].to_string() }
        ),
        format!("웹 검색(ContestScout) 이번 회차: {}", if report["scout"] == true { "실행" } else { "안 함" }),
        format!(
            "게이트 대기 {}건: {}",
            gate_ids.len(),
            gate_ids.iter().take(20).cloned().collect::<Vec<_>>().join(", ")
        ),
        format!("실행 {}건: {}", launched_ids.len(), launched_ids.join(", ")),
        format!("상한으로 실행 대기 {}건: {}", ids("waiting").len(), ids("waiting").join(", ")),
    ]);
    lines.extend(ids("warnings").iter().map(|w| format!("경고: {w}")));
    lines.extend(handoff_lines);
    lines.extend(cleanup_lines);
    // Exit 0 even when launches failed: the report (needs_gate, waiting) is still valid for the
    // scheduled run, which reads `errors` from the JSON.
    emit(json_mode, &report, Some(lines.join("\n")))?;
    Ok(0)
}

/// One line per contest the sweep cleaned, closed or had to leave, for the tick summary.
fn cleanup_lines(cleanup: &Value) -> Vec<String> {
    let ids = |key: &str| -> Vec<String> {
        cleanup[key].as_array().into_iter().flatten().filter_map(|v| v["id"].as_str().map(str::to_string)).collect()
    };
    let mut lines = Vec::new();
    for (key, label) in
        [("cleaned", "정리(폴더·세션)"), ("sessions_closed", "세션만 닫음"), ("recovered", "남은 세션 닫기 재시도")]
    {
        let found = ids(key);
        if !found.is_empty() {
            lines.push(format!("{label} {}건: {}", found.len(), found.join(", ")));
        }
    }
    for item in cleanup["refused"].as_array().into_iter().flatten() {
        let problems: Vec<&str> = item["problems"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        lines.push(format!("정리 보류: {} ({})", item["id"].as_str().unwrap_or("?"), problems.join(" / ")));
    }
    lines
}

/// Route `base` (a copy of the stored entry) without holding the registry lock, then store the
/// result, unless another command changed the entry meanwhile. A failed route stores nothing.
fn route_stored(
    base: &Entry,
    cfg: &config::Config,
    submitted: &ledger::Ledger,
    folder: Option<&str>,
    repo: bool,
    workspace: bool,
) -> Result<(Entry, Value)> {
    let mut work = base.clone();
    let summary = route::route(&mut work, cfg, submitted, folder, repo, workspace)?;
    let stored = registry::write(|reg| {
        let current = reg.get_mut(&base.id)?;
        registry::merge_work(current, base, work)?;
        Ok(current.clone())
    })?;
    Ok((stored, summary))
}

/// Launch `base` on a copy without the registry lock and store the result. When the launch fails
/// but left a session record behind (a workspace it created), that record alone is stored so a
/// retry reuses it instead of creating another.
fn launch_stored(base: &Entry, cfg: &config::Config) -> Result<Value> {
    let mut work = base.clone();
    match launch::launch(&mut work, cfg, false) {
        Ok(result) => {
            registry::write(|reg| registry::merge_work(reg.get_mut(&base.id)?, base, work))
                .map_err(|err| Error(format!("{err} (세션은 이미 떴다: {})", shown(&result["handle"]))))?;
            Ok(result)
        }
        Err(err) => {
            if work.session != base.session {
                let session = work.session;
                let kept = registry::write(|reg| {
                    let current = reg.get_mut(&base.id)?;
                    if current.state == base.state && current.session == base.session {
                        current.session = session;
                    }
                    Ok(())
                });
                if let Err(save) = kept {
                    return Err(Error(format!("{err} (세션 기록 저장도 실패: {save})")));
                }
            }
            Err(err)
        }
    }
}

fn warn_profile(path: &std::path::Path, text: &str) {
    for warning in profile::warnings(path, text) {
        eprintln!("경고: {warning}");
    }
}
