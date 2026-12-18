"""Policy checks. The smoke run separately checks real binaries and their output."""
from copy import deepcopy
import unittest

from benchmark import compare, summary


class PerformancePolicy(unittest.TestCase):
    def setUp(self):
        self.baseline = {
            "suiteVersion": 1, "inputsSha256": "inputs", "host": {"cpu": "test"},
            "profile": "release", "repetitions": 7,
            "workloads": {"check": {
                "first": {"ms": 90, "rssBytes": 1024},
                "repeated": [{"ms": n, "rssBytes": 512} for n in range(1, 8)],
            }},
        }
        self.candidate = deepcopy(self.baseline)

    def test_first_run_is_separate_and_peak_includes_it(self):
        row = summary(self.baseline["workloads"]["check"])
        self.assertEqual(row, {"medianMs": 4, "p95Ms": 7, "peakBytes": 1024})
        self.assertEqual(compare(self.baseline, self.candidate), [])

    def test_both_thresholds_and_stale_summaries(self):
        data = self.candidate["workloads"]["check"]
        data["medianMs"] = 1
        for sample in data["repeated"]:
            sample["ms"] = 11
        self.assertEqual(compare(self.baseline, self.candidate), [])
        for sample in data["repeated"]:
            sample["ms"] = 12
        data["first"]["rssBytes"] = 6 * 1024 * 1024
        self.assertEqual(compare(self.baseline, self.candidate),
                         ["check median time", "check peak RSS"])

    def test_mismatched_environment_or_sample_counts_fail(self):
        for key in ["host", "inputsSha256", "suiteVersion", "repetitions", "profile", "workloads"]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                compare(self.baseline, dict(self.candidate, **{key: {}}))
        self.candidate["workloads"]["check"]["repeated"].pop()
        with self.assertRaises(ValueError):
            compare(self.baseline, self.candidate)

    def test_invalid_samples_and_smoke_reference_fail(self):
        sample = self.candidate["workloads"]["check"]["repeated"][0]
        sample["ms"] = float("nan")
        with self.assertRaises(ValueError):
            compare(self.baseline, self.candidate)
        smoke = dict(self.baseline, profile="smoke", repetitions=1)
        with self.assertRaises(ValueError):
            compare(smoke, smoke)


if __name__ == "__main__":
    unittest.main()
