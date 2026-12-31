"""landing.py <adapter image>: a download added with no category lands below the data folder and is there after the container is made anew."""
import base64, hashlib, http.cookiejar, http.server, json, os, pathlib, re, secrets, socketserver, subprocess, sys, tempfile, threading, time, tomllib, urllib.parse, urllib.request

ADAPTER = sys.argv[1]
HERE = pathlib.Path(tempfile.mkdtemp())
SERVICE = next(one for one in tomllib.loads(pathlib.Path("plugin.toml").read_text())["service"] if one["id"] == "qbittorrent")
IMAGE = f"{SERVICE['image']}@{SERVICE['digest']}"
STARTING = pathlib.Path("config/qbittorrent/qBittorrent/qBittorrent.conf")
LOOKS_WITHIN = 150
NAME, WORD = "landing", secrets.token_hex(16)
FIRST, SECOND = "first.bin", "second.bin"
NET = "landing"
wrong = []


def docker(*what): return subprocess.run(["docker", *what], capture_output=True, text=True)


def verdict(what, good, seen=""):
    print("ok  " if good else "FAIL", what, seen, flush=True)
    if not good: wrong.append(what)


def until(what, seconds):
    """What `what` answers once it answers anything, asked for `seconds`."""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        try:
            if came := what(): return came
        except (OSError, ValueError, KeyError): pass
        time.sleep(2)
    return None


def ask(url, data=None, headers=None, opener=urllib.request.build_opener()):
    with opener.open(urllib.request.Request(url, data=data, headers=headers or {}), timeout=20) as answer: return answer.read().decode("utf-8", "replace")


def gateway():
    """Where a container of the network finds this machine."""
    docker("network", "create", NET)
    return docker("network", "inspect", "-f", "{{(index .IPAM.Config 0).Gateway}}", NET).stdout.strip()


HOST = gateway()


class Threads(socketserver.ThreadingMixIn, socketserver.TCPServer): allow_reuse_address = daemon_threads = True


class Web(http.server.BaseHTTPRequestHandler):
    """Every torrent's file, as a web seed serves it."""
    def log_message(self, *_):
        """Nothing is said of each request."""
    def do_HEAD(self): self.do_GET()
    def do_GET(self):
        body = PAYLOADS[self.path.strip("/")]
        ranged = re.match(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
        a, b = (int(ranged[1]), min(int(ranged[2] or len(body)), len(body) - 1)) if ranged else (0, len(body) - 1)
        self.send_response(206 if ranged else 200)
        self.send_header("Content-Length", str(b - a + 1))
        if ranged: self.send_header("Content-Range", f"bytes {a}-{b}/{len(body)}")
        self.end_headers()
        if self.command == "GET": self.wfile.write(body[a:b + 1])


def bencode(value):
    if isinstance(value, int): return b"i%de" % value
    if isinstance(value, str): value = value.encode()
    if isinstance(value, bytes): return b"%d:%s" % (len(value), value)
    return b"d" + b"".join(bencode(key) + bencode(value[key]) for key in sorted(value)) + b"e"


def torrent(title):
    body, piece = PAYLOADS[title], 1 << 18
    pieces = b"".join(hashlib.sha1(body[at:at + piece], usedforsecurity=False).digest() for at in range(0, len(body), piece))
    return bencode({"info": {"name": title, "length": len(body), "piece length": piece, "pieces": pieces}, "url-list": urllib.parse.urlunsplit(("http", f"{HOST}:18080", title, "", ""))})


PAYLOADS = {title: os.urandom(2_000_000) for title in (FIRST, SECOND)}
SERVED = Web, 18080


BELOW = {"save_path": "/data/downloads/complete", "temp_path": "/data/downloads/incomplete"}
WAS = {"save_path": "/downloads", "temp_path": "/downloads/incomplete"}
OLD = [("SavePath=/data/downloads/complete", "SavePath=/downloads/"), ("TempPath=/data/downloads/incomplete", "TempPath=/downloads/incomplete/")]
CHOSEN = [("SavePath=/data/downloads/complete", "SavePath=/data/mine"), ("TempPath=/data/downloads/incomplete", "TempPath=/data/unfinished")]


def filled(text):
    salt = os.urandom(16); key = hashlib.pbkdf2_hmac("sha512", WORD.encode(), salt, 100_000, 64)
    held = f"@ByteArray({base64.b64encode(salt).decode()}:{base64.b64encode(key).decode()})"
    return text.replace("{{secret:upstream-password|pbkdf2}}", held).replace("{{secret:upstream-username}}", NAME)


class Stand:
    """One service started as lemonfiber starts it, over its starting file with `changed` replaced in it."""
    def __init__(self, name, port, changed=()):
        self.name, self.port = name, port
        self.config, self.data, self.keys = (HERE / name / one for one in ("config", "data", "adapter"))
        for one in (self.config, self.data, self.keys): one.mkdir(parents=True)
        text = filled(STARTING.read_text())
        for old, new in changed:
            if old not in text: raise SystemExit(f"the starting file holds no {old!r}")
            text = text.replace(old, new)
        at = self.config / "qBittorrent/qBittorrent.conf"; at.parent.mkdir(parents=True, exist_ok=True); at.write_text(text)
        self.start()

    def start(self):
        docker("rm", "-f", self.name)
        done = docker("run", "-d", "--name", self.name, "--network", NET, "-p", f"127.0.0.1:{self.port}:8081", "-e", f"PUID={os.getuid()}", "-e", f"PGID={os.getgid()}", "-e", "WEBUI_PORT=8081", "-v", f"{self.config}:/config", "-v", f"{self.data}:/data", IMAGE)
        if done.returncode: raise SystemExit(done.stderr)
        if not until(self.folders, 120): raise SystemExit(f"{self.name} did not answer")

    def adapted(self):
        """The adapter in front of it, as lemonfiber runs it."""
        (self.keys / "lemonfiber.key").write_text(secrets.token_hex(16)); (self.keys / "upstream.json").write_text(json.dumps({"username": NAME, "password": WORD}))
        docker("run", "-d", "--name", f"{self.name}-adapter", "--network", f"container:{self.name}", "--user", f"{os.getuid()}:{os.getgid()}", "--read-only", "--cap-drop", "ALL", "-v", f"{self.keys}:/config:ro", ADAPTER, "--upstream", "http://127.0.0.1:8081")

    def holds(self, title):
        """Every place below the service's mounts that holds `title` whole."""
        return sorted(str(one.relative_to(HERE / self.name)) for one in (HERE / self.name).rglob("*") if one.is_file() and one.stat().st_size == len(PAYLOADS[title]) and one.read_bytes() == PAYLOADS[title])

    def asked(self, path, data=None, headers=None):
        opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
        its = {"Host": "127.0.0.1:8081", "Referer": "http://127.0.0.1:8081"}; at = f"http://127.0.0.1:{self.port}/api/v2"
        ask(f"{at}/auth/login", urllib.parse.urlencode({"username": NAME, "password": WORD}).encode(), its, opener)
        return ask(at + path, data, {**(headers or {}), **its}, opener)

    def folders(self):
        held = json.loads(self.asked("/app/preferences")); return {one: held[one].rstrip("/") for one in ("save_path", "temp_path")}

    def add(self, title):
        body = b'--landing\r\nContent-Disposition: form-data; name="torrents"; filename="one.torrent"\r\nContent-Type: application/x-bittorrent\r\n\r\n' + torrent(title) + b"\r\n--landing--\r\n"
        self.asked("/torrents/add", body, {"Content-Type": "multipart/form-data; boundary=landing"})

    def finished(self, title): return any(one["name"] == title and one["progress"] == 1 for one in json.loads(self.asked("/torrents/info")))


def main():
    handler, port = SERVED
    threading.Thread(target=Threads(("0.0.0.0", port), handler).serve_forever, daemon=True).start()

    fresh = Stand("landing-fresh", 31001)
    verdict("a new install names folders below the data folder", fresh.folders() == BELOW, fresh.folders())
    fresh.add(FIRST)
    landed = until(lambda: fresh.finished(FIRST) and fresh.holds(FIRST), 120)
    verdict("a download with no category lands in the data folder", bool(landed) and all(one.startswith("data/downloads/complete/") for one in landed), landed)
    fresh.start()
    verdict("it is there after the container is made anew", bool(landed) and fresh.holds(FIRST) == landed, fresh.holds(FIRST))

    held = Stand("landing-held", 31002, OLD)
    verdict("an earlier install names the folders it was set up with", held.folders() == WAS, held.folders())
    held.adapted()
    verdict("the adapter changes them", until(lambda: held.folders() == BELOW, LOOKS_WITHIN), held.folders())
    held.add(SECOND)
    landed = until(lambda: held.finished(SECOND) and held.holds(SECOND), 120)
    verdict("what is added after that lands in the data folder", bool(landed) and all(one.startswith("data/downloads/complete/") for one in landed), landed)

    chosen = Stand("landing-chosen", 31003, CHOSEN)
    picked = chosen.folders()
    chosen.adapted(); time.sleep(LOOKS_WITHIN)
    verdict("a folder somebody chose is left alone", chosen.folders() == picked and picked != BELOW, chosen.folders())
    verdict("the adapter ran all that time", docker("inspect", "-f", "{{.State.Running}}", "landing-chosen-adapter").stdout.strip() == "true")


try: main()
finally:
    for one in ("fresh", "held", "chosen"):
        if wrong: print(docker("logs", "--tail", "40", f"landing-{one}-adapter").stderr.replace(WORD, "<withheld>"))
        docker("rm", "-f", f"landing-{one}-adapter", f"landing-{one}")
    docker("network", "rm", NET)
sys.exit(1 if wrong else 0)
