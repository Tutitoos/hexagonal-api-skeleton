import json
import os
import traceback
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import parse_qs, urlparse

import reports

TOKEN = os.environ.get("STATUS_TOKEN", "letmein-2021")


class Handler(BaseHTTPRequestHandler):
    def send(self, code, body):
        data = json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        url = urlparse(self.path)
        if url.path == "/health":
            self.send(200, {"ok": True})
        elif url.path == "/status":
            s = reports.LAST
            self.send(
                200,
                {
                    "status": s["status"],
                    "healthy": s["status"] == "ok",
                    "digest": s["digest"],
                    "orders": s["orders"],
                    "error": s["error"],
                },
            )
        elif url.path == "/run":
            q = parse_qs(url.query)
            token = q.get("token", [self.headers.get("X-Token", "")])[0]
            if token == TOKEN:
                try:
                    reports.process(reports.INPUT)
                    self.send(200, {"ok": True})
                except Exception:
                    self.send(500, {"error": traceback.format_exc()})
            else:
                self.send(403, {"error": "bad token " + token})
        else:
            self.send(404, {"error": "not found"})


def serve(port):
    print("listening on", port, "token", TOKEN)
    HTTPServer(("", port), Handler).serve_forever()
