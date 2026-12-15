import os
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
TMP = tempfile.mkdtemp()
os.environ.update(
    DB_PATH=":memory:",
    OUT_DIR=TMP,
    STATE_FILE=os.path.join(TMP, "state.pickle"),
)

import reports  # noqa: E402


class ReportTest(unittest.TestCase):
    def test_digest(self):
        with mock.patch("reports.requests.post") as post:
            post.return_value.status_code = 200
            post.return_value.text = "ok"
            reports.process(os.path.join(HERE, "sample_orders.csv"))
        digest = post.call_args.kwargs["json"]
        self.assertEqual(digest["totals"], {"EUR": 2240, "USD": 80000})
        self.assertEqual(digest["by_status"], {"paid": 2, "pending": 1})
        self.assertEqual(len(digest["rejected"]), 2)


if __name__ == "__main__":
    unittest.main()
