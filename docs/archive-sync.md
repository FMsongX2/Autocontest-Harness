# Selective archive synchronization

Archive synchronization is a separate follow-up to a successful assignment or checkpoint. It must never turn archive failure into another route, launch, submission, or cleanup attempt. The tool reads contests through `ach show` and never writes their workflow state.

## Optional event queue

The operator may create private `data/archive-sync/config.json` with `{"enabled": true}`. Missing/disabled configuration does nothing. After a successful queue launch, the queue controller records a pending archive event. A malformed configuration or failed event write is reported separately; launch remains successful.

For direct assignments and completed checkpoints, run from the harness root:

```sh
python3 -B -m controllers.archive enqueue --id <validated-id> --phase assignment
python3 -B -m controllers.archive enqueue --id <validated-id> --phase checkpoint
```

The pending record contains only id, phase, workflow state, revision/checkpoint sequence and a token. Repeated identical events do not rewrite it. Submitted or inactive contests are protected. Enqueuing does not publish anything.

## Prepare an explicit selection

Use a new UUID for a new operation. Write a request file privately; do not interpolate remote or source text into a shell command.

```json
{
  "run_id": "<UUID>",
  "phase": "assignment",
  "remote": "<configured private archive Git remote>",
  "branch": "main",
  "private_remote_confirmed": true,
  "selection": [{
    "id": "sample-entry",
    "files": [{"path": "README.md", "sha256": "<reviewed file hash>", "privacy_reviewed": true}]
  }]
}
```

The remote must already exist and contain `index.json` with a `contests` array. Git transport does not report hosting visibility: the operator must check the destination and sharing before asserting `private_remote_confirmed`. Credentials embedded in HTTPS URLs and external Git transport commands are refused. Authentication uses the configured Git transport; no credentials are copied into public output.

```sh
python3 -B -m controllers.archive prepare --file <request.json>
```

Only selected ids and their explicitly reviewed files are processed. Input hashes must still match. Files under private/build/metadata directories, credential/identity/signature/form filenames, symlinks, binary formats, oversized files and common personal-data/secret patterns are rejected. The whole operation is blocked rather than silently publishing a partial selection. Text filters cannot identify every personal name or sensitive fact; file-by-file privacy review remains necessary. Default limits are 1.5 MiB per file and 40 MiB per selected entry. Unselected legacy index rows may have no id or carry unknown fields and remain unchanged.

Each operation gets its own 0700 journal/clone under `data/archive-sync/<run_id>`; files are 0600 where written by the tool. There is no shared `/tmp` output tree and no recursive cleanup of another run. Git objects are staged without checking out source content or running repository hooks. Only selected `contests/<path>` trees plus `index.json` and the machine-owned README update block can change. Existing README content and all unselected trees/index rows are preserved. Submitted source entries and previously submitted archive rows cannot be updated.

Preparation creates a local candidate commit whose parent is the observed remote base. It does not push. Repeating an identical selection yields `unchanged`; timestamps alone do not create a commit. Review `receipt.json`, the candidate diff and the destination before publication.

## Publish once and verify

```sh
python3 -B -m controllers.archive publish --run-id <UUID>
python3 -B -m controllers.archive verify --run-id <UUID>
```

Publication rechecks source hashes and workflow state. An exact-base Git lease provides compare-and-swap, and the candidate must be a direct child of that base; no arbitrary force update is exposed. If the branch advanced before publication, the operation becomes `conflict` without pushing. A race after the preliminary observation is still rejected by the lease.

The journal records `pushing` before invoking Git. A timeout or lost reply does not authorize another push: the same id is never published twice, and a new run with overlapping selected ids on the same configured remote/branch cannot publish while an earlier push remains unresolved. `verify` fetches the remote, checks that the recorded candidate is an ancestor of the remote tip, and verifies selected index rows and tree hashes. If verification is unavailable or the selected content differs, state remains `unknown`. Retry verification of the recorded commit, not publication. A verified receipt records the observed remote commit and timestamp; it is historical evidence, not a promise that the remote never changes later.

Verified/unchanged operations acknowledge only pending event tokens captured during preparation. A newer assignment/checkpoint event remains pending. Failed acknowledgement is visible independently of remote publication. No failure rolls back an assignment or triggers a new launch. Existing submitted contests are not migrated or republished.
