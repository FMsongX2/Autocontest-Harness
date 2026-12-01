**English** · [한국어](CHANGELOG_ko.md)

# Changelog

All notable changes. Versions follow [Semantic Versioning](https://semver.org/); until 1.0, a minor version may change the CLI or file formats, and the entry says how.

## 0.10.0 - 2026-12-01

### Added
- New skill `skills/suno-download`: runs the vendored [radialmonster/suno-downloader](https://github.com/radialmonster/suno-downloader) console script (commit `fee4751`, MIT) in a signed-in suno.com tab of Orca's built-in browser and moves the newest `--limit N` clips (MP3, optional WAV, song info `.txt`, cover, existing stems) into a contest folder, reporting each file's SHA-256. Only the workspace feed is read by default, so liked songs by other creators are left out. The creative-media playbook points music made with Suno at it.
- Config key `cleanup` (merged one level deep like `schedule`; default `{"remote_assets": false, "purge": false}`, which keeps the old behavior). `cleanup.remote_assets: true` makes `ach clean` and the cleanup sweep upload the untracked submission files to the GitHub release `ach-submission` of the contest repository instead of copying them to `data/archive/<id>/`, when `origin` (as configured, before any `insteadOf` rewrite) is a github.com repository and `gh` is signed in. Asset names are ASCII (`<nn>-<first 12 hex of SHA-256>.<ext>`) and the asset `MANIFEST.json` maps each one to its folder-relative path. Files under `.private/`, personalized copies, the `CONTEST.md` working copy that carries the harness brief, and files of 2 GiB or more stay in the local archive. The folder goes only after the release reports every file with the same name, size and `sha256:` digest; otherwise `ach clean` keeps it with the problem `제출본을 원격에 보관하지 못해 폴더를 그대로 두었다: <이유>` and closes, moves and records nothing. The upload runs before the registry lock and each file is hashed again under it (`원격에 올린 뒤 파일이 바뀌었다`). Registry `extra.release` and the ledger entry's `release` hold `{repo, tag, url, files}`, the history note gains ` / 원격 보관: <url>(<n>개)`, the `ach clean` JSON outcome and the sweep's `cleanup.cleaned[]` items gain `release`, and `--dry-run` prints `제출본 <n>개를 GitHub 릴리스로: <owner/name> ach-submission` without network access.
- `cleanup.purge: true` deletes the folder instead of moving it to the trash, for `ach clean` and the sweep alike. `ach clean --purge` still forces deletion for one run.
- A contest session that moves its own contest (`ACH_SESSION` = `<id>`) to `followup_pending`, `closed`, `skipped`, or `duplicate` with `ach transition` closes its own terminal and workspace as the last step after the state is saved (Orca: workspace removed; tmux: window; headless: process). The folder stays. The session record keeps `runner` and `session_id` for `ach resume`, `handle` and `workspace_id` become `null`, and `closed_at` is set. The owed close is stored as `pending_close` first; a close that fails or is interrupted is finished by the sweep (`cleanup.recovered`), and the command prints `이 세션을 닫지 못했다(다음 정리 순회가 닫는다): …` to stderr and still exits 0.
- `ach clean <id> --note N | --note-file F`: the session's closing report for the main session, put in front of the history note of the clean. The main session reads it with `ach show <id>`; the board still shows no notes.
- `ach contract` lists the capabilities `remote_assets` and `self_close`.

### Changed
- The `claude` adapter links every folder under `skills/` that has a `SKILL.md` into `~/.claude/skills/` (new `runners::skill_names`), and `installed()` checks each link. omp already loads all of `skills/` through `omp plugin link`.
- `scripts/agy-polish.sh` defaults to `gemini-4-neon-high` instead of `gemini-4-hydrogen-high`, so ContestEditor and the humanize-korean step polish on Neon. Pass `--model` to use another model.
- omp model presets are removed: the config key `preset_by_level`, `--preset` on `ach launch`/`restart`/`resume`, `ach controller preset`, the per-run `.harness/omp-preset.yml` overlay, and the queue controller's `preset.json` and `preset`/`preset_non_video` keys in `queue.json`. Contest sessions take `model_by_level`, or omp's global `modelRoles` when a level has none, and the queue controller runs plain `ach launch <id>`. The config loader refuses `preset_by_level` as an unknown key.
- `ach clean <id>` also cleans `skipped` and `duplicate` contests. For those two states no ledger record is required and `followup_required` is ignored; every other condition (git repository with an upstream, clean tree, nothing unpushed, no unresolved submission attempt, session closed first) holds unchanged. The state problem now reads `상태가 <state>다(submitted·closed·skipped·duplicate만 정리한다)`.
- `ach clean --all` takes, for every cleanable state (`submitted`, `closed`, `skipped`, `duplicate`), only contests with something left to do: the folder still exists, or a clean stopped after the folder moved (the ledger entry has `folder_removed_at`, the registry not yet). A contest whose folder is already gone is no longer listed (before, each such contest was reported as a failure on every run); `ach clean <id>` for it still answers `폴더가 없다: …`.
- `ach clean --all` and the cleanup sweep of `ach tick` take a `skipped` or `duplicate` contest (the sweep: not `legacy-` ids) only after 7 days in that state and 7 days without a commit in its folder, because someone may still be working in a given-up contest's folder by hand; `ach clean <id>` does not wait. A contest whose work is not pushed is not removed and appears in `cleanup.refused` with the reason. The 30-minute grace still applies to `submitted`.
- The cleanup sweep follows `cleanup.purge` and `cleanup.remote_assets`; before, it never purged.
- The skill, the launch prompt, the scheduled-run prompt and the main-session prompt describe the new ending: commit and push, write the closing report to `.private/note.txt`, then `ach clean <id> --note-file .private/note.txt` (no follow-up) or `ach transition <id> followup_pending --note-file .private/note.txt` (follow-up) as the session's last command; a session told to stop runs `ach transition <id> skipped --note-file …` last. The main session no longer closes or cleans on behalf of a session that can do it itself, and the sweep only finishes what is left.

### Migration
- Run `ach install` again to link the new skill.
- Remove `preset_by_level` from `data/config.json` (`ach config unset preset_by_level`), delete `data/queue-master/preset.json` and the `preset`/`preset_non_video` keys of `queue.json`, and set a model per level with `ach config set model_by_level.<level> <model>` if you need one. Leftover `.harness/omp-preset.yml` files in contest folders are no longer read and can be deleted.
- Nothing in cleanup changes until you set `ach config set cleanup.remote_assets true` or `ach config set cleanup.purge true`, with two exceptions: `skipped` and `duplicate` folders whose work is pushed are removed by the sweep or `ach clean --all` once they have been in that state for 7 days without a commit (to the trash unless `cleanup.purge`), and a contest session that moves its own contest to `followup_pending`, `closed`, `skipped`, or `duplicate` is closed by that command, so it must commit, push and write every note before it.
- Restoring a contest cleaned with `cleanup.remote_assets`: `git clone <repo>`, `gh release download ach-submission -R <repo>`, then rename the files by `MANIFEST.json`; `.private/` and personalized copies come from `data/archive/<id>/`.

## 0.9.10 - 2026-12-01

### Added
- Required workflow evidence, checked apart from quality scores (`src/evidence.rs`). A gate may carry `required_evidence` (codes that need proof) and `writing_models` (`draft` and `edit`: the `provider/model` patterns allowed for each role); the readiness record carries the proof as `evidence`, a map from code to `[{path, sha256}]`. While a required code has no files, a file changed, or an execution code is not proven, `ach approval-status` reports `required_evidence_missing`, `required_evidence_changed`, or `required_execution_unverified` (`required_evidence_ambiguous` for an unreadable declaration) and neither a user approval nor a delegated one is recorded, whatever the latest final says and with or without `--score-ok`. Stored-record views (the board) show such a request as "제출 준비 중". `ach gate` refuses a malformed declaration. `ach contract` lists `workflow_evidence`.
- `python3 -B -m controllers.writing run|check`: one prose run by one exact model with evidence of the model that answered. Selectors of the provider `agy` run on the Antigravity CLI, all others on omp. The run has no tools, no retry on another model, no fallback and no context promotion; inputs travel in files or on stdin; the source file is never changed and the candidate is never adopted by the tool. It passes only when the runner's own events name the requested model, hold exactly one completed answer and no tool call. A run id is never run twice, a timeout is `execution_unknown`, and provider blocks are reported as `pricing_required` or `insufficient_credits` without trying anything else. `check` rereads the events and hashes and prints the file list for `evidence.draft_execution` or `evidence.editor_execution`; the core accepts those codes only for complete runs of this contest and work revision by a model the gate allows, and reads the events again itself.
- On omp, `--no-tools` leaves the tools of configured MCP servers in the request (several hundred thousand tokens on a machine with a few servers, and callable). The writing run loads a small extension that offers the model no tool and refuses any call, and a short system instruction of its own.
- `python3 -B -m controllers.archive prepare|publish|verify|abandon|enqueue`: selective archive sync. Only the selected contests (in progress, never submitted) and the files listed with their hash and a privacy-review mark are written to an existing archive repository; every other tree, index row (rows without an id and unknown fields included) and the README text stay as they are. Hidden, private and build folders, signature, identity and form file names, symlinks, non-text files, large files and content shaped like personal data or secrets refuse the whole selection. The candidate is a direct child of the observed remote commit, built in a clone of one commit without file contents; the push carries a lease on that commit and is made once. A lost reply is followed by `verify`, never by another push: `verified`, `superseded`, `not_published`, or `unknown`, and an unknown run holds back later runs for the same contests until it is verified or abandoned. Identical content yields `unchanged` instead of a commit.
- Optional archive notes: with `{"enabled": true}` in `data/archive-sync/config.json`, the queue controller records a pending note after each successful launch (`archive_sync_followup`); `enqueue` does the same for a direct assignment or a checkpoint. A failed note never fails or repeats the launch.

### Changed
- The `JUDGE.md` template has a "글 실행 기록" section, ContestGate may declare `writing_models` and `required_evidence` when the operator defined them, and the skill and launch prompt tell sessions how to produce and attach the evidence. Contests whose gate has neither field behave as before, and `scripts/agy-polish.sh` is unchanged (its in-place edits leave no execution evidence).

### Migration
- None. Existing gates and readiness records carry neither field and are not rewritten. The evidence is local-record consistency, not an attestation by the model provider.

## 0.9.9 - 2026-11-25

Built on 0.9.7. It does not contain 0.9.8 (required writing-model evidence, selective archive sync), which is not released yet and will be renumbered when it lands.

### Fixed
- A contest whose criteria were filled in as an assumption (`ach gate-criteria --assumed-criteria`) could not get its independent final evaluation after the submitted files were corrected past the last improvement `final`. The required Korean polish changed one PDF after the fifth and last `final` (`final_rounds` 5), so `ach evaluation prepare` refused with `final_artifact_changed`, and the only ways out were a sixth plain `final`, re-scoring, or restoring the uncorrected file.

### Changed
- `ach evaluation prepare` for such a contest also accepts a request whose only approval reason is `final_artifact_changed`, when every readiness file was reviewed by the latest `final` (same path, now at the hash the readiness record holds) and every other file that `final` reviewed is unchanged. Any other reason (blockers, a question for the user, a stale or changed readiness file, a `final` that is not `ready` or of an older revision, stale rules, a state other than `awaiting_approval`), a request file that `final` never reviewed, or another reviewed file that changed still refuses the packet. The packet alone approves nothing: until the `final` bound to its assessment is recorded the request keeps `final_artifact_changed` and `independent_final_missing`, a file changed after the packet makes `ach evaluation record` refuse with `source_changed`, and a failed assessment bound as the `final` keeps `final_not_ready`.
- On such a contest, a `final` bound to an independent assessment (`independent_assessment`) is not a scoring-and-revision round and its file contents are not marked as seen. Contests with official criteria count as before.

### Migration
- None. Existing records are read under the new rule; no record is rewritten.

## 0.9.7 - 2026-11-25

### Fixed
- A `ready` final below the target stayed blocked after the improvement loop had run its full budget, because only `final` records of the current work revision were counted. A contest scored at `draft` once and at `final` four times, each on new files, with `final_rounds` 5 read "final 4/5회" and could only move on with `--score-ok`, which then reserved the approval for the user and stopped the delegated handoff.

### Changed
- The score gate counts scoring-and-revision rounds (`final_below_target`, message `채점·개선 n/m회`): up to the latest `final`, every `draft` or `final` record whose reviewed `artifacts` hold at least one file content (SHA-256) that no earlier `draft` or `final` reviewed. Re-scoring the same files, a renamed or re-listed copy, going back to content scored before, `plan` scores, records without reviewed files and a new work revision add no round; a new work revision resets none either. The latest `final` must still be of the current work revision, `ready`, with unchanged files, and the limit is still the `final_rounds` stamped on it.
- A `--score-ok` marker on the move into `awaiting_approval` reserves the approval for the user only while the scores alone would not pass the gate. Once they do (a later `ready` final, the round budget used), the marker grants nothing and no longer shows the request as the user's or adds `score_override_requires_user`; the delegated approval checks run unchanged. The board reads this from stored records without hashing files; `ach handoff` checks the files.

### Migration
- None. Existing records are counted under the new rule on the next read; no record is rewritten.

## 0.9.6 - 2026-11-24

### Fixed
- `ach clean` and `ach session-close` kept failing for contests that were already submitted. Orca opens an empty shell (`Terminal 1`) by itself in the workspace the harness creates, and the harness never removes a workspace that still holds an unrecorded terminal. Now, only in an Orca folder workspace the harness created for that contest (comment `harness <id>`), a shell that is connected, carries Orca's default title (`Terminal <n>`), is no agent, has printed nothing but the same prompt line in its whole retained output and has an empty composer is closed. A shell with a typed command or any output, a named tab, or a shell in another workspace still stops the cleanup, as before.
- The brief the harness puts on top of `CONTEST.md` counted as an uncommitted change and blocked the cleanup. When the working `CONTEST.md` is the committed text with a block prepended, and that block (without a trailing `---` separator) appears verbatim in the folder's `.private/controller-brief.md`, it no longer blocks; the working copy is archived as `data/archive/<id>/CONTEST.md`. An edit to the committed text, text that is not in the brief, or any other changed file still blocks.
- A contest cleaned from inside its own session saves its records and closes the session last; when that close failed or was interrupted, the session record was already gone and the leftover terminal and workspace could not be found again. The owed close is now stored as `pending_close` and removed once a close is confirmed.
- A clean interrupted after the folder moved to the trash and before the registry was saved stayed blocked forever ("폴더가 없다"). The next `ach clean` moves nothing again and only finishes the registry record, with the time from the ledger.

### Added
- A cleanup sweep in `ach tick` (JSON `cleanup {recovered, cleaned, sessions_closed, refused}`; also with `new_work_frozen`, never inside a contest session): it finishes `pending_close` closes, cleans `submitted` contests whose receipt is confirmed (a `confirmed` attempt without review, no unresolved attempt) with `followup_required: false` after 30 minutes, with every check of `ach clean` (no `--force`, no `--purge`), and closes only the session of the other finished contests (`followup_pending` and the rest) after 10 minutes. It only does what is still unfinished, so after a restart it resumes where it stopped.
- `finished_cleanup` in the `capabilities` of `ach contract`.

### Migration
- None. Contests blocked today are cleaned by the next `ach tick` or `ach clean <id>` under the rules above.

## 0.9.5 - 2026-11-24

### Added
- `ach gate-criteria … --assumed-criteria` fills the empty gate criteria of a contest whose notice publishes no criteria or weights with the score loop's `[가정]` equal-weight criteria, so the work can get an internal independent evaluation. Until now only structured rows of the accepted official rules counted, so `ach evaluation prepare` always refused such a contest and it could never get the independent final assessment a delegated approval needs (`independent_final_missing`). Official rules are not invented: the accepted rule version must have at least one `criteria` rule and none of them may hold a structured row (the notice's silence on criteria must itself be an accepted rule with its source location); one official row refuses the option. The new rows are the rows every recorded score already used, every row carries points, and rows of one stage carry equal points. The request must be ready to approve but for its independent evaluation (`awaiting_approval`, a current readiness record whose files hash as recorded, a current `ready` final that reviewed them). The corrected file adds `"[가정] 배점 미공개, 균등 배분"` as the last line of `reasons` besides the criteria. Not together with `--criteria-key`.
- The result and the `extra.gate_amendments` record carry `basis` (`official_rules` or `assumed_equal_weights`). For assumed criteria `evidence.rules` cites every accepted `criteria` rule with its value, and the same-state history marker says the criteria are an assumption.

### Changed
- A contest whose criteria were filled as an assumption gets one independent evaluation per work revision. `ach evaluation prepare` makes only an `independent_final` packet, one per revision, checks the request again when it does (readiness file hashes, a `ready` final that reviewed them), and the candidate's sources must be exactly the readiness files (paths and SHA-256). `ach evaluation record` takes one assessment of that packet (the same record from the same `run_id` is a `duplicate`). Contests with official criteria are unchanged.

### Migration
- None. Entries change only when the command is run for them.

## 0.9.4 - 2026-11-24

### Fixed
- The same submission was handed off twice. A request token changes whenever a readiness record or a score is added, and 0.9.2 and 0.9.3 took every new token for a new request: a contest handed off on one event (a final score, say) was approved and handed off again when its session recorded the same files and destination once more. The handoff journal now keeps a hash of what the request submits (work revision, file paths and SHA-256, destination, opening time, the readiness fields, rule baseline). A new token whose content was already handed off only gets its approval recorded again (`reapproved`, with `continues` naming the earlier token); no second message is sent. If the earlier message's outcome is unknown, the approval is recorded and the handoff stays `handoff_unknown`. Changed files, a changed destination, or a new work revision are a new request and are handed off again. Journals written before 0.9.4 carry no hash; theirs is taken from the readiness record their token names. The message now asks the session to check `submit_approval_valid` rather than one exact token, so a token that changes after the message still leads to the submission.

### Added
- `submission_opens_at` in the readiness record (optional, `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM+09:00`): when the official submission window opens, for a request that is ready before it. Until then the handoff approves and sends nothing (`waiting`, `submission_not_open`) and the request is not shown as waiting for the user. `ach tick` now runs the handoff for every contest in `awaiting_approval` (also with `new_work_frozen`, never inside a contest session), so the scheduled run picks the request up once the window has opened; `ach handoff` and the approve controller do the same.
- `display {state, label, opens_at?}` in every handoff result and, under `handoff`, in `ach approval-status`: `승인됨`, `자동 승인 대기`, `제출 중`, `이미 발송/접수 확인 중`, `접수 기간 전(개시 …)`, `필수 정보 부족`, `제출 준비 중`, `마감 경과`, `인계 확인 필요`, and `사용자 승인 대기` only when `user_approval_request` is true. The hook's stderr line carries the label.
- `BOARD.md` lists `awaiting_approval` contests under "제출 단계(승인·접수)" with a submission status column, and the attention section shows that status next to the state. `runtime` summaries carry `handoff` and new next actions for `awaiting_approval`: `await_delegated_approval`, `wait_submission_window`, `finish_submission_request`, `submission_in_progress`, `inspect_handoff`, `deadline_passed`.

### Changed
- A contest in `awaiting_approval` used to be listed as needing the user's approval (`user_submit_approval`, "사용자 확인 필요") whenever it had no valid approval. It is now listed that way only when the request is the user's to approve: the delegation is off or does not cover it, or the score gate was passed with `--score-ok`, and nothing else is missing. Waiting for the window, for an automatic approval, or for a submission in progress no longer asks for the user.
- The board section "제출 승인 대기" is now "제출 단계(승인·접수)". The `/contest` command of the omp extension shows the same section with the status label.
- The approve controller logs `reapproved` and `would_reapprove`, and its `approval_blocked` alert status carries `display:<state>`.
- The handoff message tells the session not to ask the user for approval again, not to record the same files again, and to record `submission_opens_at` when the window is not open yet.

### Migration
- None for data. Sessions that wrote "접수 개시 전" into `blockers` keep waiting as before (`필수 정보 부족`) until they record the opening time in `submission_opens_at` instead.

## 0.9.3 - 2026-11-24

### Added
- `ach gate-criteria … [--criteria-key K]` fills the gate criteria of one official division or track. When the accepted official rules give separate criteria per division (one `criteria` rule per division, each with its own `key`), the command compared the corrected rows with the rows of all divisions together, so the criteria of the one division an entry competes in were always refused and the entry could not get an independent evaluation packet. With `--criteria-key K` the rows are compared with one rule: exactly one accepted `criteria` rule has the key `K` (letters, digits, `.`, `_`, `-`, at most 100 characters), every element of that rule is a structured row, and the corrected rows are that rule's rows, all of them and no others (same count, stage, name, and weight). Part of a division, rows of several divisions together, a row no rule has, a key that names no rule or more than one, and a rule with an unstructured element are refused. Every other condition of the command applies unchanged (outside contest sessions, no submission record or unresolved attempt, the reviewed work revision and request token, a gate that differs only in `criteria`, snapshots that still hash as captured, recorded scores with the same rows, no submit approval in this approval wait, no evaluation record, a matching folder copy).
- The result and the `extra.gate_amendments` record carry `criteria_key` (`null` without the option) and cite only the selected rule in `evidence.rules`; the history marker names the key. The rules of the other divisions are neither removed nor changed.

### Changed
- Without `--criteria-key` the comparison is as before (the rows of all accepted `criteria` rules as one list). When that refuses rows and several keyed `criteria` rules were compared, the reason now lists the keys that can be selected.

### Migration
- None. Entries change only when the command is run for them.

## 0.9.2 - 2026-11-24

### Added
- Delegated handoff (`ach handoff [<id>] [--dry-run] [--resend-request TOKEN]`, `src/handoff.rs`). With the standing delegation (`delegation`) on, the CLI approves a request the moment it becomes eligible in `awaiting_approval` and tells the recorded contest session, with no further prompt from a person. It runs once for the entry right after a successful `ach transition … awaiting_approval`, `ach readiness --file`, `ach score --file`, and `ach rules review` or `acknowledge`, so the order of the state move and the readiness record does not matter; the main session and the approve controller run it with `ach handoff`. The approval is the existing delegated one: `approval-status` must be `eligible`, and the write rechecks the delegation scope, the persona guard, the delegated evidence, the core conditions, and the request token under the registry lock. The session is told with `orca orchestration send --type handoff`; nothing is typed into a terminal.
- What stops it, each as a stable code in `{status, reasons}`: the delegation off or not covering the contest (pending handoffs stop too); any submission record, any `intent`/`dispatching`/`unknown`/`confirmed` attempt, or any attempt of the current work revision; a valid approval recorded elsewhere; a deadline that has passed; a session that is not a live, connected omp terminal of the recorded Orca workspace.
- A journal per request, `data/handoff/<id>--<request_token>.json` (`claimed → approved → sending → sent | send_failed | unknown`), written before each next step under one lock. A request already `sent` is never sent again; a run interrupted while sending is read back as `unknown` and is not resent automatically (`--resend-request <token>` after the controller confirmed the session got nothing); a refusal reported by Orca is retried by later runs up to three times; an approval recorded before an interruption is not recorded again.
- `user_approval_request` in the result tells a request that needs the user's own approval (delegation off or out of scope, or a `--score-ok` override, with every human-approval condition met) from one that waits on a reason. The approve controller records them as different alerts (`user_approval_request`, `approval_blocked`), and `handoff_attention` when the approval or the message itself went wrong.
- `ach contract` lists the capability `delegated_handoff`.

### Changed
- `ach controller approve` no longer approves and notifies by itself: it runs `ach handoff <id> --trigger controller` for each waiting contest. It used to type the notice into the session's terminal (`orca terminal send`); that is gone. Event names `approved` and `would_approve` became `handed_off`, `would_approve_and_hand_off`, and `would_hand_off`.
- The approval policy functions moved from the binary into `src/approval.rs` so that `ach approval-status`, `ach approve --delegated`, and the handoff decide through the same code. Behavior of the two commands is unchanged.

### Migration
- None for data. With `delegation.enabled: true`, contest sessions on this version get approved and notified as soon as they finish; turn it off (`ach config set delegation.enabled false`) to keep approving by hand. The approve controller needs this CLI version (`ach handoff`).

## 0.9.1 - 2026-11-24

### Added
- `ach gate-criteria <id> --file <corrected gate.json> --expected-revision N [--expected-request TOKEN] [--dry-run]` fills in the judging criteria that a recorded gate left empty, for a contest already in progress (`running`, `plan_review`, `awaiting_approval`). A gate recorded with `criteria: []` cannot be recorded again after routing, and `ach evaluation prepare` refuses such an entry, so it could never get the independent final assessment a delegated approval needs. The file is the recorded gate with only `criteria` filled in. The command writes only when every condition holds: it runs outside contest sessions; the entry has no submission record and no unresolved submission attempt; the work revision and request token equal the ones given; the recorded criteria are empty and the file differs from the recorded gate in no other field; the rows equal the structured `{stage?, name, weight?}` rows of the accepted rules' `criteria` category, whose snapshots still hash as captured; every recorded score used the same rows; no submit approval was recorded in this approval wait; and no evaluation packet or assessment exists. It updates `gate.criteria`, the folder copy `.harness/gate.json`, appends the change to `extra.gate_amendments` (before, after, evidence, file hash, revision, request token), and adds a same-state history marker. State, work revision, request token, scores and the readiness record stay as they were. `--dry-run` runs the same checks and writes nothing.

### Migration
- None. Entries change only when the command is run for them. The contest session commits the updated `.harness/gate.json`.

## 0.9.0 - 2026-11-13

### Changed
- The score loop is bounded. Over 421 Judge runs in 26 contests, re-scoring the same packet moved the total by a median of 9 points (max 11.5), and the new-best gain per run was +3.9 at run 2, +1.7 at run 3, +2.6 at run 4, and at most 0.7 on average from run 5. Because the submission gate demanded `total >= target` on the latest `final`, sessions re-scored until a lucky sample passed (one contest took 41 draft/final runs and ended oscillating between 85.5 and 92). Plan scoring called a fresh Judge per candidate, made up 40% of all runs, and compared candidates across that noise.
- The ContestJudge verdict is findings-based: `reject` for a failed gated check other than persona traces or a rule or eligibility violation, `revise` for persona traces or any remaining CRITICAL/HIGH finding (including the Korean polish record HIGH), `ready` otherwise. A total below the target alone no longer makes the verdict `revise`. Independent-mode candidates follow the same rule.
- New config key `final_rounds` (integer, at least 1, default 3). `ach score --stage final` stamps the value in force on the record as `final_rounds` (a `final_rounds` key in the Judge output is ignored). The score gate (`ach transition … awaiting_approval`, `ach approval-status`, readiness and approval checks) still requires the latest `final` of the current work revision to be `ready` with matching artifact hashes; `final_below_target` is now reported only while the current work revision has fewer `final` records than the `final_rounds` stamped on the latest final, and the message shows the count (`최근 final 86/90 목표 미달(이번 작업 판 final 2/3회)`). Once that many finals exist, a `ready` final below the target passes. Recording a score is never refused because of the limit.
- Session loop rules (skill score loop, CONTRACT section 15, ContestHQ, level prompts, templates, playbooks): `draft` is scored once per checkpoint and a checkpoint is not re-scored to confirm fixes. `final` has a budget of `final_rounds` runs per work revision; after each run fix CRITICAL/HIGH first, and stop when the latest final is `ready` and reaches the target or the budget is used. Unchanged files are never re-scored for a higher number. If the budget is used and the verdict is still `revise` or `reject`, the session reports the remaining CRITICAL/HIGH findings and uses `--score-ok` with your approval. Level 1: one Judge run, plus one more after fixes when it says `revise`.
- Plan scoring runs one fresh ContestJudge per round on every candidate of that round (at most 3 rounds). The Judge scores each candidate separately against the same basis and rubric and lists them all in the new optional field `plan_candidates[{candidate, total, scores, plan_changes}]`; the top-level fields describe the highest-scoring candidate, so `ach score --stage plan` records the output unchanged. The session writes every candidate's total into the `RUBRIC.md` trend table under the same round number. Rounds stop early when the chosen candidate's predicted total reaches the target or the remaining `plan_changes` are below the noise.
- New config key `main_model` (string or `null`, default `null`): the model the main interface session (`ach chat`) opens with. Contest sessions and scheduled runs never use it.
- ContestEditor also removes AI-writing tells (repeated sentence patterns and endings, stock connectives and translationese, mechanical triplets and parallelism, paragraph-closing summaries, unsupported intensifiers) using the `humanize-korean` taxonomy, rewriting whole sentences so the text reads as human-written while content, numbers and claims stay unchanged.
- The Gemini polishing calls run through the Antigravity CLI instead of the session runner. New `scripts/agy-polish.sh` runs one step on `agy` (default model `gemini-4-hydrogen-high`) from an instruction file the caller writes, lets agy read and write files but not run commands, reports the SHA-256 change of the expected files, and retries a failed call only while none of them changed. ContestEditor writes the instruction file, runs the script, then reviews the diff against a copy of the original and reverts any change that breaks the preservation rules (it gains the `write` tool for `.private/editor/`). The humanize-korean role calls (diagnostician, monolith, finalizer) run through the same script instead of runner subagents. A failed call is reported, never replaced by another model.
- The window `max_running` (default 6) is now the only limit on starting a contest session (`launch`, `restart`, `resume`, `recover`, `tick`, running → after a revision request). Memory budget, memory pressure and a throttled token window no longer refuse a session; `ach capacity` reports them in the new `warnings` list and still uses them for `recommended_workers` and the scheduled run's gate count. `slots_by_level` stays and shows the same free count for every level. The config keys `max_running_by_level` and `ram_gb_by_level` are removed.

### Fixed
- `ach launch` and `ach restart` reused the workspace id recorded in the registry even after the backend had forgotten it (removed by hand or by a cleanup), so every retry failed with Orca's `selector_not_found`. A recorded Orca workspace that `orca worktree show` no longer knows is now dropped and a new one is created.

### Migration
- No registry migration. Existing score records stay valid; a `final` record without `final_rounds` counts as 3.
- Running sessions pick up the new rules when they re-read the skill.
- There is no setting that restores the unbounded loop. To allow more final runs, raise the budget with `ach config set final_rounds <n>`; a changed value applies from the next recorded `final`.
- Remove `max_running_by_level` and `ram_gb_by_level` from `data/config.json` (`ach config unset max_running_by_level`, `ach config unset ram_gb_by_level`); the config loader now refuses them as unknown keys. Set the window with `ach config set max_running <n>`.

## 0.8.5 - 2026-11-12

### Fixed
- `ach score` refused every score for a gate with a pass/fail screening step published as weight 0 (e.g. a first-round topic screen): the Judge could neither list it (weights must be above 0) nor omit it (every gate criterion had to be scored). Weight-0 gate criteria are now treated as unscored screens and are not required.

## 0.8.4 - 2026-11-07

### Changed
- ContestEditor polishing and the Korean prose polish (`humanize-korean`) now run once, right before submission: on the submission candidate after improvement scoring has settled its content, in the order ContestEditor → polish → page review → final score. They no longer run after the first draft or during improvement loops (skill score loop steps 3–5, level prompts, ContestHQ, ContestEditor, playbooks, CONTRACT).
- ContestJudge checks the polish record only on a `final` the caller marks as the polished submission candidate; `draft` and improvement-loop `final` scores no longer get a HIGH finding for a missing record.

## 0.8.3 - 2026-11-03

### Fixed
- `ach clean` run from inside the contest's own session (`ACH_SESSION` equal to its id) closed that session first, which stopped the command before the folder was moved and the registry was updated. It now archives, trashes the folder, and saves the ledger and registry first, and closes its own session (and workspace) as the very last step. Another unrecorded live terminal in the workspace still blocks the clean.
- A clean rerun after an interrupted one failed on files already archived (read-only rule snapshots). Archived files with the same bytes are now skipped; different bytes are never overwritten and block the clean.

## 0.8.2 - 2026-10-27

### Changed
- The contest basis is documented once, when the contest starts. `RUBRIC.md` gains a first section `## 0. 채점 근거`: organizer (주최), host (주관), purpose (개최 목적) and judging criteria (심사기준), each as written in the notice with its location, plus a short summary of what the organizer would pick as a winner. ContestHQ writes it right after reading the notice (level 3-5); a level 2 session writes it before research.
- Every plan-scoring Judge run uses that section as the shared yardstick. It checks the section against the notice and, where they differ, scores against the notice and reports the difference.
- `ach score --stage plan` refuses until the section exists with all four rows filled (content and notice location, no template placeholders), and stores the section's `{path, sha256}` as `basis.document`.

### Migration
- Running contests without the section must add it to `RUBRIC.md` before their next plan score. Plan scores recorded earlier are unchanged.

## 0.8.1 - 2026-10-27

### Changed
- Plan scoring is tied to the contest at hand. Every `ContestJudge` plan call is a new run told to score against this contest's organizer and host, its stated purpose, and its judging criteria. The Judge reports them as `basis {organizer, purpose, criteria_source}` with notice locations, and each criterion rationale is written against them.
- `ach score --stage plan` refuses a score without the three `basis` fields or without `evaluator {id, model, run_id}`, and refuses a `run_id` already recorded for the contest, so a plan cannot be re-scored by reusing an earlier Judge run. Both objects are stored with the score.

### Migration
- Plan scores recorded before 0.8.1 stay valid. New plan scores from running sessions need `basis` and `evaluator`; the refusal message names the missing field.

## 0.8.0 - 2026-10-27

### Added
- Runtime checkpoints with verified artifacts, observational `ach reconcile [--apply]`, and conservative `ach recover` from the latest checkpoint. Unknown runtime is never treated as missing, ambiguous terminals are never adopted, and routed work is never started by recovery.
- Official source snapshots (`ach rules capture|review|acknowledge|status`) with semantic, category-based invalidation of gate, plan, final and submission evidence; byte-only changes stay pending until reviewed.
- Blinded independent evaluation packets and measured reporting (`ach evaluation prepare|record|report|outcome|calibration`), kept separate from improvement scoring, with no invented probabilities.
- Durable submission transactions (`ach submission intent|start|unknown|resolve|status`) bound to the approved destination and artifacts, plus receipt confirmation through `ach submit <id> --attempt A --file proof.json`. An unknown external result blocks retries until proven.
- Managed controllers under `controllers/` (`ach controller approve|queue|briefs|preset`) with contract checks, lifetime locks, durable alert deduplication, and the `new_work_frozen` setting.
- Board columns for runtime, next action, blockers, evidence time, and a user-attention section, built from stored data without probing backends.

### Changed
- Delegated approval additionally requires tracked official rules and, for scored non-video work, a verified independent final assessment. Known pending or invalidating rule changes block every approval path, including `--score-ok`.
- `ach submit` no longer accepts direct receipt flags; `ach transition … submitted` remains refused. Transitions are blocked while a dispatched submission is unresolved.

### Fixed
- Restore managed controller preset-name validation so queued launches and explicit preset switches do not fail with a missing validator.
- Resolve alerts for removed contests even when they were raised earlier in the current cycle.
- Orca sessions are judged by `terminal show` `connected`, so a closed terminal (whose history Orca keeps) no longer blocks `restart`/`session-close`; disconnected terminals are not counted as live.
- omp restores no longer pass a prompt (`omp --restore` refuses one) and name the preset's default model explicitly, so a restored session switches to the new preset. `restart` reports that the message was not delivered; `recover` also writes the checkpoint turn to `.harness/recovery-<seq>.md`.
- `.gitignore` now keeps everything under `data/` local except the committed examples (controller state, rule snapshots and briefs included).
- Update `rustls-webpki` to 0.103.16 and `webpki-roots` to 1.0.11 (RUSTSEC-2026-0382, RUSTSEC-2026-0381: distrusted intermediates could be accepted).

### Migration
- Build from source with `scripts/install.sh --from-source`. Old controller scripts under `data/` moved to `controllers/` (`ach controller …`); restart the local controller on the new CLI.
- Existing contests gain no rules evidence, independent evaluations or submission transactions automatically; delegated approvals stay blocked until those records exist.

## 0.7.0 - 2026-10-25

### Changed
- Submission readiness is now structured (`ach readiness`): explicit blockers, questions, follow-up work and verified artifact SHA-256 values. `ach approval-status` is the single approval-validity/eligibility API used by the local controller; prose is never treated as readiness.
- Final scores and submission approvals are bound to the current work revision and artifact manifest. Revisions, new scores (including reject), changed files and new readiness requests invalidate old approvals. Score totals, positive weights, duplicate criteria and published gate criteria are validated.
- Scoped, revocable submission delegation is explicit configuration and defaults off. `approve --delegated --expected-request` rechecks the request under the registry lock; contest sessions cannot grant delegation or approve their own work. Personalization uses separately reviewed final copies linked to preserved originals.
- `ach restart` retains the runner environment, arguments and saved conversation; `ach resume` checks capacity and opens a session before marking follow-up work running. `ach session-close` compares state/history under lock and retains failed closes for retry. Direct transitions to `submitted`, and from submitted/follow-up to `running`, are refused.
- Stale Orca handles are not proof that a workspace is empty: restart and cleanup inspect its complete current terminal inventory and refuse to replace or remove unowned live terminals, including shells whose activity cannot be verified.
- Korean prose polishing is performed by the calling session. Editor and Judge consume the recorded preservation checks and hashes; missing polishing evidence is a HIGH/revise finding, not a contradictory failed hard gate. Brief refresh replaces only managed sections, detects manual edits and preserves explicitly adopted legacy sections in a backup.
- Paginated report, proposal, paper, and application deliverables require direct visual inspection of every rendered page. Metadata, style values, extracted text, OCR, and successful image generation do not replace page-by-page inspection.
- Authoring playbooks, launch/HQ instructions, ContestEditor, ContestJudge, and submission templates require file hashes and page-specific evidence; edits, signing, saving, or conversion invalidate the previous visual review. ContestJudge rejects incomplete final-page inspection. This is an agent-review requirement, not image analysis performed by `ach`.
- Submitted contests waiting for a future round can use `followup_pending`: release the session slot without deleting the folder or changing submission receipts. Unsubmitted entries cannot enter it; actual follow-up work resumes through `ach resume`.

### Migration
- Build/install from this checkout with `scripts/install.sh --from-source`. Historical scores, receipts and approvals remain readable, but old unbound approvals/final scores cannot authorize new submissions. Re-review current artifacts, record a current final and structured readiness, then obtain a new approval; never bulk-promote legacy notes to ready.
- Record the user's existing delegation through `ach config` only after confirming its scope. Restart the local controller on the new CLI, and refresh existing controller briefs with a dry run before explicitly adopting legacy sections. No migration command submits contests or closes their sessions.

## 0.6.0 - 2026-10-16

You talk to the main session; the agents call the harness core, now named `ach`, which is no longer installed on your `PATH`.

### Changed
- **The binary is `ach`** (was `harness`). Release assets are `ach-<version>-<target>.tar.gz`. `scripts/install.sh` installs `bin/ach` in the clone and links nothing onto your `PATH`; it removes the `~/.local/bin/harness` link and `bin/harness` that earlier versions installed.
- **Environment variables:** `HARNESS_HOME` is now `ACH_HOME`, `HARNESS_SESSION` is `ACH_SESSION`, and the omp extension's `HARNESS_BIN` is `ACH_BIN`.
- **How agents find `ach`:** every session the harness starts (contest sessions, the main session `bin/ach chat`, scheduled runs) runs with the clone's `bin/` first on its `PATH`. The omp extension adds it to the omp sessions that load it, the Orca automation's prompt names the binary's path, and the skill tells any other session to call `<clone>/bin/ach`.
- **Scheduled jobs:** `ach schedule status` and `ach doctor` report jobs written by 0.5 or earlier (they run `harness` with `HARNESS_HOME`) and an Orca automation with an older prompt as not in sync. `ach schedule install` rewrites them, and now also updates the prompt of an existing Orca automation.
- **Documentation:** the README is agent-first: install, ask your agent to read `INIT.md`, open the main session with `bin/ach chat`, and talk to it. The CLI reference, configuration, sources, scheduling, routing, ledger, cleanup, profile, local rules, and project layout moved to `docs/reference.md` and `docs/reference_ko.md`. Figures are redrawn around the main session and `ach`.

### Migration
Run `git pull && scripts/install.sh`, then `bin/ach schedule install` once so the scheduled run calls `ach`. Contest sessions started by 0.5 still call `harness`, which is gone: launch them again, or tell their agent to use `<clone>/bin/ach`. Registry, ledger, and config files are unchanged.

## 0.5.2 - 2026-10-15

### Fixed
- `harness init` narrows an existing `data/` to 0700. A clone already has `data/` (it holds the committed examples) with the umask's mode, so other users could list it; with umask 002, as on Ubuntu, it was group-writable. The JSON report has a new `tightened` list.

## 0.5.1 - 2026-10-15

### Changed
- The Korean documentation moved to its own files: `README_ko.md`, `CONTRIBUTING_ko.md`, `SECURITY_ko.md`, `CHANGELOG_ko.md`. The English files no longer carry a Korean section.

### Fixed
- `harness doctor` no longer warns about the binary's commit when the checkout moved past it with documentation-only commits, so a fresh clone of `main` installed from the latest release passes the version check.

## 0.5.0 - 2026-10-15

A second runner adapter: Claude Code, written by Claude Code itself from `CONTRIBUTING.md`.

### Added
- `claude` runner adapter for Claude Code, written by Claude Code from `CONTRIBUTING.md`: converts the agents into subagent files under `~/.claude/agents/contest-harness/`, links the skill into `~/.claude/skills/`, applies `agent_models` through the `model` field of those files, passes the instructions as an `@<path>` mention (as text when the path has whitespace), and defaults `runner_args.claude` to `--permission-mode auto`. A scheduled run (`harness autorun`) on Claude Code 2.1.296 collected a contest and recorded the gate decision through the `ContestGate` subagent. Interactive contest sessions, `harness chat`, per-agent models, and Orca automations have not run on it.
- `Spec.prompt` for runner adapters: the instructions in memory, which `runners::prompt_text` returns before it reads `prompt_file`.

### Changed
- `INIT.md` asks which runner to use and covers model choices on Claude Code.

### Fixed
- `harness launch --dry-run` works with adapters that pass the instructions as text. It built the command from a file the dry run never writes; it now passes the text in `Spec.prompt`.

## 0.4.0 - 2026-10-15

Agent-driven setup: point your agent at `INIT.md` and it sets the harness up with you.

### Added
- `INIT.md`: the setup procedure an agent follows: install, scaffold, one batch of questions with recommended defaults, apply them through the CLI, the user profile, model choices, install, schedule, doctor. omp: `/contest-init`.
- `harness init`: creates `data/`, `data/config.json` and `data/profile.md` from the examples (private permissions), keeps existing files, and runs the doctor.
- `harness config path|get|set|unset`: dotted keys, values read as JSON when they parse, the whole config validated before anything is written.
- `agent_models` and `harness agents`: a model per harness agent. `harness install` applies the choices to the runner (omp: `task.agentModelOverrides`, touching only the harness agents); `harness doctor` checks names and drift.
- Runner adapter methods `apply_agent_models` and `agent_models`.

### Changed
- The main session starts with `harness doctor` and runs the `INIT.md` procedure when the checkout is not set up.
- The profile can be filled by dictating it to the setup agent (`INIT.md` step 4). Writing the personal-details section yourself stays the recommendation, because dictated values pass through the model provider and the session transcript.

## 0.3.0 - 2026-10-15

Production hardening: installs and runs on a new machine, survives failures halfway through, and keeps unattended agents inside the user's approvals.

### Added
- Prebuilt binaries for macOS (arm64, x86_64) and Linux (x86_64, arm64, static musl) on GitHub Releases, with `SHA256SUMS`. `scripts/install.sh` installs the one matching the checkout's version (or builds from source) and links it into `~/.local/bin`.
- `harness doctor`: checks the checkout, binary/checkout version drift, config, data files, git identity, gh login, runner and workspace, profile, memory probe and the scheduled run, each with the fix.
- `harness approve <id>`: the user's approval, required by `harness submit` and `harness profile show --for <id>`, and the only way out of a Level 5 `plan_review`. Contest sessions run with `HARNESS_SESSION=<id>` and cannot approve themselves.
- `harness add --from-file`, `dedupe-check --id` without a title, `--note-file` / `--receipt-file`: agents pass fetched text through files, never on a shell command line.
- `cron` scheduler (macOS and Linux) next to Orca automations and launchd.
- Linux support: memory from `/proc/meminfo`, pressure from PSI, XDG trash.
- `harness --version` includes the git commit.
- `SECURITY.md` with the threat model; private vulnerability reporting. `scripts/check.sh` and `scripts/release.sh`. An end-to-end test of the whole lifecycle.

### Changed
- Config: unknown keys are rejected and values are validated when loaded; errors name the file.
- `route` checks gh, git identity and the workspace before writing anything, can be re-run after any failure, refuses an existing public or foreign repository, disables GitHub Actions on new repositories, and leaves the contest folder clean in git.
- `route`, `launch` and `tick` do network work outside the registry lock; a failed route leaves the entry untouched; launches are serialised so limits hold.
- `clean` fetches before locking, keeps the records of entries that succeeded when another fails, rejects archive paths that leave the folder, and uses the XDG trash on Linux.
- Collection keeps a listing whose detail page fails (with a note) instead of dropping the whole source, never merges two listings of the same site by title, treats titles that differ by a number as different contests, and retries transient HTTP errors.
- Ledger: manual records with similar titles no longer overwrite each other; a new edition of a submitted contest is no longer a duplicate.
- Registry and ledger files carry a format version, keep unknown fields, and are written 0600 with a directory fsync; `data/` is created 0700.
- External commands run with timeouts. Headless sessions are closed by process group only, never by a reused pid.
- launchd jobs are labelled per checkout. Release builds unwind on panic instead of aborting.
- YAML parsing uses `serde-saphyr` (no unmaintained dependencies in `cargo audit`).

### Migration
- A Level 5 contest whose plan review ended with `transition ... running` before this version needs `running -> plan_review` again and `harness approve`.
- Contest sessions now ask for `harness approve <id>` (in your terminal or through the main session) before submitting.
- Remove unknown or misspelled keys from `data/config.json`; `harness doctor` names them.
- Reinstall the binary with `scripts/install.sh` after `git pull`.

## 0.2.0 - 2026-10-15

Rust rewrite of the harness: single binary, 11 sources, five execution levels, score loop, submission ledger, persona guard, cleanup with archive, Orca/tmux/headless workspaces, omp adapter.
