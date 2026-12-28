"""A made-up GitHub with a made-up key, for tests/getting.rs. Needs openssl.

python3 docs/trial.py <folder> <Charge.exe of a version that says it has started> <a program that ends at once>
"""
import hashlib, http.server, json, os, subprocess, sys

folder, good, dies = sys.argv[1:4]
os.makedirs(folder, exist_ok=True)
key, latest = os.path.join(folder, "key.pem"), os.path.join(folder, "latest")
run = lambda *a, **k: subprocess.run(a, check=True, capture_output=True, **k).stdout
run("openssl", "ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", key)
public = run("openssl", "ec", "-in", key, "-pubout", "-outform", "DER")[-64:]
files = {}


def number(der, at):
    long = der[at + 1]
    return der[at + 2 : at + 2 + long].lstrip(b"\0").rjust(32, b"\0"), at + 2 + long


def release(version, program, comes=None):
    body = json.dumps({"app": "Charge", "version": version, "size": len(program), "sha256": hashlib.sha256(program).hexdigest(), "news": ["Knows more mice", "Quicker to open"]})
    der = run("openssl", "dgst", "-sha256", "-sign", key, input=f"renew 1\n{body}".encode())
    r, at = number(der, 2)
    s, _ = number(der, at)
    files[f"v{version}/update.txt"] = f"renew 1\n{(r + s).hex()}\n{body}".encode()
    files[f"v{version}/Charge.exe"] = comes or program


program = open(good, "rb").read()
changed = bytearray(program)
changed[len(changed) // 2] ^= 1
release("0.0.1", program)
release("0.4.0", program)
release("0.4.1", program)
release("0.4.2", open(dies, "rb").read())
release("0.4.3", program, bytes(changed))


class Hub(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        newest = open(latest).read().strip() if os.path.exists(latest) else "0.0.0"
        what = None
        if self.path.startswith("/matisseduffield/charge/releases/"):
            if "/releases/latest/download/" in self.path:
                self.send_response(302)
                self.send_header("Location", f"/matisseduffield/charge/releases/download/v{newest}/{self.path.rsplit('/', 1)[1]}")
                self.end_headers()
                return
            what = files.get(self.path.split("/releases/download/")[-1])
        self.send_response(200 if what else 404)
        self.send_header("Content-Length", str(len(what or b"")))
        self.end_headers()
        self.wfile.write(what or b"")

    def log_message(self, *_):
        pass


hub = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Hub)
with open(os.path.join(folder, "env"), "w") as env:
    env.write(f"export RENEW_FROM=http://127.0.0.1:{hub.server_port} RENEW_KEY={public.hex()} TRIAL_LATEST='{latest}'\n")
hub.serve_forever()
