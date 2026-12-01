"""Offline, read-only diagnostics. File snapshots are not process-liveness evidence."""
import argparse
import json
import math
from collections import Counter

from .common import parse_time, utcnow
from .queue import exclusions

STATES = frozenset({'discovered', 'gate_pass', 'rejected', 'hold', 'routed', 'running',
                    'plan_review', 'awaiting_approval', 'submitted', 'followup_pending',
                    'closed', 'skipped', 'duplicate'})


def object_file(path):
    try:
        value = json.loads(path.read_text(encoding='utf-8'))
    except FileNotFoundError:
        return None, 'missing'
    except (ValueError, UnicodeError, OSError):
        return None, 'unreadable'
    return (value, 'ok') if isinstance(value, dict) else (None, 'invalid')


def count(value):
    return value if type(value) is int and value >= 0 else None


def flag(value):
    return value if type(value) is bool else None


def snapshot_status(snapshot, now, max_age):
    observed = snapshot.get('observed_at')
    moment = parse_time(observed) if isinstance(observed, str) else None
    result = {'freshness': 'unobserved' if observed is None else 'invalid',
              'observed_at': None, 'age_seconds': None}
    if moment is not None:
        age = (now - moment).total_seconds()
        result.update(observed_at=moment.isoformat(), age_seconds=age,
                      freshness='future' if age < 0 else 'stale' if age > max_age else 'fresh')
    # Whitelist typed fields; never copy the snapshot's arbitrary notes or unknown fields.
    result.update(window=count(snapshot.get('window')), running=count(snapshot.get('running')),
                  slots=count(snapshot.get('slots')), new_work_frozen=flag(snapshot.get('new_work_frozen')))
    return result


def inspect(home, now=None, max_age=300):
    now = now or utcnow()
    result = {'observed_at': now.isoformat(), 'controller_liveness': 'unobserved',
              'max_age_seconds': max_age, 'files': {}, 'reasons': []}
    values = {}
    for name, relative in [('config', 'config.json'), ('registry', 'registry.json'),
                           ('queue', 'queue-master/queue.json'), ('snapshot', 'queue-master/status.json')]:
        value, state = object_file(home / 'data' / relative)
        result['files'][name] = state
        values[name] = value or {}
        if state != 'ok':
            result['reasons'].append(f'{name}_{state}')
    config, registry, queue, snapshot = (values[name] for name in ('config', 'registry', 'queue', 'snapshot'))
    result['configured'] = {'max_running': count(config.get('max_running')),
                            'new_work_frozen': flag(config.get('new_work_frozen')),
                            'auto_launch': flag(config.get('auto_launch'))}
    result['queue_window'] = count(queue.get('window'))
    result['snapshot'] = snapshot_status(snapshot, now, max_age)
    if result['snapshot']['freshness'] != 'fresh':
        result['reasons'].append('snapshot_' + result['snapshot']['freshness'])
    if result['configured']['new_work_frozen'] is True:
        result['reasons'].append('new_work_frozen')
    entries = registry.get('contests')
    ids = queue.get('contests')
    try:
        excluded = exclusions(queue)
    except ValueError:
        result['reasons'].append('queue_exclusions_invalid')
        excluded = None
    result['queued_excluded_count'] = None
    result['queued_routed_not_excluded'] = None
    if (type(registry.get('version')) is not int or registry['version'] != 1
            or not isinstance(entries, dict) or any(not isinstance(e, dict) for e in entries.values())):
        result['reasons'].append('registry_schema_invalid')
        entries = None
    if not isinstance(ids, list) or any(not isinstance(i, str) for i in ids) or result['queue_window'] is None:
        result['reasons'].append('queue_schema_invalid')
        ids = None
    result['workflow_state_counts'] = None
    result['queue_state_counts'] = None
    result['queued_count'] = None
    result['queued_unique_count'] = None
    if entries is not None:
        def state(entry):
            value = entry.get('state')
            return value if isinstance(value, str) and value in STATES else 'unknown'
        result['workflow_state_counts'] = dict(sorted(Counter(state(e) for e in entries.values()).items()))
        if ids is not None:
            result['queued_count'], result['queued_unique_count'] = len(ids), len(set(ids))
            counts = Counter(state(entries[i]) if i in entries else 'missing' for i in set(ids))
            result['queue_state_counts'] = dict(sorted(counts.items()))
            if excluded is not None:
                result['queued_excluded_count'] = len(set(ids) & excluded)
                result['queued_routed_not_excluded'] = sum(
                    state(entries[i]) == 'routed' for i in set(ids) - excluded if i in entries)
                if counts.get('routed', 0) and not result['queued_routed_not_excluded']:
                    result['reasons'].append('queue_routed_entries_excluded')
            if counts.get('routed', 0) == 0:
                result['reasons'].append('queue_no_routed_entries')
            if counts.get('missing', 0):
                result['reasons'].append('queue_unknown_contest')
            if counts.get('unknown', 0):
                result['reasons'].append('queue_unknown_state')
            if len(ids) != len(set(ids)):
                result['reasons'].append('queue_duplicate_ids')
    result['reasons'] = sorted(set(result['reasons']))
    return result


def nonnegative_seconds(value):
    number = float(value)
    if not math.isfinite(number) or number < 0:
        raise argparse.ArgumentTypeError('must be finite and nonnegative')
    return number


def main(argv, ach):
    parser = argparse.ArgumentParser(prog='python3 -m controllers status')
    parser.add_argument('--max-age-seconds', type=nonnegative_seconds, default=300)
    parser.add_argument('--json', action='store_true', help='JSON is always emitted')
    options = parser.parse_args(argv)
    print(json.dumps(inspect(ach.root, max_age=options.max_age_seconds), ensure_ascii=False, indent=2))
    return 0
