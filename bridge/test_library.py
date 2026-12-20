import http.client
import json
from pathlib import Path
import secrets
import tempfile
import threading
import unittest
from unittest.mock import patch
import hashlib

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

    def fetch(self, path="/v1/papers", good=True, method="GET"):
        c = http.client.HTTPConnection(*self.s.server_address, timeout=5)
        try:
            headers = {"Authorization": "Bearer " + self.s.secret.decode()} if good else {}
            c.request(method, path, headers=headers)
            r = c.getresponse()
            return r.status, r.read()
        finally:
            c.close()

    def test_access(self):
        self.assertEqual(self.fetch(good=False)[0], 401)
        self.assertEqual(self.fetch(method="POST")[0], 501)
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


if __name__ == "__main__":
    unittest.main()
