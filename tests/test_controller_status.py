"""Offline diagnostics use anonymous file fixtures and never run a controller or a real CLI."""
import contextlib
import io
import json
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from controllers import __main__ as entry_point, common, status  # noqa: E402

NOW = datetime(2026, 11, 22, tzinfo=timezone.utc)


class StatusTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.home = Path(self.tmp.name)

    def write(self, relative, value):
        path = self.home / 'data' / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(value), encoding='utf-8')

    def snapshot_files(self):
        return {str(p.relative_to(self.home)): (p.read_bytes(), p.stat().st_mtime_ns, p.stat().st_mode)
                for p in self.home.rglob('*') if p.is_file()}

    def seed(self):
        self.write('config.json', {'max_running': 9, 'new_work_frozen': True, 'auto_launch': False,
                                   'note': 'private-config'})
        self.write('registry.json', {'version': 1, 'contests': {
            'a': {'state': 'running', 'title': 'private-title'},
            'b': {'state': 'submitted', 'receipt': 'private-receipt'},
            'c': {'state': 'routed', 'note': 'private-note'}}})
        self.write('queue-master/queue.json', {'window': 5, 'contests': ['a', 'b']})
        self.write('queue-master/status.json', {'window': 3, 'running': 2, 'slots': 0,
                                               'pressure': 'private-prose'})

    def test_old_snapshot_is_unobserved_even_if_its_mtime_is_new(self):
        self.seed()
        before = self.snapshot_files()
        out = status.inspect(self.home, NOW)
        self.assertEqual(out['configured']['max_running'], 9)
        self.assertEqual(out['queue_window'], 5)
        self.assertEqual(out['snapshot']['window'], 3)
        self.assertEqual(out['snapshot']['freshness'], 'unobserved')
        self.assertEqual(out['controller_liveness'], 'unobserved')
        self.assertEqual(out['queue_state_counts'], {'running': 1, 'submitted': 1})
        self.assertEqual(out['workflow_state_counts']['routed'], 1)
        self.assertIn('queue_no_routed_entries', out['reasons'])
        self.assertIn('new_work_frozen', out['reasons'])
        self.assertNotIn('private-', json.dumps(out))
        self.assertEqual(before, self.snapshot_files())

    def test_freshness_boundaries_do_not_claim_liveness(self):
        for seconds, expected in [(0, 'fresh'), (300, 'fresh'), (301, 'stale'), (-1, 'future')]:
            observed = (NOW - timedelta(seconds=seconds)).isoformat()
            out = status.snapshot_status({'observed_at': observed}, NOW, 300)
            self.assertEqual(out['freshness'], expected)
        for value in ['2026-11-22', 'private-note', 42, {}, []]:
            self.assertEqual(status.snapshot_status({'observed_at': value}, NOW, 300)['freshness'], 'invalid')

    def test_empty_home_and_incompatible_binary_need_no_preflight_or_writes(self):
        ach = common.Ach(home=self.home, binary='must-not-execute', runner=lambda *a, **k: self.fail('CLI called'))
        with contextlib.redirect_stdout(io.StringIO()) as stream:
            self.assertEqual(entry_point.main(['status'], ach), 0)
        out = json.loads(stream.getvalue())
        self.assertEqual(out['files']['registry'], 'missing')
        self.assertIsNone(out['workflow_state_counts'])
        self.assertEqual(list(self.home.iterdir()), [])

    def test_malformed_data_cannot_leak_prose_or_turn_unknown_into_empty(self):
        self.seed()
        self.write('registry.json', {'version': 99, 'contests': {}})
        self.write('queue-master/queue.json', {'window': True, 'contests': [{'private': 'value'}]})
        self.write('queue-master/status.json', ['private-prose'])
        out = status.inspect(self.home, NOW)
        self.assertIn('registry_schema_invalid', out['reasons'])
        self.assertIn('queue_schema_invalid', out['reasons'])
        self.assertIn('snapshot_invalid', out['reasons'])
        self.assertIsNone(out['queue_state_counts'])
        self.assertNotIn('private', json.dumps(out))

    def test_missing_ids_unknown_states_and_duplicate_ids_are_explicit(self):
        self.seed()
        self.write('registry.json', {'version': 1, 'contests': {'a': {'state': 'private-state'}}})
        self.write('queue-master/queue.json', {'window': 5, 'contests': ['a', 'a', 'missing']})
        out = status.inspect(self.home, NOW)
        self.assertEqual(out['queue_state_counts'], {'unknown': 1, 'missing': 1})
        self.assertEqual((out['queued_count'], out['queued_unique_count']), (3, 2))
        self.assertIn('queue_duplicate_ids', out['reasons'])
        self.assertNotIn('private-state', json.dumps(out))

    def test_bad_config_snapshot_numbers_and_partial_json_are_not_trusted(self):
        self.seed()
        self.write('config.json', {'max_running': -1, 'new_work_frozen': 'true'})
        path = self.home / 'data/registry.json'
        path.write_bytes(b'{"private-note":')
        out = status.inspect(self.home, NOW)
        self.assertIsNone(out['configured']['max_running'])
        self.assertIsNone(out['configured']['new_work_frozen'])
        self.assertEqual(out['files']['registry'], 'unreadable')
        self.assertIsNone(out['workflow_state_counts'])

    def test_exclusions_are_distinct_from_workflow_state(self):
        self.seed()
        self.write('queue-master/queue.json', {'window': 5, 'contests': ['c'], 'excluded': ['c']})
        out = status.inspect(self.home, NOW)
        self.assertEqual(out['queue_state_counts'], {'routed': 1})
        self.assertEqual(out['queued_excluded_count'], 1)
        self.assertEqual(out['queued_routed_not_excluded'], 0)
        self.assertIn('queue_routed_entries_excluded', out['reasons'])
        self.write('queue-master/queue.json', {'window': 5, 'contests': ['c'], 'excluded': None})
        out = status.inspect(self.home, NOW)
        self.assertIn('queue_exclusions_invalid', out['reasons'])
        self.assertIsNone(out['queued_routed_not_excluded'])


if __name__ == '__main__':
    unittest.main()
