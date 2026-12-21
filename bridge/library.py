"""Read-only PDFs, paired reading state and Windows pairing window."""
import base64
import ctypes
from collections import deque
from ctypes import wintypes
from functools import lru_cache
import hashlib
import hmac
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import ipaddress
import json
import os
from queue import Empty, Queue
from pathlib import Path
import re
import secrets
import shutil
import socket
import stat
import subprocess
import sys
import tempfile
import threading
import time


PORT = 47836
TAILNET = ipaddress.ip_network("100.64.0.0/10")
STATE = Path(os.environ["LOCALAPPDATA"]) / "FolioQuest"
KEY = STATE / "library-token.dpapi"
STOP = STATE / "library.stop"
CITATION_LIMIT = 2 * 1024 * 1024
REQUEST_LIMIT = 1_800_000
INFERENCE_TIMEOUT = 160
PIPE_LIMIT = 1_048_576


def trusted_address(value):
    addr = ipaddress.IPv4Address(value.strip())
    if addr not in TAILNET:
        raise ValueError("No Tailscale IPv4 address. Connect Tailscale and try again.")
    return str(addr)


def address():
    binary = Path(os.environ["ProgramFiles"]) / "Tailscale" / "tailscale.exe"
    value = subprocess.check_output(
        [binary, "ip", "-4"], timeout=8, creationflags=subprocess.CREATE_NO_WINDOW,
        text=True, stderr=subprocess.DEVNULL)
    return trusted_address(value)


def folder():
    prefs = json.loads((STATE / "preferences.json").read_text(encoding="utf-8-sig"))
    path = Path(prefs.get("library") or "")
    if not path.is_absolute() or not path.is_dir():
        raise ValueError("Choose a folder in FolioQuest Library first.")
    return path.resolve(strict=True)


class Blob(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("data", ctypes.c_void_p)]


def protect(data, decrypt=False):
    # Current-user DPAPI, no UI or machine-wide key.
    api = ctypes.windll.crypt32
    operation = api.CryptUnprotectData if decrypt else api.CryptProtectData
    buf = ctypes.create_string_buffer(data)
    source = Blob(len(data), ctypes.addressof(buf))
    out = Blob()
    if not operation(ctypes.byref(source), None, None, None, None, 1, ctypes.byref(out)):
        raise ctypes.WinError()
    try:
        return ctypes.string_at(out.data, out.size)
    finally:
        ctypes.windll.kernel32.LocalFree(ctypes.c_void_p(out.data))


def token(path, rotate=False):
    if rotate or not path.exists():
        temp = path.with_suffix(".new")
        temp.write_bytes(protect(secrets.token_urlsafe(32).encode("ascii")))
        temp.replace(path)
    value = protect(path.read_bytes(), True)
    if not re.fullmatch(rb"[a-zA-Z0-9_-]{43}", value):
        raise ValueError("Invalid pairing token.")
    return value


def qr_image(text):
    import qrcode
    qr = qrcode.QRCode(box_size=6, border=4)
    qr.add_data(text)
    return qr.make_image(fill_color="black", back_color="white").get_image()


def papers(root):
    entries = {}
    for path in root.iterdir():
        if path.suffix.lower() != ".pdf":
            continue
        try:
            info = path.lstat()
            # OneDrive cloud files can be reparse points without being symlinks.
            if not stat.S_ISREG(info.st_mode) or path.is_symlink() or path.is_junction():
                continue
            if path.resolve(strict=True) != path:
                continue
            ident = hashlib.sha256(path.name.encode("utf-8")).hexdigest()
            entries[ident] = (path, info)
        except (OSError, ValueError, RuntimeError):
            continue
    return entries


def citation_map(root, *parts):
    """Read only a known metadata file, checking each path component first."""
    try:
        path = root
        if root.is_symlink() or root.is_junction():
            return {}
        for part in parts:
            path = path / part
            info = path.lstat()
            if stat.S_ISLNK(info.st_mode) or path.is_junction():
                return {}
        if not stat.S_ISREG(info.st_mode) or info.st_size > CITATION_LIMIT:
            return {}
        with path.open("rb") as stream:
            if not os.path.samestat(info, os.fstat(stream.fileno())):
                return {}
            data = stream.read(CITATION_LIMIT + 1)
        if len(data) <= CITATION_LIMIT:
            value = json.loads(data.decode("utf-8-sig"))
            if isinstance(value, dict):
                return value
    except (OSError, ValueError, RecursionError):
        pass
    return {}


def citation_fields(row):
    fields = {}
    if isinstance(row, dict):
        for key, limit in (("title", 512), ("author", 256), ("venue", 256)):
            text = row.get(key)
            if isinstance(text, str):
                text = " ".join(text[:limit].split())
                if text and not re.search(r"[\\\x00-\x1f\ud800-\udfff]|^(?:/|file:)|[A-Za-z]:/", text):
                    fields["citation_title" if key == "title" else key] = text
        year = row.get("year")
        if type(year) is int and 1000 <= year <= 9999:
            fields["year"] = year
    return fields


def listing(entries):
    def order(pair):
        name = pair[1][0].name
        prefix = re.match(r"[0-9]{1,12}", name)
        return (int(prefix[0]) if prefix else float("inf"), name.casefold())

    if not entries:
        return b'{"papers":[]}'
    root = next(iter(entries.values()))[0].parent
    # The server already canonicalizes the selected root before enumerating entries.
    digest = hashlib.sha256(json.dumps({"root": str(root)}, sort_keys=True).encode()).hexdigest()[:12]
    local = ("_kb_build", "paper_library")
    sources = [
        citation_map(root, *local, "verified-citations.json"),
        citation_map(root, *local, "index", "citations.json").get("papers"),
        citation_map(STATE.parent, "Paper Library Preview", digest,
                     "index", "citations.json").get("papers"),
    ]
    result = []
    for ident, (path, info) in sorted(entries.items(), key=order):
        item = {"id": ident, "title": path.stem, "size": info.st_size}
        prefix = re.match(r"[0-9]{1,9}(?![0-9])", path.stem)
        if prefix:
            item["number"] = int(prefix[0])
        for records in sources:
            if isinstance(records, dict):
                item.update(citation_fields(records.get(path.name)))
        result.append(item)
    return json.dumps({"papers": result}).encode("utf-8")


class Inference:
    """The desktop supplies public labels and owns every provider connection."""
    def __init__(self, stopped):
        self.stopped = stopped
        self.catalog = None
        self.models = set()
        self.busy = threading.Lock()
        self.timestamps = deque()
        self.sequence = 0
        self.pending = None

    def configure(self, catalog):
        if not isinstance(catalog, dict) or set(catalog) != {"providers", "selected"}:
            raise ValueError("Invalid catalog")
        if not isinstance(catalog["providers"], list):
            raise ValueError("Invalid providers")
        selected = catalog["selected"]
        if not isinstance(selected, dict) or set(selected) != {"id", "model"} or not all(
                isinstance(v, str) for v in selected.values()):
            raise ValueError("Invalid selection")
        for provider in catalog["providers"]:
            if (not isinstance(provider, dict) or set(provider) != {"id", "name", "models"}
                    or not isinstance(provider["id"], str) or not provider["id"]
                    or not isinstance(provider["name"], str)
                    or not isinstance(provider["models"], list)):
                raise ValueError("Invalid provider")
            for name in provider["models"]:
                if not isinstance(name, str) or not name:
                    raise ValueError("Invalid model")
                self.models.add((provider["id"], name))
        self.catalog = catalog

    def deliver(self, line):
        pending = self.pending
        if pending is None:
            return
        try:
            data = json.loads(line.decode("utf-8"))
        except (ValueError, RecursionError):
            return
        if (not isinstance(data, dict) or type(data.get("id")) is not int
                or data["id"] != pending[0]):
            return
        status, body = data.get("status"), data.get("body")
        key = "answer" if status == 200 else "error"
        if (type(status) is not int or not (status == 200 or 400 <= status <= 599)
                or not isinstance(body, dict) or set(body) != {key}
                or not isinstance(body[key], str)
                or len(body[key].encode("utf-8", "surrogatepass")) > 128_000):
            status, body = 502, {"error": "Invalid response from the PC."}
        if pending[1].empty():
            pending[1].put((status, body))

    def forward(self, data):
        if (not isinstance(data, dict) or set(data) != {"provider", "model", "task", "prompt"}
                or type(data["task"]) is not int or not 0 <= data["task"] <= 5
                or any(not isinstance(data[k], str) for k in ("provider", "model", "prompt"))
                or not data["prompt"].strip() or len(data["prompt"]) > 420_000):
            return 400, {"error": "Invalid explanation request."}
        if (data["provider"], data["model"]) not in self.models:
            return 403, {"error": "Choose a model listed by the PC."}
        now = time.monotonic()
        while self.timestamps and now - self.timestamps[0] >= 60:
            self.timestamps.popleft()
        if len(self.timestamps) >= 12:
            return 429, {"error": "Too many requests. Try again in a minute."}
        self.timestamps.append(now)
        self.sequence += 1
        replies = Queue(maxsize=1)
        self.pending = (self.sequence, replies)
        try:
            frame = json.dumps({"id": self.sequence, "request": data},
                               separators=(",", ":"), ensure_ascii=False).encode("utf-8")
            # The handshake has finished and only this one request can write.
            remaining = memoryview(frame + b"\n")
            while remaining:
                remaining = remaining[os.write(sys.stdout.fileno(), remaining):]
            return replies.get(timeout=INFERENCE_TIMEOUT)
        except Empty:
            return 504, {"error": "The PC took too long to respond."}
        except OSError:
            self.stopped.set()
            return 503, {"error": "The PC disconnected."}
        finally:
            self.pending = None


SYNC_LOCK = threading.Lock()
SYNC_KEY = r"[A-Za-z0-9_-]{43}"


def file_version(info):
    return info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns, info.st_ctime_ns


@lru_cache(maxsize=1024)
def paper_key(path, version):
    # Only a paper with an existing replica or an explicit sync request is read.
    with path.open("rb") as stream:
        # Windows reports different timestamp precision via fstat and stat.
        if file_version(os.fstat(stream.fileno()))[:3] != version[:3] or b"%PDF-" not in stream.read(1024):
            raise ValueError
        stream.seek(0)
        digest = hashlib.file_digest(stream, "sha256").digest()
        if file_version(path.stat()) != version:
            raise ValueError
    return base64.urlsafe_b64encode(digest).rstrip(b"=").decode("ascii")


def validate_sync(data):
    def bounded(obj, key, limit):
        return type(obj.get(key)) is int and 0 <= obj[key] <= limit

    def position(p):
        return (isinstance(p, dict) and bounded(p, "at", 253402300799999)
                and bounded(p, "page", 1000000) and bounded(p, "pos", 1000000)
                and isinstance(p.get("text"), str))

    if (not isinstance(data, dict) or not isinstance(data.get("key"), str)
            or not re.fullmatch(SYNC_KEY, data["key"])
            or not isinstance(data.get("name", ""), str)
            or not position(data.get("progress"))
            or not isinstance(data.get("marks"), dict) or len(data["marks"]) > 10000):
        raise ValueError
    for ident, mark in data["marks"].items():
        if (not 0 < len(ident) <= 256 or not position(mark)
                or not isinstance(mark.get("deleted"), bool)
                or mark.get("kind") not in ("highlight", "bookmark", "comment", "sticky", "idea", "note")
                or not bounded(mark, "start", 10000000)
                or not isinstance(mark.get("quote"), str) or not isinstance(mark.get("body"), str)):
            raise ValueError
    return data


def read_replica(path):
    with path.open("rb") as stream:
        raw = stream.read(REQUEST_LIMIT + 1)
    if len(raw) > REQUEST_LIMIT:
        raise ValueError
    return validate_sync(json.loads(raw.decode("utf-8")))


def sync_index(root, entries):
    folder = STATE / "sync"
    folder.mkdir(parents=True, exist_ok=True)
    # Re-pairing can rotate the token without mixing up independent libraries.
    salt = folder / "installation"
    with SYNC_LOCK:
        if not salt.exists():
            salt.write_bytes(secrets.token_bytes(32))
        library = hashlib.sha256(salt.read_bytes() + str(root).encode()).hexdigest()
    opened = {}
    for replica in folder.glob("*.json"):
        match = re.fullmatch(f"({SYNC_KEY})[.](?:pc|phone)[.]json", replica.name)
        if not match:
            continue
        try:
            state = read_replica(replica)
            ident = hashlib.sha256(state["name"].encode()).hexdigest()
            if ident not in entries or state["key"] != match[1]:
                continue
            path, info = entries[ident]
            if paper_key(path, file_version(info)) != state["key"]:
                continue
            latest = max((m["at"] for m in state["marks"].values()), default=0)
            updated = max(latest, state["progress"]["at"])
            if ident not in opened or updated > opened[ident]["updated"]:
                opened[ident] = dict(id=ident, key=state["key"], title=path.stem, updated=updated)
        except (OSError, ValueError, RecursionError, KeyError):
            continue
    return {"library": library, "papers": sorted(opened.values(), key=lambda p: -p["updated"])}


def merge_sync(target, other):
    if target["key"] != other["key"]:
        raise ValueError
    if other["progress"]["at"] > target["progress"]["at"]:
        target["progress"] = other["progress"]
    for ident, mark in other["marks"].items():
        if ident not in target["marks"] or mark["at"] > target["marks"][ident]["at"]:
            target["marks"][ident] = mark
    return target


def atomic_save(path, payload):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        tmp = Path(f.name)
    try:
        tmp.write_bytes(payload)
        tmp.replace(path)
    finally:
        tmp.unlink(missing_ok=True)


def update_recent(folder, mobile):
    path = folder / "phone-recent.json"
    progress = mobile["progress"]
    entry = dict(name=mobile["name"], key=mobile["key"], at=progress["at"], page=progress["page"])
    try:
        rows = json.loads(path.read_text(encoding="utf-8"))
        rows = [r for r in rows if r["key"] != entry["key"]]
        rows = sorted(rows + [entry], key=lambda r: -r["at"])[:10]
    except (FileNotFoundError, KeyError, TypeError, ValueError, RecursionError):
        rows = [entry]
    atomic_save(path, json.dumps(rows).encode())


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def setup(self):
        self.request.settimeout(25)
        super().setup()

    def reply(self, code, length=0, mime="text/plain"):
        self.send_response(code)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(length))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()

    def authorized(self):
        auth = self.headers.get_all("Authorization", [])
        return len(auth) == 1 and hmac.compare_digest(
            auth[0].encode("latin-1"), b"Bearer " + self.server.secret)

    def paused(self):
        paused = getattr(self.server, "paused", None)
        return paused is not None and paused.is_set()

    def send_json(self, status, value):
        data = json.dumps(value, separators=(",", ":")).encode("ascii")
        self.reply(status, len(data), "application/json")
        self.wfile.write(data)

    def reject_post(self, status, message=None):
        # Closing with unread upload bytes can reset the connection on Windows
        # before Android receives the error. Drain only bounded, framed bodies.
        lengths = self.headers.get_all("Content-Length", [])
        if ("Transfer-Encoding" not in self.headers and len(lengths) == 1
                and re.fullmatch("[0-9]{1,10}", lengths[0])
                and int(lengths[0]) <= REQUEST_LIMIT):
            remaining = int(lengths[0])
            while remaining:
                chunk = self.rfile.read(min(65536, remaining))
                if not chunk:
                    break
                remaining -= len(chunk)
        if message:
            return self.send_json(status, {"error": message})
        self.reply(status)

    def sync_paper(self, ident, length):
        try:
            raw = self.rfile.read(length)
            if len(raw) != length:
                raise ValueError
            data = validate_sync(json.loads(raw.decode("utf-8")))
        except (ValueError, RecursionError):
            return self.reply(400)
        root = self.server.library
        try:
            if root.resolve(strict=True) != root:
                return self.reply(503)
            entry = papers(root).get(ident)
            if not entry:
                return self.reply(404)
            path, info = entry
            key = paper_key(path, file_version(info))
            if key != data["key"]:
                return self.reply(409)
            folder = STATE / "sync"
            folder.mkdir(parents=True, exist_ok=True)
            phone = folder / f"{key}.phone.json"
            pc = folder / f"{key}.pc.json"
            with SYNC_LOCK:
                prior = read_replica(phone) if phone.exists() else None
                desktop = read_replica(pc) if pc.exists() else None
                newest = max([0] + [x["progress"]["at"] for x in (prior, desktop) if x])
                mobile = merge_sync(prior, data) if prior else data
                mobile["name"] = path.name
                merged = merge_sync(desktop, mobile) if desktop else mobile
                merged["name"] = path.name
                payload = json.dumps(mobile, ensure_ascii=False, separators=(",", ":")).encode()
                reply = json.dumps(merged, ensure_ascii=False, separators=(",", ":")).encode()
                if max(len(payload), len(reply)) > REQUEST_LIMIT:
                    return self.reply(413)
                if self.paused():
                    return self.reply(423)
                if not phone.exists() or phone.read_bytes() != payload:
                    atomic_save(phone, payload)
                if mobile["progress"]["at"] > newest:
                    update_recent(folder, mobile)
        except (OSError, ValueError, RecursionError):
            return self.reply(503)
        if self.paused():
            return self.reply(423)
        self.reply(200, len(reply), "application/json")
        self.wfile.write(reply)

    def do_POST(self):
        sync = re.fullmatch(r"/v1/sync/([0-9a-f]{64})", self.path)
        if not sync and self.path != "/v1/explain":
            return self.reject_post(501)
        if not self.authorized():
            return self.reject_post(401)
        if self.paused():
            return self.reject_post(423)
        inference = getattr(self.server, "inference", None)
        if not sync and not inference:
            return self.reject_post(403, "PC explanations are off.")
        lengths = self.headers.get_all("Content-Length", [])
        if ("Transfer-Encoding" in self.headers or len(lengths) != 1
                or not re.fullmatch("[0-9]{1,10}", lengths[0])):
            return self.send_json(411, {"error": "Content length required."})
        length = int(lengths[0])
        if length > REQUEST_LIMIT:
            return self.send_json(413, {"error": "Choose a smaller context."})
        if sync:
            return self.sync_paper(sync[1], length)
        if not inference.busy.acquire(blocking=False):
            return self.reject_post(429, "Another explanation is pending.")
        try:
            raw = self.rfile.read(length)
            if len(raw) != length:
                raise ValueError
            if self.paused():
                return self.reply(423)
            response = inference.forward(json.loads(raw.decode("utf-8")))
        except (ValueError, RecursionError):
            response = 400, {"error": "Invalid JSON request."}
        finally:
            inference.busy.release()
        if self.paused():
            return self.reply(423)
        self.send_json(*response)

    def do_GET(self):
        if not self.authorized():
            return self.reply(401)
        if self.paused():
            return self.reply(423)
        if self.path == "/health":
            return self.send_json(200, {"ok": True})
        if self.path == "/v1/providers":
            inference = getattr(self.server, "inference", None)
            if not inference:
                return self.send_json(403, {"error": "PC explanations are off."})
            return self.send_json(200, inference.catalog)
        match = re.fullmatch(r"/v1/papers/([0-9a-f]{64})", self.path)
        if not match and self.path not in ("/v1/papers", "/v1/sync"):
            return self.reply(404)
        root = self.server.library
        try:
            if root.resolve(strict=True) != root:
                return self.reply(503)
            entries = papers(root)
            if self.path == "/v1/sync":
                index = sync_index(root, entries)
                if self.paused():
                    return self.reply(423)
                return self.send_json(200, index)
        except OSError:
            return self.reply(503)
        if not match:
            data = listing(entries)
            if self.paused():
                return self.reply(423)
            self.reply(200, len(data), "application/json")
            self.wfile.write(data)
            return
        entry = entries.get(match[1])
        if not entry:
            return self.reply(404)
        path, expected = entry
        try:
            stream = path.open("rb")
        except OSError:
            return self.reply(503)
        with stream:
            actual = os.fstat(stream.fileno())
            if not os.path.samestat(expected, actual) or not stat.S_ISREG(actual.st_mode):
                return self.reply(409)
            if b"%PDF-" not in stream.read(1024):
                return self.reply(415)
            stream.seek(0)
            if self.paused():
                return self.reply(423)
            self.reply(200, actual.st_size, "application/pdf")
            # Interrupt active downloads as well. A short body fails the
            # Content-Length check and the phone can retry after reopening.
            while chunk := stream.read(128 * 1024):
                if self.paused():
                    self.close_connection = True
                    return
                self.wfile.write(chunk)


class LibraryServer(ThreadingHTTPServer):
    allow_reuse_address = False

    def server_bind(self):
        trusted_address(self.server_address[0])
        self.socket.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
        super().server_bind()

    def verify_request(self, request, client_address):
        return ipaddress.IPv4Address(client_address[0]) in TAILNET

    def handle_error(self, request, client_address):
        # Never echo request data or a disconnected client's traceback.
        pass


class LocalServer(ThreadingHTTPServer):
    allow_reuse_address = False

    def server_bind(self):
        if self.server_address[0] != "127.0.0.1":
            raise ValueError("Loopback required")
        self.socket.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
        super().server_bind()

    def handle_error(self, request, client_address):
        pass


def route_url(value):
    # Use the same DNS label grammar as Android's pairing parser.
    label = r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?"
    if not re.fullmatch(r"https://fq-[a-f0-9]{24}\." + label + r"\.opentunnel\.xyz", value):
        raise ValueError("Unable to connect to OpenTunnel. Check Node 24 and internet access.")
    return value


def close_route(proc):
    proc.stdin.close()
    try:
        proc.wait(timeout=4)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
    proc.stdout.close()


def start_route(port):
    node = shutil.which("node.exe")
    if not node:
        raise ValueError("Install Node.js 24 to use OpenTunnel.")
    return subprocess.Popen(
        [node, str(Path(__file__).with_name("opentunnel.mjs")), str(port)],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        creationflags=subprocess.CREATE_NO_WINDOW, text=True, encoding="utf-8")


def connect_route(app, port):
    import tkinter as tk
    from tkinter import ttk
    proc = start_route(port)
    try:
        result = Queue()
        threading.Thread(target=lambda: result.put(proc.stdout.readline(256).strip()),
                         daemon=True).start()
        wait = tk.Toplevel(app)
        wait.title("FolioQuest")
        ttk.Label(wait, text="Connecting to OpenTunnel…", padding=20).pack()
        ttk.Button(wait, text="Cancel", command=wait.destroy).pack(pady=12)
        def poll():
            if not result.empty() or STOP.exists():
                wait.destroy()
            else:
                wait.after(150, poll)
        wait.after(150, poll)
        wait.after(120000, wait.destroy)
        app.wait_window(wait)
        if result.empty() or STOP.exists():
            raise ValueError("OpenTunnel connection cancelled or timed out.")
        return proc, route_url(result.get_nowait())
    except BaseException:
        close_route(proc)
        raise


CONNECT_TIMEOUT = 120


def read_control(fd, requests, stopped, inference, paused):
    # Raw pipe reads avoid holding Python's buffered stdin lock during shutdown.
    pending = bytearray()
    first = True
    try:
        while chunk := os.read(fd, 4096):
            pending += chunk
            while b"\n" in pending:
                line, pending = pending.split(b"\n", 1)
                if len(line) > PIPE_LIMIT:
                    return
                if first:
                    requests.put(line)
                    first = False
                elif line.strip() == b"pause":
                    paused.set()
                elif line.strip() == b"resume":
                    paused.clear()
                elif line.strip() == b"stop":
                    return
                else:
                    inference.deliver(line)
            if len(pending) > PIPE_LIMIT:
                return
    except OSError:
        pass
    finally:
        stopped.set()


def read_endpoint(proc, endpoints):
    try:
        endpoints.put(proc.stdout.readline(256).strip())
    except (OSError, ValueError):
        endpoints.put("")


def embedded():
    """Serve one session owned by the desktop process's input pipe."""
    server = proc = None
    ready = False
    stopped = threading.Event()
    paused = threading.Event()
    inference = Inference(stopped)
    requests, endpoints = Queue(), Queue()
    error = "Choose an accessible, absolute PDF library folder."

    def cancelled():
        return stopped.is_set() or STOP.exists()

    def receive(queue, seconds):
        deadline = time.monotonic() + seconds
        while not cancelled() and time.monotonic() < deadline:
            try:
                return queue.get(timeout=0.1)
            except Empty:
                if proc and proc.poll() is not None:
                    break
        return None

    try:
        STATE.mkdir(parents=True, exist_ok=True)
        STOP.unlink(missing_ok=True)
        threading.Thread(target=read_control, args=(sys.stdin.fileno(), requests, stopped, inference, paused),
                         daemon=True).start()
        line = receive(requests, 10)
        if line is None:
            return
        value = json.loads(line.decode("utf-8"))
        if isinstance(value, dict):
            if set(value) != {"folder", "providers"}:
                return
            error = "Invalid public model list. Restart phone sharing."
            inference.configure(value["providers"])
            value = value["folder"]
            error = "Choose an accessible, absolute PDF library folder."
        if not isinstance(value, str):
            return
        directory = Path(value)
        if not directory.is_absolute() or not directory.is_dir():
            return
        directory = directory.resolve(strict=True)
        if cancelled():
            return
        error = "Cannot start the local PDF server. Check Windows networking."
        server = LocalServer(("127.0.0.1", 0), Handler)
        server.library = directory
        server.paused = paused
        if inference.catalog is not None:
            server.inference = inference
        server.secret = secrets.token_urlsafe(32).encode("ascii")
        error = "Install Node.js 24 and keep opentunnel.mjs next to library.py."
        proc = start_route(server.server_port)
        error = "OpenTunnel could not connect. Check Node.js 24 and internet access."
        threading.Thread(target=read_endpoint, args=(proc, endpoints), daemon=True).start()
        endpoint = receive(endpoints, CONNECT_TIMEOUT)
        if cancelled():
            error = "OpenTunnel connection cancelled."
            return
        if endpoint is None or proc.poll() is not None:
            if proc.poll() is None:
                error = "OpenTunnel timed out. Check the connection and try again."
            return
        link = route_url(endpoint) + "#" + server.secret.decode("ascii")
        server.timeout = 0.15
        ready = True
        print(json.dumps({"link": link}, separators=(",", ":")), flush=True)
        while not cancelled() and proc.poll() is None:
            server.handle_request()
    except (OSError, ValueError, RuntimeError, RecursionError):
        # Never send exception details, file paths, or provider output to the UI.
        pass
    finally:
        if not ready:
            try:
                print(json.dumps({"error": error}, separators=(",", ":")), flush=True)
            except OSError:
                pass
        if server:
            server.server_close()
        if proc:
            close_route(proc)


def main():
    if sys.argv[1:] == ["--embedded"]:
        embedded()
        return
    if sys.argv[1:] == ["--stop"]:
        if STATE.exists():
            STOP.touch()
        return
    import tkinter as tk
    from tkinter import messagebox, ttk

    app = tk.Tk()
    app.withdraw()
    app.title("FolioQuest · Phone library")
    public = sys.argv[1:] == ["--opentunnel"]
    proc = None
    server = None
    try:
        directory = folder()
        if public:
            if not messagebox.askyesno("Start OpenTunnel?",
                f"Share the PDF library at {directory} through a public HTTPS address? "
                "Anyone with this session’s pairing code can browse and download papers "
                "until you stop sharing.", parent=app, default="no"):
                app.destroy()
                return
            server = LocalServer(("127.0.0.1", 0), Handler)
            server.secret = secrets.token_urlsafe(32).encode()
        else:
            host = address()
            server = LibraryServer((host, PORT), Handler)
            server.secret = token(KEY)
            base = f"http://{host}:{PORT}"
        STOP.unlink(missing_ok=True)
        server.library = directory
        if public:
            proc, base = connect_route(app, server.server_port)
    except Exception as exc:
        if server:
            server.server_close()
        messagebox.showerror("Cannot start phone library",
            str(exc) if public else f"{exc}\n\nCheck your FolioQuest Library folder, Tailscale and port {PORT}.", parent=app)
        app.destroy()
        return
    threading.Thread(target=server.serve_forever, args=(0.2,), daemon=True).start()
    frame = ttk.Frame(app, padding=24)
    frame.pack(fill="both", expand=True)
    ttk.Label(frame, text="Phone library is running", font=("Segoe UI", 18, "bold")).pack(anchor="w")
    if public:
        ttk.Label(frame, text="OpenTunnel · Public HTTPS · Pair again after restarting").pack(anchor="w")
    ttk.Label(frame, text=str(directory), wraplength=520).pack(anchor="w", pady=8)
    ttk.Label(frame, text="Pair only with your own devices. Keep this window open while browsing.").pack(anchor="w")
    ttk.Label(frame, text="Check this address on your phone after scanning", wraplength=520).pack(anchor="w", pady=(12, 0))
    ttk.Label(frame, text=base, wraplength=520).pack(anchor="w")
    pairing = tk.StringVar()
    entry = ttk.Entry(frame, width=78, state="readonly", textvariable=pairing)
    hint = ttk.Label(frame, text="On Android, open PC library → Scan QR.", wraplength=520)
    hint.pack(anchor="w", pady=(12, 4))
    image = ttk.Label(frame)
    image.pack()
    timer = None

    def hide():
        nonlocal timer
        if timer is not None:
            app.after_cancel(timer)
            timer = None
        image.configure(image="")
        image.photo = None
        entry.pack_forget()
        pairing.set("")
        toggle.configure(text="Show QR and code")

    def show():
        nonlocal timer
        if pairing.get():
            hide()
            return
        pairing.set(base + "#" + server.secret.decode("ascii"))
        entry.pack(before=image, fill="x", pady=8)
        try:
            from PIL import ImageTk
            image.photo = ImageTk.PhotoImage(qr_image(pairing.get()))
            image.configure(image=image.photo)
        except ImportError:
            entry.focus_set()
            entry.selection_range(0, "end")
        toggle.configure(text="Hide pairing code")
        timer = app.after(60000, hide)

    def rotate():
        if messagebox.askyesno("Replace pairing code?", "All phones will need to pair again."):
            server.secret = secrets.token_urlsafe(32).encode() if public else token(KEY, rotate=True)
            hide()

    def check_stop():
        if STOP.exists() or (proc and proc.poll() is not None):
            app.destroy()
        else:
            app.after(500, check_stop)

    toggle = ttk.Button(frame, command=show)
    toggle.pack(side="left")
    hide()
    ttk.Button(frame, text="Replace code", command=rotate).pack(side="left", padx=8)
    ttk.Button(frame, text="Stop sharing", command=app.destroy).pack(side="right")
    app.deiconify()
    check_stop()
    try:
        app.mainloop()
    finally:
        server.shutdown()
        server.server_close()
        if proc:
            close_route(proc)


if __name__ == "__main__":
    main()
