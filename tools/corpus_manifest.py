"""Create a local, untracked PDF inventory for native reader checks."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path

import fitz


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--out", type=Path, default=Path("target/corpus"))
    parser.add_argument("--top-only", action="store_true")
    args = parser.parse_args()
    root = args.folder.resolve(strict=True)
    paths = sorted((p for p in root.rglob("*") if p.suffix.lower() == ".pdf" and p.is_file()),
                   key=lambda p: (p.parent != root, str(p).casefold()))
    if args.top_only:
        paths = [p for p in paths if p.parent == root]
    if not paths:
        parser.error("No PDFs found")
    args.out.mkdir(exist_ok=True, parents=True)
    rows = []
    for i, path in enumerate(paths, 1):
        row = dict(id=i, path=str(path), root=path.parent == root, pages=0)
        try:
            with path.open("rb") as f:
                row["sha256"] = hashlib.file_digest(f, "sha256").hexdigest()
            with fitz.open(path) as doc:
                row["pages"] = len(doc)
                if doc.needs_pass:
                    row["error"] = "Encrypted"
        except Exception as error:
            row["error"] = type(error).__name__
        rows.append(row)
    (args.out / "manifest.json").write_text(json.dumps(rows, ensure_ascii=False), encoding="utf8")
    for top in (True, False):
        group = [r for r in rows if r["root"] == top]
        print("Root" if top else "Nested", len(group), "files,", sum(r["pages"] for r in group),
              "pages,", Counter(r["error"] for r in group if "error" in r))
    print(len(set(r.get("sha256") for r in rows)), "unique hashes")


if __name__ == "__main__":
    main()
