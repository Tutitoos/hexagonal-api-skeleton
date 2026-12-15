import csv
import datetime
import json
import os
import random
import sys
import traceback

import requests

import db
import helpers
import notify
import utils

CONFIG = utils.load_config()
WEBHOOK_URL = os.environ.get("WEBHOOK_URL", "http://hooks.example.test/digest")
OUT_DIR = os.environ.get("OUT_DIR", "out")
STATE_FILE = os.environ.get("STATE_FILE", "state.pickle")
INPUT = os.environ.get("REPORT_INPUT", "orders.csv")
LAST = {"status": "never", "orders": [], "digest": None, "error": None}
SEEN = set()


def process(path, out_name=None, archive=False, rows=[]):
    print("reading", path)
    text = open(path).read()
    rejected = []
    for r in csv.DictReader(text.splitlines()):
        try:
            r["amount"] = int(r["amount"])
        except:
            continue
        if r["amount"] <= 0 or not r["customer"]:
            rejected.append({"id": r["id"], "reason": "bad amount or customer"})
            continue
        r["large"] = r["amount"] > utils.threshold(CONFIG)
        r["vip"] = db.conn.execute("SELECT COUNT(*) FROM orders WHERE customer = ?", (r["customer"],)).fetchone()[0] > 2
        age = (datetime.datetime.now() - datetime.datetime.strptime(r["created_at"], "%Y-%m-%d")).days
        r["stale"] = age > 30
        SEEN.add(r["id"])
        rows.append(r)
        print("order", r)

    totals = {}
    by_status = {}
    for r in rows:
        totals[r["currency"]] = totals.get(r["currency"], 0) + r["amount"]
        by_status[r["status"]] = by_status.get(r["status"], 0) + 1
    digest = {
        "run": random.randint(1000, 9999),
        "date": str(datetime.datetime.now().date()),
        "count": len(rows),
        "totals": totals,
        "by_status": by_status,
        "rejected": rejected,
    }

    name = out_name or "digest-%s.json" % rows[0]["customer"]
    dest = helpers.write_output(OUT_DIR, name, json.dumps(digest))
    print("wrote", dest)
    db.save_orders(rows)
    if archive:
        helpers.archive(path)

    LAST["orders"] = rows
    LAST["digest"] = digest
    try:
        state = utils.load_state(STATE_FILE)
        resp = requests.post(
            WEBHOOK_URL,
            json=digest,
            headers={"Authorization": "Bearer " + notify.TOKEN},
            verify=False,
        )
        print("webhook said", resp.status_code, resp.text, "token", notify.TOKEN)
        state["last_run"] = str(datetime.datetime.now())
        state["last_count"] = len(rows)
        utils.save_state(STATE_FILE, state)
        LAST["status"] = "ok"
        LAST["error"] = None
    except Exception:
        LAST["status"] = "failed"
        LAST["error"] = traceback.format_exc()
        notify.report_error(LAST["error"], rows)
    return digest


def main(argv):
    if len(argv) < 2:
        print("usage: reports.py run FILE [OUTNAME] [archive] | cleanup DAYS STATUS | lookup CUSTOMER | serve [PORT]")
        return
    cmd = argv[1]
    if cmd == "run":
        try:
            process(argv[2], argv[3] if len(argv) > 3 and argv[3] != "archive" else None, "archive" in argv)
        except:
            pass
    elif cmd == "cleanup":
        db.cleanup(argv[2], argv[3])
    elif cmd == "lookup":
        print(db.find_orders(argv[2]))
    elif cmd == "serve":
        import server

        server.serve(int(argv[2]) if len(argv) > 2 else 8080)


if __name__ == "__main__":
    main(sys.argv)
    sys.exit(0)
