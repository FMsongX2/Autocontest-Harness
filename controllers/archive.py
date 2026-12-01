"""Selected archive updates with an explicit publish step and durable uncertain-push state.

Never launches, submits, closes or mutates a contest. Only explicitly reviewed text files are
eligible; all unselected index rows and trees are preserved. No shared temporary directory.
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import uuid
from pathlib import Path, PurePosixPath

from .common import Ach, AchError, DaemonLock, LockHeld, atomic_write, atomic_write_json, utcnow

ID = re.compile(r'[a-z0-9][a-z0-9-]*')
BRANCH = re.compile(r'[A-Za-z0-9][A-Za-z0-9/_-]*')
TEXT = {'.md', '.txt', '.rst', '.py', '.rs', '.js', '.ts', '.tsx', '.jsx', '.html', '.css', '.json', '.yml', '.yaml', '.toml'}
DENIED = {'.git', '.private', '.harness', '.github', 'node_modules', 'target', 'dist', 'build', '__pycache__'}
NAME = re.compile(r'(?i)signature|서명|증명|신분|주민|동의서|신청서|credential|secret|token|id_rsa|\.env')
PRIVATE = re.compile(r'(?i)[\w.+-]+@[\w-]+\.[\w.-]+|\b01[016789][- .]?\d{3,4}[- .]?\d{4}\b|'
                     r'\b\d{6}[- ]?[1-4]\d{6}\b|-----BEGIN .*PRIVATE KEY-----|'
                     r'(?:api[_-]?key|password|authorization|access[_-]?token|token|client_secret)\s*[:=]\s*\S+|'
                     r'\b(?:gh[pousr]_|sk-|AKIA)[A-Za-z0-9_-]{12,}')
PROTECTED = {'submitted', 'closed', 'followup_pending'}
ACTIVE = {'gate_pass', 'routed', 'running', 'plan_review', 'awaiting_approval'}


class ArchiveError(RuntimeError):
    """Stable error codes only; never echo source text, remote URLs, or Git stderr."""


def digest(data):
    return hashlib.sha256(data).hexdigest()


def git(repo, *args, runner=subprocess.run):
    env = dict(os.environ, GIT_TERMINAL_PROMPT='0', GIT_CONFIG_NOSYSTEM='1')
    result = runner(['git', '-c', 'core.hooksPath=/dev/null', '-c', 'commit.gpgsign=false', '-c', 'core.quotepath=false',
                     '-C', str(repo), *args], capture_output=True, timeout=60, env=env)
    if result.returncode:
        raise ArchiveError('git_failed')
    return result.stdout.decode('utf-8', errors='strict').rstrip('\n')


def private_check(text):
    if PRIVATE.search(text) or '\x00' in text:
        raise ArchiveError('private_content_detected')


def source_file(folder, item):
    if not isinstance(item, dict) or item.get('privacy_reviewed') is not True:
        raise ArchiveError('privacy_review_required')
    name = item.get('path')
    if not isinstance(name, str):
        raise ArchiveError('file_path_invalid')
    relative = PurePosixPath(name)
    if (relative.is_absolute() or not relative.parts or '..' in relative.parts or '\\' in name
            or any(ord(c) < 32 or ord(c) == 127 for c in name)
            or any(part.startswith('.') or part in DENIED for part in relative.parts)
            or NAME.search(name) or relative.suffix.lower() not in TEXT):
        raise ArchiveError('file_excluded')
    path = folder / name
    if any(p.is_symlink() for p in (path, *path.parents)) or not path.is_file():
        raise ArchiveError('file_not_regular')
    if not path.resolve().is_relative_to(folder) or path.stat().st_size > 1536 * 1024:
        raise ArchiveError('file_outside_or_too_large')
    data = path.read_bytes()
    if digest(data) != item.get('sha256'):
        raise ArchiveError('source_changed')
    private_check(data.decode('utf-8'))
    return name, data


def basis(entry):
    # Only general workflow metadata, never history notes, receipts, local paths or account data.
    value = {key: entry.get(key) for key in ('id', 'state', 'type', 'level', 'deadline', 'title', 'organizer', 'url')}
    value['revision'] = len(entry.get('history') or [])
    private_check(json.dumps(value, ensure_ascii=False))
    return value


def enqueue(ach, contest_id, phase):
    """Optional post-success notification. An archive error never rolls back or replays launch."""
    try:
        if not ID.fullmatch(contest_id) or phase not in ('assignment', 'checkpoint'):
            raise ArchiveError('event_invalid')
        root = ach.root / 'data/archive-sync'
        config = root / 'config.json'
        if not config.exists():
            return {'state': 'disabled'}
        settings = json.loads(config.read_text())
        if not isinstance(settings, dict) or type(settings.get('enabled', False)) is not bool:
            raise ArchiveError('archive_config_invalid')
        if settings.get('enabled') is not True:
            return {'state': 'disabled'}
        if any(path.is_symlink() for path in (root / 'pending', root, *root.parents)):
            raise ArchiveError('journal_symlink')
        entry = ach.json('show', contest_id)
        if entry.get('state') not in ACTIVE or entry.get('submissions'):
            return {'state': 'protected'}
        runtime = entry.get('runtime') or {}
        record = {'id': contest_id, 'phase': phase, 'workflow_state': entry['state'],
                  'revision': len(entry.get('history') or []),
                  'checkpoint_seq': runtime.get('latest_checkpoint')}
        record['token'] = digest(json.dumps(record, sort_keys=True).encode())
        record['state'] = 'pending'
        with DaemonLock(root / 'pending.lock'):
            path = root / 'pending' / (contest_id + '.json')
            previous = json.loads(path.read_text()) if path.exists() else {}
            if previous.get('token') != record['token']:
                atomic_write_json(path, record)
        return {'state': 'pending', 'token': record['token']}
    except (ArchiveError, AchError, LockHeld, OSError, ValueError, TypeError, AttributeError):
        return {'state': 'error', 'reason': 'archive_enqueue_failed'}


def settle_pending(directory, receipt):
    root = directory.parent
    try:
        if (root / 'pending').is_symlink():
            raise ArchiveError('pending_symlink')
        with DaemonLock(root / 'pending.lock'):
            for contest_id, token in receipt.get('pending_tokens', {}).items():
                if not ID.fullmatch(contest_id) or not isinstance(token, str) or not re.fullmatch(r'[a-f0-9]{64}', token):
                    raise ArchiveError('pending_token_invalid')
                path = root / 'pending' / (contest_id + '.json')
                if path.is_file():
                    current = json.loads(path.read_text())
                    if current.get('token') == token:
                        current.update(state='verified', archive_run=receipt['run_id'],
                                       remote_commit=receipt.get('remote_commit') or receipt.get('base'))
                        atomic_write_json(path, current)
        receipt.pop('pending_acknowledgement', None)
    except (ArchiveError, LockHeld, OSError, ValueError, TypeError):
        # The verified remote receipt remains durable even if notification acknowledgement fails.
        receipt['pending_acknowledgement'] = 'incomplete'


def selected_sources(ach, selection):
    if not isinstance(selection, list) or not selection:
        raise ArchiveError('selection_required')
    result = {}
    for item in selection:
        contest_id = item.get('id') if isinstance(item, dict) else None
        if not isinstance(contest_id, str) or not ID.fullmatch(contest_id) or contest_id in result:
            raise ArchiveError('selection_invalid')
        entry = ach.json('show', contest_id)
        if entry.get('id') != contest_id:
            raise ArchiveError('contest_identity_mismatch')
        if entry.get('state') not in ACTIVE or entry.get('submissions'):
            raise ArchiveError('submitted_or_inactive_protected')
        if not isinstance(entry.get('folder'), str):
            raise ArchiveError('source_folder_missing')
        folder = Path(entry['folder']).resolve()
        files = item.get('files')
        if not isinstance(files, list) or not files:
            raise ArchiveError('reviewed_files_required')
        approved = {}
        for spec in files:
            name, data = source_file(folder, spec)
            if name in approved:
                raise ArchiveError('duplicate_file')
            approved[name] = data
        if sum(len(data) for data in approved.values()) > 40 * 1024 * 1024:
            raise ArchiveError('selection_too_large')
        result[contest_id] = {'metadata': basis(entry), 'files': approved}
    return result


def index_rows(repo, runner):
    raw = json.loads(git(repo, 'show', 'HEAD:index.json', runner=runner))
    rows = raw.get('contests') if isinstance(raw, dict) else None
    if not isinstance(rows, list) or any(not isinstance(row, dict) for row in rows):
        raise ArchiveError('archive_index_invalid')
    if any(row.get('id') is not None and not isinstance(row.get('id'), str) for row in rows):
        raise ArchiveError('archive_index_invalid')
    # Unselected legacy rows may lack ids or carry unknown fields; preserve them verbatim.
    return raw, rows


def prepare(ach, request, runner=subprocess.run):
    if not isinstance(request, dict) or request.get('private_remote_confirmed') is not True:
        raise ArchiveError('private_remote_review_required')
    remote, branch = request.get('remote'), request.get('branch', 'main')
    if (not isinstance(remote, str) or not remote or remote.startswith('-') or '\x00' in remote
            or re.search(r'https?://[^/]*@', remote) or not isinstance(branch, str) or not BRANCH.fullmatch(branch)):
        raise ArchiveError('remote_or_branch_invalid')
    if not (Path(remote).is_absolute() or re.fullmatch(r'(?:https://|ssh://|git@)[A-Za-z0-9._/@:-]+', remote)):
        raise ArchiveError('remote_transport_not_allowed')
    run_id = str(uuid.UUID(request['run_id']))
    phase = request.get('phase')
    if phase not in ('assignment', 'checkpoint', 'manual'):
        raise ArchiveError('phase_invalid')
    selected = selected_sources(ach, request.get('selection'))
    directory = ach.root / 'data' / 'archive-sync' / run_id
    if any(path.is_symlink() for path in (directory, *directory.parents)):
        raise ArchiveError('journal_symlink')
    directory.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    try:
        directory.mkdir(mode=0o700)
    except FileExistsError:
        raise ArchiveError('run_already_exists') from None
    receipt = {'version': 1, 'run_id': run_id, 'phase': phase, 'state': 'preparing',
               'branch': branch, 'remote_key': digest((remote + '\n' + branch).encode()),
               'selected_ids': sorted(selected), 'created_at': utcnow().isoformat()}
    receipt['pending_tokens'] = {}
    for contest_id in selected:
        pending = directory.parent / 'pending' / (contest_id + '.json')
        if pending.is_file():
            notification = json.loads(pending.read_text())
            token = notification.get('token')
            if isinstance(token, str) and re.fullmatch(r'[a-f0-9]{64}', token):
                receipt['pending_tokens'][contest_id] = token
    atomic_write_json(directory / 'receipt.json', receipt)
    atomic_write_json(directory / 'request.json', request)
    repo = directory / 'repo'
    try:
        git(directory, 'clone', '--no-checkout', '--single-branch', '--branch', branch, '--', remote, str(repo), runner=runner)
        base = git(repo, 'rev-parse', 'HEAD', runner=runner)
        index, rows = index_rows(repo, runner)
        original_rows = json.loads(json.dumps(rows))
        unselected = [row for row in rows if row.get('id') not in selected]
        occupied = [row.get('path') for row in rows]
        expected = {}
        git(repo, 'read-tree', 'HEAD', runner=runner)
        for contest_id, source in selected.items():
            matching = [row for row in rows if row.get('id') == contest_id]
            if len(matching) > 1:
                raise ArchiveError('archive_index_ambiguous')
            old = matching[0] if matching else None
            if old and (old.get('state') in PROTECTED or old.get('submitted_at')):
                raise ArchiveError('submitted_archive_protected')
            target = old['path'] if old else 'contests/' + contest_id
            if not isinstance(target, str) or not re.fullmatch(r'contests/[A-Za-z0-9][A-Za-z0-9_-]*', target):
                raise ArchiveError('archive_path_invalid')
            if old is None and target in occupied:
                raise ArchiveError('archive_path_occupied')
            if old is not None and occupied.count(target) != 1:
                raise ArchiveError('archive_path_ambiguous')
            # Delete only this selected index subtree, then add reviewed blobs without a checkout.
            tracked = git(repo, 'ls-tree', '-r', '-z', '--name-only', 'HEAD', '--', target, runner=runner).split('\0')
            for path in tracked:
                if not path:
                    continue
                if not path.startswith(target + '/') or any(ord(c) < 32 for c in path):
                    raise ArchiveError('archive_path_unsafe')
                git(repo, 'update-index', '--force-remove', '--', path, runner=runner)
            for name, data in source['files'].items():
                local = directory / 'files' / contest_id / name
                local.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
                local.write_bytes(data)
                local.chmod(0o600)
                blob = git(repo, 'hash-object', '-w', '--', str(local), runner=runner)
                git(repo, 'update-index', '--add', '--cacheinfo', f'100644,{blob},{target}/{name}', runner=runner)
            row = dict(old or {})
            row.update(source['metadata'], folder=target.split('/', 1)[1], path=target, files=len(source['files']))
            row['archive_basis'] = digest(json.dumps(source['metadata'], sort_keys=True).encode())
            if old is None:
                rows.append(row)
            else:
                rows[rows.index(old)] = row
            expected[contest_id] = row
        if [row for row in rows if row.get('id') not in selected] != unselected:
            raise ArchiveError('unselected_metadata_changed')
        if rows == original_rows and git(repo, 'write-tree', runner=runner) == git(repo, 'rev-parse', 'HEAD^{tree}', runner=runner):
            receipt.update(state='unchanged', base=base)
            settle_pending(directory, receipt)
            atomic_write_json(directory / 'receipt.json', receipt)
            return receipt
        index['generated_at'] = utcnow().isoformat()
        metadata = json.dumps(index, ensure_ascii=False, indent=2) + '\n'
        atomic_write(directory / 'index.json', metadata)
        blob = git(repo, 'hash-object', '-w', '--', str(directory / 'index.json'), runner=runner)
        git(repo, 'update-index', '--add', '--cacheinfo', f'100644,{blob},index.json', runner=runner)
        # Preserve all existing README content; prepend a bounded, machine-owned latest-sync block.
        try:
            readme = git(repo, 'show', 'HEAD:README.md', runner=runner)
        except ArchiveError:
            readme = '# Contest archive\n'
        readme = re.sub(r'\A<!-- archive-sync:start -->.*?<!-- archive-sync:end -->\n*', '', readme, flags=re.S)
        header = '<!-- archive-sync:start -->\nLatest selected update: ' + ', '.join(sorted(selected))
        header += '\nCanonical current metadata: [index.json](index.json).\n<!-- archive-sync:end -->\n\n'
        atomic_write(directory / 'README.md', header + readme + '\n')
        blob = git(repo, 'hash-object', '-w', '--', str(directory / 'README.md'), runner=runner)
        git(repo, 'update-index', '--add', '--cacheinfo', f'100644,{blob},README.md', runner=runner)
        tree = git(repo, 'write-tree', runner=runner)
        changed = git(repo, 'diff-tree', '--no-commit-id', '--name-only', '-r', base, tree, runner=runner).splitlines()
        targets = [row['path'] + '/' for row in expected.values()]
        if any(path not in ('index.json', 'README.md') and not any(path.startswith(t) for t in targets) for path in changed):
            raise ArchiveError('unselected_path_changed')
        commit = git(repo, 'commit-tree', tree, '-p', base, '-m', 'Update selected archive entries', runner=runner)
        receipt.update(state='prepared', base=base, commit=commit, tree=tree, expected_rows=expected,
                       changed_paths=changed, basis={cid: value['metadata'] for cid, value in selected.items()})
        atomic_write_json(directory / 'receipt.json', receipt)
        return receipt
    except (ArchiveError, OSError, ValueError, subprocess.TimeoutExpired):
        receipt['state'] = 'prepare_failed'
        atomic_write_json(directory / 'receipt.json', receipt)
        raise


def _verify(directory, runner=subprocess.run):
    receipt = json.loads((directory / 'receipt.json').read_text())
    if receipt.get('state') not in ('pushing', 'unknown', 'verified'):
        raise ArchiveError('no_push_to_verify')
    if receipt['state'] == 'verified':
        settle_pending(directory, receipt)
        atomic_write_json(directory / 'receipt.json', receipt)
        return receipt  # Historical verification is durable; do not claim a new observation.
    repo = directory / 'repo'
    try:
        git(repo, 'fetch', '--no-tags', 'origin', 'refs/heads/' + receipt['branch'], runner=runner)
        remote = git(repo, 'rev-parse', 'FETCH_HEAD', runner=runner)
        git(repo, 'merge-base', '--is-ancestor', receipt['commit'], remote, runner=runner)
        index = json.loads(git(repo, 'show', remote + ':index.json', runner=runner))
        for contest_id, row in receipt['expected_rows'].items():
            matches = [item for item in index['contests'] if item.get('id') == contest_id]
            if matches != [row]:
                raise ArchiveError('remote_selected_metadata_changed')
            expected = git(repo, 'rev-parse', receipt['commit'] + ':' + row['path'], runner=runner)
            actual = git(repo, 'rev-parse', remote + ':' + row['path'], runner=runner)
            if actual != expected:
                raise ArchiveError('remote_selected_tree_changed')
        receipt.update(state='verified', remote_commit=remote, verified_at=utcnow().isoformat())
        settle_pending(directory, receipt)
    except (ArchiveError, OSError, ValueError, KeyError, TypeError, AttributeError, subprocess.TimeoutExpired):
        receipt.update(state='unknown', reason='remote_verification_incomplete')
    atomic_write_json(directory / 'receipt.json', receipt)
    return receipt


def verify(directory, runner=subprocess.run):
    with DaemonLock(directory / 'publish.lock'):
        return _verify(directory, runner)


def _publish(ach, directory, runner=subprocess.run):
    with DaemonLock(directory / 'publish.lock'):
        receipt = json.loads((directory / 'receipt.json').read_text())
        if receipt.get('state') != 'prepared':
            raise ArchiveError('push_not_replayable')
        for path in directory.parent.glob('*/receipt.json'):
            if path.parent == directory:
                continue
            previous = json.loads(path.read_text())
            if (previous.get('remote_key') == receipt['remote_key'] and previous.get('state') in ('pushing', 'unknown')
                    and set(previous.get('selected_ids') or []) & set(receipt['selected_ids'])):
                raise ArchiveError('prior_push_unresolved')
        request = json.loads((directory / 'request.json').read_text())
        selected = selected_sources(ach, request['selection'])
        if {key: value['metadata'] for key, value in selected.items()} != receipt['basis']:
            raise ArchiveError('workflow_changed')
        repo = directory / 'repo'
        head = git(repo, 'ls-remote', 'origin', 'refs/heads/' + receipt['branch'], runner=runner).split()
        if not head or head[0] != receipt['base']:
            receipt.update(state='conflict', reason='remote_advanced_before_push')
            atomic_write_json(directory / 'receipt.json', receipt)
            return receipt
        # The candidate is a direct child of base; the exact lease is CAS, not a history rewrite.
        if git(repo, 'rev-parse', receipt['commit'] + '^', runner=runner) != receipt['base']:
            raise ArchiveError('parent_mismatch')
        receipt.update(state='pushing', push_started_at=utcnow().isoformat())
        atomic_write_json(directory / 'receipt.json', receipt)
        try:
            git(repo, 'push', '--force-with-lease=refs/heads/' + receipt['branch'] + ':' + receipt['base'],
                'origin', receipt['commit'] + ':refs/heads/' + receipt['branch'], runner=runner)
        except (ArchiveError, OSError, subprocess.TimeoutExpired):
            pass  # Unknown outcome, never another push; verify the same recorded commit instead.
        return _verify(directory, runner)


def publish(ach, directory, runner=subprocess.run):
    receipt = json.loads((directory / 'receipt.json').read_text())
    key = receipt.get('remote_key')
    if not isinstance(key, str) or not re.fullmatch(r'[a-f0-9]{64}', key):
        raise ArchiveError('remote_identity_missing')
    # Serialise the local unresolved-outcome check with the push-start record. Remote CAS still
    # protects writers on other machines or in other homes.
    with DaemonLock(directory.parent / ('publish-' + key + '.lock')):
        return _publish(ach, directory, runner)


def summary(receipt):
    return {key: receipt.get(key) for key in ('run_id', 'phase', 'state', 'selected_ids', 'base', 'commit', 'remote_commit', 'reason', 'pending_acknowledgement')}


def main(argv=None):
    parser = argparse.ArgumentParser()
    actions = parser.add_subparsers(dest='action', required=True)
    p = actions.add_parser('prepare')
    p.add_argument('--file', type=Path, required=True)
    p = actions.add_parser('enqueue')
    p.add_argument('--id', required=True)
    p.add_argument('--phase', choices=('assignment', 'checkpoint'), required=True)
    for action in ('publish', 'verify'):
        p = actions.add_parser(action)
        p.add_argument('--run-id', required=True)
    args = parser.parse_args(argv)
    ach = Ach()
    try:
        if args.action == 'enqueue':
            result = enqueue(ach, args.id, args.phase)
            print(json.dumps(result))
            return 1 if result['state'] == 'error' else 0
        if args.action == 'prepare':
            receipt = prepare(ach, json.loads(args.file.read_text()))
        else:
            directory = ach.root / 'data/archive-sync' / str(uuid.UUID(args.run_id))
            receipt = publish(ach, directory) if args.action == 'publish' else verify(directory)
        print(json.dumps(summary(receipt)))
        return 0 if receipt['state'] in ('prepared', 'verified', 'unchanged') else 1
    except (ArchiveError, AchError, LockHeld, OSError, ValueError, KeyError, TypeError, AttributeError, subprocess.TimeoutExpired) as error:
        reason = str(error) if isinstance(error, ArchiveError) else 'archive_operation_incomplete'
        print(json.dumps({'state': 'blocked', 'reason': reason}))
        return 2


if __name__ == '__main__':
    raise SystemExit(main())
