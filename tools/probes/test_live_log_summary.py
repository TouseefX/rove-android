import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("live_log_summary", Path(__file__).with_name("live-log-summary.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class LiveLogSummaryTests(unittest.TestCase):
    def test_parses_only_timing_windows_and_keeps_missing_sections_distinct(self):
        lines = [
            "unrelated frame=999",
            module.PREFIX + " frame=60.0 dstep_players_chat=16.0 pc_chat_scan=0.4",
            module.PREFIX + " frame=80.0 dstep_players_chat=20.0",
            module.PREFIX + " malformed",
        ]
        count, stats = module.summary(lines)
        self.assertEqual(count, 2)
        self.assertEqual(stats["frame"], (2, 70.0, 80.0))
        self.assertEqual(stats["dstep_players_chat"], (2, 18.0, 20.0))
        self.assertEqual(stats["pc_chat_scan"], (1, 0.4, 0.4))

    def test_empty(self):
        self.assertEqual(module.summary(["no timing here"]), (0, {}))


if __name__ == "__main__":
    unittest.main()
