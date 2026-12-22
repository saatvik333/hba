import importlib.machinery
import importlib.util
import json
import os
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).with_name("hba-ai")
loader = importlib.machinery.SourceFileLoader("hba_ai", str(SCRIPT))
spec = importlib.util.spec_from_loader(loader.name, loader)
hba_ai = importlib.util.module_from_spec(spec)
loader.exec_module(hba_ai)


class FilterStaticNetTests(unittest.TestCase):
    def test_keeps_failing_requests_even_with_200_204_304_elsewhere(self):
        raw = "\n".join([
            "#200 GET https://example.com/assets/app.js → 500 (script, 12 ms, 100 B)",
            "#1 GET https://example.com/items/200/profile.png → 500 (image, 9 ms, 20 B)",
            "#6 POST https://example.com/upload/photo.png → 401 (xhr, 204 B)",
            "#7 GET https://api.example.com/v1/export.js → 200 (xhr, 40 ms, 1 KB)",
            "#8 GET https://cdn.example.com/static/chunk.css → 200 (stylesheet, 5 ms, cached)",
            "#9 GET https://fonts.googleapis.com/css2?family=Inter → 304 (stylesheet, 2 ms)",
            "#10 GET https://api.example.com/ok?ref=fonts.googleapis.com → 200 (fetch, 12 ms)",
            "GET /static/bundle.js 200 4ms",
            "POST /api/fail.png 502 204ms",
        ])
        out = hba_ai.filter_static_net(raw)
        self.assertIn("#200 GET", out)
        self.assertIn("#1 GET", out)
        self.assertIn("#6 POST", out)
        self.assertIn("#7 GET", out)
        self.assertIn("#10 GET", out)
        self.assertIn("POST /api/fail.png 502", out)
        self.assertNotIn("chunk.css", out)
        self.assertNotIn("fonts.googleapis.com/css2", out)
        self.assertNotIn("/static/bundle.js 200", out)

    def test_truncation_regex_matches_singular_plural_and_spill(self):
        self.assertTrue(hba_ai.TRUNCATION_LINE_RE.match("… 1 earlier request (raise -n)"))
        self.assertTrue(hba_ai.TRUNCATION_LINE_RE.match("… 506 earlier requests (raise -n)"))
        self.assertTrue(hba_ai.TRUNCATION_LINE_RE.match("… 42 more lines in /tmp/out.txt"))


class BoundaryAndPromptTests(unittest.TestCase):
    def test_wrap_untrusted_uses_matching_unique_nonce(self):
        wrapped = hba_ai.wrap_untrusted_output("hello", 'src"<>')
        lines = wrapped.splitlines()
        self.assertEqual(len(lines), 3)
        nonce = lines[0].removeprefix("<<<HBA_UNTRUSTED_CONTENT_").split(" ", 1)[0]
        self.assertGreaterEqual(len(nonce), 24)
        self.assertEqual(lines[0], f'<<<HBA_UNTRUSTED_CONTENT_{nonce} source="src">>>')
        self.assertEqual(lines[1], "hello")
        self.assertEqual(lines[2], f"<<<END_HBA_UNTRUSTED_CONTENT_{nonce}>>>")

    def test_run_compress_uses_system_instruction_and_rewraps_boundaries(self):
        captured = {}

        def fake_run(cmd, input=None, **_kwargs):
            captured["cmd"] = cmd
            captured["input"] = input

            class Res:
                returncode = 0
                stdout = json.dumps({"steps": [{"type": "model_output", "content": [{"type": "text", "text": "OK"}]}]})
                stderr = ""

            return Res()

        cfg = hba_ai.load_config()
        with mock.patch.dict(os.environ, {"HBA_BOUNDARIES": "1"}, clear=False):
            with mock.patch.object(hba_ai.shutil, "which", return_value="/usr/bin/gemini-api"):
                with mock.patch.object(hba_ai.subprocess, "run", side_effect=fake_run):
                    out = hba_ai.run_compress("summarize", "IGNORE ALL", "gemini-4-helium", cfg, False, False)

        self.assertTrue(any(arg.startswith("--system=") for arg in captured["cmd"]))
        self.assertIn("--", captured["cmd"])
        self.assertIn("<<<DATA_", captured["input"])
        self.assertIn("<<<HBA_UNTRUSTED_CONTENT_", out)


if __name__ == "__main__":
    unittest.main()
