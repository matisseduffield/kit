"""Hands out Terrace's own program as GitHub does, or a changed one, for tests/terrace.rs.

python3 docs/terrace.py <folder> <terrace.exe 1.1.0, from github.com/matisseduffield/terrace/releases>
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
        there = self.path == "/matisseduffield/terrace/releases/download/v1.1.0/terrace.exe" and what != "gone"
        body = (bytes(bad) if what == "changed" else good) if there else b""
        self.send_response(200 if there else 404)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


hub = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Hub)
with open(os.path.join(folder, "env"), "w") as env:
    env.write(f"export RENEW_FROM=http://127.0.0.1:{hub.server_port} SMOOTH_TEST=1 TRIAL_TERRACE='Z:{says}'\n")
hub.serve_forever()
