import os

import requests

TOKEN = os.environ.get("WEBHOOK_TOKEN", "legacy-webhook-token-4f9c1d7a2b8e6035")
URL = os.environ.get("WEBHOOK_URL", "http://hooks.example.test/digest")


def report_error(trace, rows=[]):
    print("reporting error to", URL, "with token", TOKEN)
    try:
        requests.post(
            URL,
            json={"error": trace, "orders": rows},
            headers={"Authorization": "Bearer " + TOKEN},
            verify=False,
        )
    except:
        pass
