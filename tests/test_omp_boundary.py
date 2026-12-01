"""Retired editing entrypoints must not execute an agent, including on failure."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class OmpBoundaryTests(unittest.TestCase):
    def test_legacy_polish_entrypoint_refuses_without_editing_or_fallback(self):
        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp)
            tools = home / 'bin'
            tools.mkdir()
            for name in ('agy', 'claude', 'codex', 'omp'):
                path = tools / name
                path.write_text('#!/bin/sh\nprintf invoked > "$PROBE"\n')
                path.chmod(0o755)
            source = home / 'baseline.md'
            source.write_text('untouched baseline\n')
            instruction = home / 'instructions.md'
            instruction.write_text('edit baseline.md\n')
            before = (source.read_bytes(), source.stat().st_mtime_ns)
            result = subprocess.run(['/bin/bash', str(ROOT / 'scripts/agy-polish.sh'),
                                     '--dir', str(home), '--instructions', str(instruction),
                                     '--files', str(source)], capture_output=True, text=True,
                                    env=dict(os.environ, PATH=str(tools), PROBE=str(home / 'called')))
            self.assertEqual(result.returncode, 2)
            self.assertIn('omp-only', result.stderr)
            self.assertFalse((home / 'called').exists())
            self.assertEqual((source.read_bytes(), source.stat().st_mtime_ns), before)


if __name__ == '__main__':
    unittest.main()
