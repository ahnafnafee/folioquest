"""Independent page-by-page reference for the local FolioQuest corpus tests."""
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import argparse
import json
import re

import fitz

CAPTION = re.compile(
    r"^\s*(fig(?:ure)?\.?|table)\s+([a-z]?\d+(?:\.\d+)*[a-z]?|[ivxlcdm]+)"
    r"(?:\s*[:.—–-](?!\d)|\s*$)", re.I | re.M)


def scan(job):
    row, dest = job
    output = dest / f"{row['id']}.json"
    fitz.TOOLS.mupdf_display_errors(False)
    fitz.TOOLS.mupdf_display_warnings(False)
    result = {"id": row["id"], "sha256": row["sha256"], "pages": []}
    try:
        with fitz.open(row["path"]) as doc:
            for n in range(len(doc)):
                info = {"page": n + 1}
                result["pages"].append(info)
                try:
                    page = doc[n]
                    text = page.get_text()
                    scale = 640 / max(page.rect.width, page.rect.height)
                    image = page.get_pixmap(matrix=fitz.Matrix(scale, scale), alpha=False, colorspace=fitz.csGRAY)
                    ink = image.samples.translate(INK).count(1) / (image.width * image.height)
                    info.update(ink=ink, chars=len("".join(text.split())),
                                captions=[("table" if kind.lower() == "table" else "figure") + " " + number.lower()
                                          for kind, number in CAPTION.findall(text)])
                except Exception as exc:
                    info["error"] = type(exc).__name__
    except Exception as exc:
        result["error"] = type(exc).__name__
    output.write_text(json.dumps(result), encoding="utf8")
    return len(result["pages"])


INK = bytes(int(i < 235) for i in range(256))

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=Path, default=Path("target/corpus/manifest.json"))
    parser.add_argument("--out", type=Path, default=Path("target/corpus/reference"))
    parser.add_argument("--workers", type=int, default=6)
    args = parser.parse_args()
    rows = json.loads(args.manifest.read_text(encoding="utf8"))
    args.out.mkdir(parents=True, exist_ok=True)
    with ProcessPoolExecutor(args.workers) as pool:
        print(sum(pool.map(scan, ((r, args.out) for r in rows))), "pages compared with MuPDF")
