"""Anonymous fake-omp evidence. No real model, credential, registry write or paid call."""
import json
import subprocess
import tempfile
import unittest
import uuid
from pathlib import Path

from controllers import writing

MODEL = 'fixture/gemini-4-hydrogen'


def stream(model=MODEL, text='polished candidate', stop='stop', ended=True):
    provider, model_id = model.split('/', 1)
    items = [{'type': 'message_end', 'message': {'role': 'assistant', 'provider': provider,
             'model': model_id, 'stopReason': stop, 'content': [{'type': 'text', 'text': text}]}}]
    if ended:
        items.append({'type': 'agent_end', 'messages': []})
    return '\n'.join(json.dumps(item) for item in items)


class WritingTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.folder = Path(self.temp.name).resolve()
        self.source = self.folder / 'baseline.md'
        self.source.write_text('baseline 123\n')
        (self.folder / 'instructions.md').write_text('Keep every fact and number.\n')
        self.request = {'stage': 'edit', 'model': MODEL, 'source': 'baseline.md',
                        'instructions': 'instructions.md', 'run_id': str(uuid.uuid4())}
        self.entry = {'id': 'fixture-contest', 'state': 'running', 'folder': str(self.folder), 'submissions': []}
        self.entry['gate'] = {'writing_models': {'draft': ['fixture/claude-*', 'fixture/*-astra'], 'edit': [MODEL]}}
        self.calls = []
        owner = self

        class Ach:
            def json(self, command, *args, **kwargs):
                owner.calls.append(command)
                return {'protocol': 2, 'capabilities': ['omp_only', 'workflow_evidence']} if command == 'contract' else owner.entry
        self.ach = Ach()

    def execute(self, stdout=None, stderr='', code=0):
        calls = []

        def runner(argv, **kwargs):
            calls.append(argv)
            self.assertEqual(argv[0], 'omp')
            self.assertIn('--no-tools', argv)
            self.assertIn('--no-prewalk', argv)
            self.assertNotIn('shell', kwargs)
            overlay = Path(argv[argv.index('--config') + 1])
            self.assertEqual(json.loads(overlay.read_text()), writing.POLICY)
            return subprocess.CompletedProcess(argv, code, stdout=stream() if stdout is None else stdout, stderr=stderr)
        before = (self.source.read_bytes(), self.source.stat().st_mtime_ns)
        result = writing.run(self.ach, 'fixture-contest', self.request, runner)
        self.assertEqual(before, (self.source.read_bytes(), self.source.stat().st_mtime_ns))
        self.assertEqual(len(calls), 1)
        self.assertEqual(self.calls, ['contract', 'show'])
        return result, self.folder / '.private/writing' / self.request['run_id']

    def test_hydrogen_candidate_is_bound_to_model_inputs_and_output_but_needs_review(self):
        result, directory = self.execute()
        self.assertEqual(result['code'], 'candidate_generated')
        self.assertEqual(result['observed_models'], [MODEL])
        self.assertTrue(result['review_required'])
        self.assertFalse(result['adopted'])
        self.assertTrue(writing.check(directory)['verified'])
        (directory / 'candidate.md').write_text('changed after model execution')
        self.assertFalse(writing.check(directory)['verified'])

    def test_allowed_draft_models_and_edit_models_do_not_overlap(self):
        for model in ('fixture/claude-opus-5-5', 'fixture/gpt-6-astra'):
            self.assertTrue(writing.model_allowed('draft', model, self.entry['gate']['writing_models']['draft']))
            self.assertFalse(writing.model_allowed('edit', model, [MODEL]))
        self.assertTrue(writing.model_allowed('edit', MODEL, [MODEL]))
        for model in (MODEL, 'fixture/gpt-6-sol', 'fixture/gemini-carbon', '@task', 'fixture/*'):
            self.assertFalse(writing.model_allowed('draft', model, self.entry['gate']['writing_models']['draft']))
        self.assertFalse(writing.model_allowed('edit', MODEL), 'missing policy cannot authorize a model')

    def test_wrong_model_and_self_claims_never_count_as_hydrogen_execution(self):
        result, directory = self.execute(stream('fixture/claude-sonnet', 'Hydrogen wrote this'))
        self.assertEqual(result['code'], 'unexpected_model')
        self.assertFalse((directory / 'candidate.md').exists())
        self.assertFalse(writing.check(directory)['verified'])

    def test_catalog_entry_and_zero_exit_without_execution_evidence_are_not_success(self):
        result, directory = self.execute(json.dumps({'models': [{'id': 'gemini-4-hydrogen'}]}))
        self.assertEqual(result['code'], 'completion_unverified')
        self.assertEqual(result['availability'], 'unverified')
        self.assertFalse((directory / 'candidate.md').exists())

    def test_known_provider_blocks_do_not_trigger_retries_or_candidate_adoption(self):
        for error, expected in [('USAGE_PRICING_REQUIRED', 'pricing_required'),
                                ('HTTP 402 Insufficient credits', 'insufficient_credits')]:
            self.request['run_id'] = str(uuid.uuid4())
            self.calls.clear()
            result, directory = self.execute('', error, 1)
            self.assertEqual(result['code'], expected)
            self.assertEqual(result['availability'], 'blocked')
            self.assertFalse((directory / 'candidate.md').exists())

    def test_completed_error_message_is_not_work_even_with_exit_zero(self):
        result, directory = self.execute(stream(text='USAGE_PRICING_REQUIRED', stop='error'))
        self.assertEqual(result['code'], 'pricing_required')
        self.assertFalse((directory / 'candidate.md').exists())

    def test_partial_or_multiple_attempts_are_not_accepted(self):
        for data in [stream(ended=False), stream(stop='length'), stream() + '\n' + stream()]:
            checked, candidate = writing.evidence(data, '', 0, MODEL)
            self.assertNotEqual(checked['code'], 'candidate_generated')
            self.assertIsNone(candidate)
        self.assertIsNone(writing.evidence(stream(), '', None, MODEL)[1])
        self.assertIsNone(writing.evidence(stream(), '', False, MODEL)[1])

    def test_same_run_id_cannot_be_replayed(self):
        _, directory = self.execute()
        with self.assertRaisesRegex(ValueError, 'run_already_started'):
            writing.run(self.ach, 'fixture-contest', self.request, lambda *a, **k: self.fail('replayed'))
        self.assertTrue(writing.check(directory)['verified'])

    def test_submitted_or_wrong_stage_work_is_refused_before_output_or_inference(self):
        for state, submissions in [('submitted', [{}]), ('running', [{}]), ('awaiting_approval', [])]:
            self.entry.update(state=state, submissions=submissions)
            with self.assertRaisesRegex(ValueError, 'writing_requires_unsubmitted_running'):
                writing.run(self.ach, 'fixture-contest', self.request, lambda *a, **k: self.fail('executed'))
        self.assertFalse((self.folder / '.private').exists())

    def test_path_escape_and_symlink_inputs_are_refused(self):
        for source in ['../outside.md', 'link.md']:
            if source == 'link.md':
                (self.folder / source).symlink_to(self.source)
            self.request['source'] = source
            with self.assertRaises(ValueError):
                writing.run(self.ach, 'fixture-contest', self.request, lambda *a, **k: self.fail('executed'))
        self.assertFalse((self.folder / '.private').exists())

    def test_timeout_is_unknown_and_never_replayed(self):
        def timeout(*args, **kwargs):
            raise subprocess.TimeoutExpired('omp', 600)
        result = writing.run(self.ach, 'fixture-contest', self.request, timeout)
        self.assertEqual(result['code'], 'execution_unknown')
        with self.assertRaisesRegex(ValueError, 'run_already_started'):
            writing.run(self.ach, 'fixture-contest', self.request, timeout)

    def test_tampered_event_evidence_or_policy_is_rejected(self):
        _, directory = self.execute()
        (directory / 'omp-policy.json').write_text('{"retry":{"modelFallback":true}}')
        self.assertFalse(writing.check(directory)['verified'])

    def test_interrupted_dispatch_is_unknown_and_record_blocks_replay(self):
        def interrupted(*args, **kwargs):
            raise KeyboardInterrupt()
        with self.assertRaises(KeyboardInterrupt):
            writing.run(self.ach, 'fixture-contest', self.request, interrupted)
        directory = self.folder / '.private/writing' / self.request['run_id']
        self.assertEqual(writing.check(directory)['code'], 'execution_unknown')
        with self.assertRaisesRegex(ValueError, 'run_already_started'):
            writing.run(self.ach, 'fixture-contest', self.request, interrupted)


if __name__ == '__main__':
    unittest.main()
