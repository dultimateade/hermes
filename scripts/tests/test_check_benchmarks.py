import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from scripts import check_benchmarks


class LoadThresholdsTests(unittest.TestCase):
    def test_rejects_empty_threshold_map(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "thresholds.json"
            path.write_text(
                json.dumps(
                    {
                        "contract": "example",
                        "default_max_regression_pct": 10,
                        "thresholds": {},
                    }
                ),
                encoding="utf-8",
            )

            with self.assertRaisesRegex(ValueError, "non-empty"):
                check_benchmarks.load_thresholds(str(path))

    def test_rejects_entry_without_a_limit(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "thresholds.json"
            path.write_text(
                json.dumps(
                    {
                        "contract": "example",
                        "default_max_regression_pct": 10,
                        "thresholds": {"benchmark": {"description": "no limit"}},
                    }
                ),
                encoding="utf-8",
            )

            with self.assertRaisesRegex(ValueError, "max_time_ns"):
                check_benchmarks.load_thresholds(str(path))

    def test_rejects_missing_file(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "missing.json"
            with self.assertRaisesRegex(ValueError, "does not exist"):
                check_benchmarks.load_thresholds(str(path))


if __name__ == "__main__":
    unittest.main()
