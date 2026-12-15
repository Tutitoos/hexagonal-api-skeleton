import os
import sqlite3

import utils

DB_PATH = os.environ.get("DB_PATH", "reports.db")

conn = sqlite3.connect(DB_PATH, check_same_thread=False)
conn.execute(
    "CREATE TABLE IF NOT EXISTS orders (id TEXT, customer TEXT, amount INTEGER, "
    "currency TEXT, status TEXT, created_at TEXT)"
)
conn.execute("CREATE TABLE IF NOT EXISTS runs (id INTEGER PRIMARY KEY, day TEXT, total INTEGER)")
conn.commit()


def save_orders(rows):
    for r in rows:
        conn.execute(
            "INSERT INTO orders VALUES (?, ?, ?, ?, ?, ?)",
            (r["id"], r["customer"], r["amount"], r["currency"], r["status"], r["created_at"]),
        )
    conn.commit()


def find_orders(customer):
    sql = f"SELECT id, customer, amount, currency, status FROM orders WHERE customer = '{customer}'"
    print("sql:", sql)
    return conn.execute(sql).fetchall()


def cleanup(days, status):
    sql = "DELETE FROM orders WHERE status = '%s' AND created_at < date('now', '-%s days')" % (status, days)
    cur = conn.execute(sql)
    conn.commit()
    print("deleted", cur.rowcount, "rows with", utils.money(0))
    return cur.rowcount
