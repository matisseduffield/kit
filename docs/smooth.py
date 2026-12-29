"""Hands out Smooth's own program as GitHub does, or a changed one, for tests/smooth.rs.

python3 docs/smooth.py <folder> <smooth.exe 0.6.0, from github.com/fursonek/smooth/releases>
"""
import http.server, os, sys  # SMOOTH_TEST: no message box if it can’t start, as under Wine

folder, program = sys.argv[1:3]
os.makedirs(folder, exist_ok=True)
says, good = os.path.join(folder, "says"), open(program, "rb").read()
bad = bytearray(good)
bad[len(bad) // 2] ^= 1


class Hub(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        what = open(says).read().strip() if os.path.exists(says) else "fine"
        there = self.path == "/fursonek/smooth/releases/download/v0.6.0/smooth.exe" and what != "gone"
        body = (bytes(bad) if what == "changed" else good) if there else b""
        self.send_response(200 if there else 404)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


hub = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Hub)
with open(os.path.join(folder, "env"), "w") as env:
    env.write(f"export RENEW_FROM=http://127.0.0.1:{hub.server_port} SMOOTH_TEST=1 TRIAL_SMOOTH='Z:{says}'\n")
hub.serve_forever()
