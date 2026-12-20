"""Compare local original-page PNGs with independent MuPDF renders by region."""
import argparse
from concurrent.futures import ProcessPoolExecutor
import csv
import json
from pathlib import Path
import hashlib

import fitz
import numpy as np
from PIL import Image

ROOT = Path("target/corpus")


def tiles(rgb):
    # Compare darkness across a 24x24 grid. This tolerates differences in
    # font hinting and subpixel edges without ignoring large missing blocks.
    y, x = rgb.shape[:2]
    dy, dx = y // 24, x // 24
    if min(dx, dy) == 0:
        raise ValueError("page too small for a 24x24 grid")
    ink = 255 - rgb[:24 * dy, :24 * dx, :3].min(axis=2)
    return ink.reshape(24, dy, 24, dx).mean(axis=(1, 3))


def compare(job):
    record, pages = job
    out = []
    fitz.TOOLS.mupdf_display_warnings(False)
    fitz.TOOLS.mupdf_display_errors(False)
    with open(record["path"], "rb") as source:
        if hashlib.file_digest(source, "sha256").hexdigest() != record["sha256"]:
            raise ValueError("File changed")
    with fitz.open(record["path"]) as pdf:
        for n in pages:
            page = pdf[n - 1]
            with Image.open(ROOT / "originals" / f"{record['id']}-{n}.png") as src:
                w, h = src.size
                observed = tiles(np.asarray(src))
            scale = fitz.Matrix(w / page.rect.width, h / page.rect.height)
            pix = page.get_pixmap(matrix=scale, alpha=False)
            reference = tiles(np.frombuffer(pix.samples_mv, np.uint8).reshape(pix.height, pix.width, 3)[:h, :w])
            dark = reference > 6
            lost = int(((observed < 1) & dark).sum())
            difference = np.abs(reference - observed).mean()
            flag = lost >= 3 or difference > 8
            out.append((record["id"], n, w, h, round(difference, 3), lost, int(flag)))
    return out


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workers", type=int, default=5)
    args = parser.parse_args()
    requests = json.loads((ROOT / "inspect.json").read_text(encoding="utf8"))
    manifest = json.loads((ROOT / "manifest.json").read_text(encoding="utf8"))
    jobs = [(r, requests[str(r["id"])]) for r in manifest]
    with ProcessPoolExecutor(args.workers) as pool:
        results = [row for batch in pool.map(compare, jobs) for row in batch]
    with (ROOT / "originals.csv").open("w", newline="", encoding="utf8") as file:
        writer = csv.writer(file)
        writer.writerow(["ID", "Page", "Width", "Height", "Mean tile difference", "Missing tiles", "Inspect"])
        writer.writerows(results)
    print(len(results), "originals compared,", sum(r[-1] for r in results), "flagged for review")
