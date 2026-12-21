import http.client
import json
from pathlib import Path
import secrets
import tempfile
import threading
import unittest
from unittest.mock import patch
import hashlib
import os
import shutil
import subprocess
import sys
import time
from queue import Queue

import library as lib


class BridgeTest(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.root = Path(t.name).resolve()
        self.state = self.root / "profile" / "FolioQuest"
        state_patch = patch.object(lib, "STATE", self.state)
        state_patch.start()
        self.addCleanup(state_patch.stop)
        self.s = lib.ThreadingHTTPServer(("127.0.0.1", 0), lib.Handler)
        self.s.library = self.root
        self.s.secret = secrets.token_urlsafe(32).encode()
        threading.Thread(target=self.s.serve_forever, args=(0.01,), daemon=True).start()
        self.addCleanup(self.s.server_close)
        self.addCleanup(self.s.shutdown)

    def test_health_is_authenticated_and_does_not_scan_library(self):
        with patch.object(lib, "papers", side_effect=AssertionError):
            self.assertEqual(self.fetch("/health", False)[0], 401)
            status, body = self.fetch("/health")
            self.assertEqual(status, 200)
            self.assertEqual(json.loads(body), {"ok": True})

    def fetch(self, path="/v1/papers", good=True, method="GET", body=None):
        c = http.client.HTTPConnection(*self.s.server_address, timeout=5)
        try:
            headers = {"Authorization": "Bearer " + self.s.secret.decode()} if good else {}
            c.request(method, path, body=body, headers=headers)
            r = c.getresponse()
            return r.status, r.read()
        finally:
            c.close()

    def test_sync_opened_only_and_merge(self):
        path = self.root / "Study α.pdf"
        path.write_bytes(b"%PDF-1 test")
        (self.root / "Not opened.pdf").write_bytes(b"%PDF-2")
        ident = hashlib.sha256(path.name.encode()).hexdigest()
        url = "/v1/sync/" + ident
        key = lib.paper_key(path, lib.file_version(path.stat()))
        sync = self.state / "sync"
        first = json.loads(self.fetch("/v1/sync")[1])
        self.assertEqual(first["papers"], [])
        progress = dict(at=10, page=0, pos=3, text="Study α")
        mark = dict(**progress, kind="sticky", quote="α", body="Example", deleted=False, start=6)
        pc = dict(key=key, name=path.name, progress=progress, marks={"pc": mark})
        (sync / f"{key}.pc.json").write_text(json.dumps(pc), encoding="utf-8")
        index = json.loads(self.fetch("/v1/sync")[1])
        self.assertEqual(index["library"], first["library"])
        self.assertEqual(index["papers"], [dict(id=ident, key=key, title=path.stem, updated=10)])
        def post(data):
            return self.fetch(url, method="POST", body=json.dumps(data))
        mobile = dict(key=key, name="../other", progress=dict(progress, at=8), marks={"phone": mark})
        status, value = post(mobile)
        self.assertEqual(status, 200)
        state = json.loads(value)
        self.assertEqual(state["progress"], progress)
        self.assertEqual(state["name"], path.name)
        self.assertEqual(state["marks"], {"phone": mark, "pc": mark})
        recent = sync / "phone-recent.json"
        self.assertFalse(recent.exists())
        update = dict(mobile, progress=dict(progress, at=20, page=2),
                      marks={"pc": dict(mark, at=25, deleted=True)})
        self.assertEqual(post(update)[0], 200)
        state = json.loads(post(mobile)[1])
        self.assertEqual(state["progress"]["at"], 20)
        self.assertTrue(state["marks"]["pc"]["deleted"])
        self.assertEqual(state["marks"]["phone"], mark)
        self.assertEqual(json.loads(recent.read_bytes()), [dict(name=path.name, key=key, at=20, page=2)])
        self.assertEqual(json.loads(self.fetch("/v1/sync")[1])["papers"][0]["updated"], 25)
        path.write_bytes(b"%PDF-1 changed")
        self.assertEqual(post(update)[0], 409)
        self.assertFalse(json.loads(self.fetch("/v1/sync")[1])["papers"])

    def test_sync_access_and_validation(self):
        url = "/v1/sync/" + "0"*64
        self.assertEqual(self.fetch("/v1/sync", False)[0], 401)
        self.assertEqual(self.fetch(url, False, "POST", "{}")[0], 401)
        self.s.paused = threading.Event()
        self.s.paused.set()
        self.assertEqual(self.fetch("/v1/sync")[0], 423)
        self.assertEqual(self.fetch(url, True, "POST", "{}")[0], 423)
        self.s.paused.clear()
        for invalid in ("[]", "broken", '{"key":"../"}'):
            self.assertEqual(self.fetch(url, True, "POST", invalid)[0], 400)
        self.assertFalse((self.state / "sync").exists())

    def test_access(self):
        self.assertEqual(self.fetch(good=False)[0], 401)
        self.assertEqual(self.fetch(method="POST")[0], 501)
        for path, method in [("/v1/providers", "GET"), ("/v1/explain", "POST")]:
            self.assertEqual(self.fetch(path, False, method)[0], 401)
            self.assertEqual(self.fetch(path, True, method)[0], 403)
        for suffix in ("/../file.pdf", "/%2e%2e%2fsecret", "/file.pdf", "?path=secret"):
            self.assertEqual(self.fetch("/v1/papers" + suffix)[0], 404)
        secret = self.s.secret
        self.s.secret = b"new"
        self.assertEqual(self.fetch()[0], 200)
        self.s.secret = secret

    def test_files(self):
        pdf = b"%PDF-1.6\n" + b"z" * 500000
        (self.root / "10. Other.pdf").write_bytes(b"text")
        (self.root / "2. Résumé.PDF").write_bytes(pdf)
        (self.root / "note.txt").write_text("private")
        (self.root / "inner").mkdir()
        (self.root / "inner" / "hidden.pdf").write_bytes(pdf)
        code, data = self.fetch()
        self.assertEqual(code, 200)
        files = json.loads(data)["papers"]
        self.assertEqual([f["title"] for f in files], ["2. Résumé", "10. Other"])
        self.assertEqual(files[0]["size"], len(pdf))
        url = "/v1/papers/" + files[0]["id"]
        self.assertEqual(self.fetch(url, False)[0], 401)
        self.assertEqual(self.fetch(url), (200, pdf))
        self.assertEqual(self.fetch("/v1/papers/" + files[1]["id"])[0], 415)
        (self.root / "2. Résumé.PDF").unlink()
        self.assertEqual(self.fetch(url)[0], 404)

    def test_link(self):
        p = self.root / "another.txt"
        p.write_bytes(b"%PDF-1.5")
        try:
            (self.root / "link.pdf").symlink_to(p)
        except OSError:
            self.skipTest("Creating Windows symlinks requires Developer Mode")
        self.assertEqual(json.loads(self.fetch()[1])["papers"], [])

    def test_metadata(self):
        name = "003. Example.pdf"
        (self.root / name).write_bytes(b"%PDF-1")
        base = self.root / "_kb_build" / "paper_library"
        index = base / "index" / "citations.json"
        index.parent.mkdir(parents=True)
        fallback = {"author": "Alice", "year": 1999, "venue": "Journal", "private": "secret"}
        (base / "verified-citations.json").write_text(json.dumps({name: fallback}))
        index.write_text(json.dumps({"papers": {name: {"title": "Indexed", "year": 2001}}}))
        digest = hashlib.sha256(json.dumps({"root": str(self.root)}, sort_keys=True).encode()).hexdigest()[:12]
        preview = self.state.parent / "Paper Library Preview" / digest / "index" / "citations.json"
        preview.parent.mkdir(parents=True)
        preview.write_text(json.dumps({"papers": {name: {"title": "Latest", "path": "secret"}}}))
        item = json.loads(self.fetch()[1])["papers"][0]
        self.assertEqual(item, {"id": item["id"], "title": "003. Example", "size": 6,
                               "citation_title": "Latest", "author": "Alice", "year": 2001,
                               "number": 3, "venue": "Journal"})
        preview.write_text("not valid json")
        self.assertEqual(json.loads(self.fetch()[1])["papers"][0]["citation_title"], "Indexed")
        index.write_bytes(b" " * lib.CITATION_LIMIT + b"{}")
        self.assertEqual(json.loads(self.fetch()[1])["papers"][0]["year"], 1999)
        self.assertEqual(lib.citation_fields({"year": True, "title": "/private/path",
            "author": "a" * 333, "venue": ["bad"]}), {"author": "a" * 256})

    def test_metadata_links(self):
        (self.root / "File.pdf").touch()
        base = self.root / "_kb_build" / "paper_library"
        base.mkdir(parents=True)
        (self.root / "citations.json").write_text(json.dumps({"papers": {"File.pdf": {"title": "secret"}}}))
        try:
            (base / "index").symlink_to(self.root, target_is_directory=True)
            (base / "verified-citations.json").symlink_to(self.root / "citations.json")
        except OSError:
            self.skipTest("Creating Windows symlinks requires Developer Mode")
        item = json.loads(self.fetch()[1])["papers"][0]
        self.assertEqual(set(item), {"id", "title", "size"})

    def test_addresses(self):
        self.assertEqual(lib.trusted_address("100.64.0.1"), "100.64.0.1")
        for value in ("0.0.0.0", "127.0.0.1", "192.168.1.1", "100.128.0.1", ""):
            with self.assertRaises(ValueError):
                lib.trusted_address(value)

    def test_routes(self):
        url = "https://fq-" + "a"*24 + ".demo.opentunnel.xyz"
        self.assertEqual(lib.route_url(url), url)
        for label in ("-demo", "demo-", "x" * 64):
            with self.assertRaises(ValueError):
                lib.route_url(url.replace(".demo.", f".{label}."))
        for value in (url.replace("https", "http"), url + ".invalid", url + "/extra"):
            with self.assertRaises(ValueError):
                lib.route_url(value)
        with self.assertRaises(ValueError):
            lib.LocalServer(("0.0.0.0", 0), lib.Handler)

    def test_pairing(self):
        path = self.root / "test.dpapi"
        first = lib.token(path)
        self.assertTrue(first == lib.token(path))
        self.assertTrue(first not in path.read_bytes())
        self.assertTrue(first != lib.token(path, rotate=True))

    def test_qr(self):
        try:
            image = lib.qr_image("http://100.64.0.1:47836#synthetic")
        except ImportError:
            self.skipTest("Optional QR dependencies absent")
        self.assertGreater(image.width, 100)


class EmbeddedTest(unittest.TestCase):
    """A copied worker can only load this test's synthetic Node sidecar."""
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.pdf = self.root / "Papers Ω"
        self.pdf.mkdir()
        (self.pdf / "sample.pdf").write_bytes(b"%PDF-1.7 test")
        self.script = self.root / "library.py"
        shutil.copyfile(lib.__file__, self.script)
        self.env = dict(os.environ, LOCALAPPDATA=str(self.root))
        (self.root / "opentunnel.mjs").write_text("""
import fs from "node:fs"
const mode = process.env.FQ_FIXTURE
fs.writeFileSync("port", process.argv[2])
if (mode !== "wait") {
  console.log(mode === "invalid" ? "untrusted provider error" :
    "https://fq-123456789abcdef012345678.test.opentunnel.xyz")
}
process.stdin.on("end", () => fs.writeFileSync("closed","yes"))
process.stdin.resume()
if (mode === "disconnect") setTimeout(() => process.exit(1), 600)
""")

    def start(self, mode="normal", folder=None, catalog=None):
        if mode != "bad-folder" and not shutil.which("node.exe"):
            self.skipTest("Node.js is required for simulated OpenTunnel sessions")
        self.env["FQ_FIXTURE"] = mode
        worker = subprocess.Popen(
            [sys.executable, "-u", str(self.script), "--embedded"],
            cwd=self.root, env=self.env, stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.addCleanup(self.cleanup_worker, worker)
        value = str(folder or self.pdf)
        if catalog is not None:
            value = {"folder": value, "providers": catalog}
        worker.stdin.write((json.dumps(value, ensure_ascii=False)+"\n").encode())
        worker.stdin.flush()
        return worker

    def cleanup_worker(self, worker):
        worker.stdin.close()
        try:
            worker.wait(timeout=6)
        except subprocess.TimeoutExpired:
            worker.kill()
            worker.wait()
        worker.stdout.close()
        worker.stderr.close()

    def wait_port(self):
        for _ in range(200):
            path = self.root / "port"
            if path.exists() and path.stat().st_size:
                return int(path.read_text())
            time.sleep(0.025)
        self.fail("Synthetic route did not start")

    def finish(self, worker, ready=False):
        self.assertEqual(worker.wait(timeout=7), 0)
        lines = worker.stdout.readlines()
        self.assertFalse(worker.stderr.read())
        self.assertEqual(len(lines), 0 if ready else 1)
        if not ready:
            data = json.loads(lines[0])
            self.assertEqual(set(data), {"error"})
            self.assertFalse("untrusted" in data["error"] or str(self.root) in data["error"])
            return data["error"]

    def test_ready_authenticated_read_and_stop(self):
        worker = self.start()
        port = self.wait_port()
        response = json.loads(worker.stdout.readline())
        self.assertEqual(set(response), {"link"})
        base, code = response["link"].split("#")
        self.assertTrue(lib.route_url(base) == base and len(code) == 43)
        def fetch(path, headers):
            c = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
            try:
                c.request("GET", path, headers=headers)
                r = c.getresponse()
                return r.status, r.read()
            finally:
                c.close()
        self.assertEqual(fetch("/v1/papers", {})[0], 401)
        headers = {"Authorization": "Bearer " + code}
        status, body = fetch("/v1/papers", headers)
        self.assertEqual(status, 200)
        ident = json.loads(body)["papers"][0]["id"]
        self.assertEqual(fetch("/v1/papers/" + ident, headers), (200, b"%PDF-1.7 test"))
        worker.stdin.write(b"stop\n")
        worker.stdin.flush()
        self.finish(worker, ready=True)
        self.assertTrue((self.root / "closed").exists())
        self.assertFalse((self.root / "FolioQuest" / "library-token.dpapi").exists())

    def test_bad_folder(self):
        self.finish(self.start("bad-folder", "relative"))
        self.assertFalse((self.root / "port").exists())

    def test_bad_url(self):
        self.finish(self.start("invalid"))

    def test_ready_parent_eof(self):
        worker = self.start()
        self.assertIn("link", json.loads(worker.stdout.readline()))
        worker.stdin.close()
        self.finish(worker, ready=True)

    def test_disconnected(self):
        worker = self.start("disconnect")
        self.assertIn("link", json.loads(worker.stdout.readline()))
        self.finish(worker, ready=True)

    def test_connecting_parent_eof(self):
        worker = self.start("wait")
        self.wait_port()
        worker.stdin.close()
        self.finish(worker)

    def test_connecting_stop(self):
        worker = self.start("wait")
        self.wait_port()
        worker.stdin.write(b"stop\r\n")
        worker.stdin.flush()
        self.finish(worker)

    def test_stop_launcher(self):
        worker = self.start()
        self.assertIn("link", json.loads(worker.stdout.readline()))
        subprocess.run([sys.executable, str(self.script), "--stop"], env=self.env, check=True)
        self.finish(worker, ready=True)

    def test_timeout(self):
        self.script.write_text(self.script.read_text(encoding="utf-8").replace(
            "CONNECT_TIMEOUT = 120", "CONNECT_TIMEOUT = 0.5"), encoding="utf-8")
        self.assertIn("timed out", self.finish(self.start("wait")))

    def share(self, enabled=True):
        self.catalog = {"providers": [{"id": "p0", "name": "Sample", "models": ["demo"]}],
                        "selected": {"id": "p0", "model": "demo"}}
        self.query = {"provider": "p0", "model": "demo", "task": 2, "prompt": "sample Ω"}
        self.worker = self.start(catalog=self.catalog if enabled else None)
        self.port = self.wait_port()
        self.headers = {"Authorization": "Bearer " + json.loads(
            self.worker.stdout.readline())["link"].split("#")[1]}

    def test_pause_and_resume_same_pairing(self):
        self.share()
        ident = self.call("/v1/papers")[1]["papers"][0]["id"]

        def control(line, status):
            self.worker.stdin.write(line + b"\n")
            self.worker.stdin.flush()
            for _ in range(100):
                if self.call("/health")[0] == status:
                    return
                time.sleep(0.02)
            self.fail("Bridge did not change state")

        control(b"pause", 423)
        self.assertEqual(self.call("/health", auth=False)[0], 401)
        for path in ("/v1/papers", "/v1/providers", "/v1/papers/" + ident):
            self.assertEqual(self.call(path)[0], 423)
        self.assertEqual(self.call(query=self.query)[0], 423)
        control(b"resume", 200)
        self.assertEqual(self.call("/v1/providers"), (200, self.catalog))
        self.assertEqual(self.call("/v1/papers")[1]["papers"][0]["id"], ident)

    def call(self, path="/v1/explain", query=None, auth=True):
        c = http.client.HTTPConnection("127.0.0.1", self.port, timeout=5)
        try:
            body = None if query is None else json.dumps(query).encode()
            c.request("GET" if body is None else "POST", path, body,
                      self.headers if auth else {})
            reply = c.getresponse()
            data = reply.read()
            return reply.status, json.loads(data) if data else None
        finally:
            c.close()

    def pending(self):
        output, messages = Queue(), Queue()
        def submit():
            try:
                output.put(self.call(query=self.query))
            except (OSError, http.client.HTTPException):
                output.put(None)
        threading.Thread(target=submit, daemon=True).start()
        threading.Thread(target=lambda: messages.put(self.worker.stdout.readline()), daemon=True).start()
        message = json.loads(messages.get(timeout=5))
        self.assertEqual(message["request"], self.query)
        self.assertIs(type(message["id"]), int)
        return message["id"], output

    def respond(self, ident, status, body):
        response = {"id": ident, "status": status, "body": body}
        self.worker.stdin.write((json.dumps(response)+"\n").encode())
        self.worker.stdin.flush()

    def stop(self):
        self.worker.stdin.write(b"stop\n")
        self.worker.stdin.flush()
        self.finish(self.worker, ready=True)

    def test_inference_disabled(self):
        self.share(False)
        self.assertEqual(self.call("/v1/providers")[0], 403)
        self.assertEqual(self.call(query=self.query)[0], 403)
        self.stop()

    def test_inference_validation_and_auth(self):
        self.share()
        self.assertEqual(self.call("/v1/providers", auth=False)[0], 401)
        self.assertEqual(self.call(query=self.query, auth=False)[0], 401)
        self.assertEqual(self.call("/v1/providers"), (200, self.catalog))
        for changes, code in [({"provider": "p1"}, 403), ({"model": "bad"}, 403),
                              ({"task": True}, 400), ({"task": 6}, 400),
                              ({"prompt": "a" * 420001}, 400), ({"url": "unused"}, 400)]:
            self.assertEqual(self.call(query=self.query | changes)[0], code)
        self.stop()

    def test_inference_multiplex(self):
        self.share()
        self.query["prompt"] *= 10000
        ident, result = self.pending()
        self.assertEqual(self.call(query=self.query)[0], 429)
        self.assertEqual(self.call("/v1/papers")[1]["papers"][0]["title"], "sample")
        self.respond(ident, 200, {"answer": "one Ω"})
        self.assertEqual(result.get(timeout=3), (200, {"answer": "one Ω"}))
        ident, result = self.pending()
        self.respond(ident, 503, {"error": "unavailable"})
        self.assertEqual(result.get(timeout=3), (503, {"error": "unavailable"}))
        ident, result = self.pending()
        self.respond(ident, 200, {"answer": "a" * 128001})
        self.assertEqual(result.get(timeout=3)[0], 502)
        self.stop()

    def test_stale_inference_reply(self):
        self.script.write_text(self.script.read_text(encoding="utf-8").replace(
            "INFERENCE_TIMEOUT = 160", "INFERENCE_TIMEOUT = 0.5"), encoding="utf-8")
        self.share()
        old, first = self.pending()
        self.assertEqual(first.get(timeout=3)[0], 504)
        current, second = self.pending()
        self.respond(old, 200, {"answer": "late"})
        self.respond(current, 200, {"answer": "current"})
        self.assertEqual(second.get(timeout=3), (200, {"answer": "current"}))
        self.stop()

    def test_inference_interrupted(self):
        self.share()
        self.pending()
        self.stop()


if __name__ == "__main__":
    unittest.main()
