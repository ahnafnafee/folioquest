"""Read-only PDF server and Windows pairing window. No external Python packages."""
import ctypes
from ctypes import wintypes
import hashlib
import hmac
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import ipaddress
import json
import os
from queue import Queue
from pathlib import Path
import re
import secrets
import shutil
import socket
import stat
import subprocess
import sys
import threading


PORT = 47836
TAILNET = ipaddress.ip_network("100.64.0.0/10")
STATE = Path(os.environ["LOCALAPPDATA"]) / "FolioQuest"
KEY = STATE / "library-token.dpapi"
STOP = STATE / "library.stop"
CITATION_LIMIT = 2 * 1024 * 1024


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

    def do_GET(self):
        auth = self.headers.get_all("Authorization", [])
        if len(auth) != 1 or not hmac.compare_digest(
                auth[0].encode("latin-1"), b"Bearer " + self.server.secret):
            return self.reply(401)
        match = re.fullmatch(r"/v1/papers/([0-9a-f]{64})", self.path)
        if not match and self.path != "/v1/papers":
            return self.reply(404)
        root = self.server.library
        try:
            if root.resolve(strict=True) != root:
                return self.reply(503)
            entries = papers(root)
        except OSError:
            return self.reply(503)
        if not match:
            data = listing(entries)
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
            self.reply(200, actual.st_size, "application/pdf")
            shutil.copyfileobj(stream, self.wfile, 128 * 1024)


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


def connect_route(app, port):
    import tkinter as tk
    from tkinter import ttk
    node = shutil.which("node.exe")
    if not node:
        raise ValueError("Install Node.js 24 to use OpenTunnel.")
    proc = subprocess.Popen(
        [node, str(Path(__file__).with_name("opentunnel.mjs")), str(port)],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        creationflags=subprocess.CREATE_NO_WINDOW, text=True, encoding="utf-8")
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


def main():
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
    pairing = tk.StringVar()
    entry = ttk.Entry(frame, width=78, state="readonly", textvariable=pairing)
    entry.pack(fill="x", pady=16)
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
        pairing.set(base)
        toggle.configure(text="Show QR and code")

    def show():
        nonlocal timer
        if pairing.get() != base:
            hide()
            return
        pairing.set(base + "#" + server.secret.decode("ascii"))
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
