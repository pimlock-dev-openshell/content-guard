# SPDX-FileCopyrightText: Copyright (c) 2025-2026 NVIDIA CORPORATION & AFFILIATES. All rights reserved.
# SPDX-License-Identifier: Apache-2.0

"""Test upstream for the content guard compatibility check.

GET /clean and GET /sensitive return fixed bodies. POST /inspect reports
whether the request body still contained a guarded term when it arrived,
without echoing the body back.
"""

import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

TERM = b"prototype-secret"


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        bodies = {
            "/clean": b"ordinary public text",
            "/sensitive": b"contains prototype-secret and internal-only",
        }
        self.reply(200 if self.path in bodies else 404, bodies.get(self.path, b"not found"))

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(length)
        if self.path != "/inspect":
            self.reply(404, b"not found")
            return
        self.reply(200, b"upstream saw term" if TERM in body else b"upstream saw no term")

    def reply(self, status, body):
        self.send_response(status)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


port = int(sys.argv[1]) if len(sys.argv) > 1 else 18081
with ThreadingHTTPServer(("0.0.0.0", port), Handler) as server:
    print(f"content guard test upstream listening on 0.0.0.0:{port}", flush=True)
    server.serve_forever()
