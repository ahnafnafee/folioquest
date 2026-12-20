"""Summarize native checks locally. No text or filenames enter the aggregate report."""
from collections import Counter
import csv
import json
from pathlib import Path
import re

ROOT = Path("target/corpus")
ANDROID = Path("Android/build/corpus/results.jsonl")
INVALID = re.compile(r"[\ufffd\uff00\uE000-\uF8FF\x01-\x08\x0e-\x1f]")
MOJIBAKE = re.compile(r"[a-zA-Z\]]Ð[a-zA-Z]|\[\d+±\d+\]")


def read(path):
    return json.loads(path.read_text(encoding="utf8"))


def review(win, ref, counts):
    issues = []
    counts["windows_pages"] += 1
    if win["w"] <= 0 or win["h"] <= 0 or not win["passages"]:
        issues.append("render_or_parser_failure")
    if "error" in ref:
        issues.append("reference_error")
    elif win["ink"] == 0 and ref["ink"] > 0.001:
        issues.append("unexpected_blank")
    elif win["ink"] == 0 and ref["ink"] == 0:
        issues.append("blank_in_both")
    elif abs(win["ink"] - ref["ink"]) > max(0.08, ref["ink"] * 0.55):
        issues.append("ink_difference")
    if not win["raw"].strip():
        issues.append("no_text_layer")
    elif len("".join(win["raw"].split())) < ref.get("chars", 0) * 0.65:
        issues.append("low_text_coverage")
    texts = [p["text"] for p in win["passages"]]
    counts["passages"] += len(texts)
    previews = win.get("printed", [])
    expected = sum(1 for p in win["passages"] if p["blank"] or INVALID.search(p["text"]))
    if len(previews) < expected or any(min(size) <= 0 for size in previews):
        issues.append("printed_preview_error")
    counts["printed_previews"] += len(previews)
    if any(INVALID.search(t) for t in texts):
        issues.append("unmapped_glyph")
    if any("�" in t or "\uff00" in t for t in texts):
        issues.append("replacement_character")
    if any(MOJIBAKE.search(t) for t in texts):
        issues.append("check_punctuation")
    labels = set()
    for fig in win["diagrams"]:
        counts["diagrams"] += 1
        labels.add(fig["label"].lower())
        if fig["error"] or not fig["w"] or not fig["h"]:
            issues.append("diagram_render_error")
        elif fig["fallback"]:
            counts["full_page_diagrams"] += 1
        if not 0 <= fig["at"] - win["start"] < len(texts):
            issues.append("invalid_figure_target")
    candidates = set(ref.get("captions", []))
    counts["candidate_labels"] += len(candidates)
    counts["matched_labels"] += len(candidates & labels)
    if candidates - labels:
        issues.append("check_caption")
    return issues


def main():
    rows = read(ROOT / "manifest.json")
    android = {}
    if ANDROID.is_file():
        for line in ANDROID.read_text(encoding="utf8").splitlines():
            record = json.loads(line)
            android[record["id"]] = record
    totals = Counter()
    totals["unique_files"] = len({r.get("sha256") for r in rows})
    inspect = {}
    with (ROOT / "coverage.csv").open("w", newline="", encoding="utf-8-sig") as dest, \
            (ROOT / "review.csv").open("w", newline="", encoding="utf-8-sig") as flags:
        coverage = csv.writer(dest)
        review_list = csv.writer(flags)
        coverage.writerow(["ID", "PDF", "Pages", "Windows rendered", "Android rendered",
                           "Android extracted", "Diagram links (Windows)", "Review flags"])
        review_list.writerow(["ID", "PDF", "Page", "Check"])
        for item in rows:
            i = item["id"]
            path = Path(item["path"]).as_uri()
            checks = Counter()
            samples = set()
            if item["pages"]:
                samples.add(1 + int(item["sha256"][:8], 16) % item["pages"])

            def mark(page, reason):
                checks[reason] += 1
                if page and reason in ("ink_difference", "check_caption", "no_text_layer",
                                        "replacement_character", "unexpected_blank", "low_text_coverage"):
                    samples.add(page)
                review_list.writerow([i, path, page, reason])

            ref = read(ROOT / "reference" / f"{i}.json")
            assert ref["sha256"] == item["sha256"], "Regenerate reference"
            if ref.get("error") or len(ref["pages"]) != item["pages"]:
                mark("", "reference_failed")
            totals["reference_pages"] += len(ref["pages"])
            wp = ROOT / "windows" / f"{i}.json"
            win = read(wp) if wp.exists() else {}
            if win.get("sha256", item["sha256"]) != item["sha256"]:
                win = {}
            if not win:
                mark("", "windows_pending")
            elif win.get("error") or len(win["pages"]) != item["pages"]:
                mark("", "windows_failed")
            before = totals["diagrams"]
            for page, reference in zip(win.get("pages", []), ref["pages"]):
                assert page["page"] == reference["page"]
                for reason in review(page, reference, totals):
                    mark(page["page"], reason)
            phone = android.get(i, {})
            if phone.get("sha256") != item["sha256"]:
                phone = {}
            if not phone:
                mark("", "android_pending")
            else:
                for metric in ["rendered", "extracted", "parsed", "empty", "links", "captionPages"]:
                    totals["android_" + metric] += phone[metric]
                for key in ("labelsChecked", "labelsWithCaption", "labelsWithDescription"):
                    totals["android_" + key] += phone.get(key, 0)
                blank = set(phone.get("blankPages", []))
                totals["android_blank_pages"] += len(blank)
                for page, chars in enumerate(phone.get("nonspace", []), 1):
                    reference = ref["pages"][page - 1]
                    if page in blank and reference.get("ink", 0) > 0.001:
                        mark(page, "android_unexpected_blank")
                    if chars is not None and chars < reference.get("chars", 0) * 0.65:
                        mark(page, "android_low_text_coverage")
                for error in phone["errors"]:
                    mark(error["page"], "android_" + error["stage"] + "_failure")
                if any(phone[k] != item["pages"] for k in ("rendered", "extracted", "parsed")):
                    mark("", "android_incomplete")
            inspect[i] = sorted(samples)
            totals.update(checks)
            totals["files"] += 1
            totals["pages"] += item["pages"]
            coverage.writerow([i, path, item["pages"], len(win.get("pages", [])), phone.get("rendered"),
                               phone.get("extracted"), totals["diagrams"] - before,
                               ", ".join(f"{k} ({v})" for k, v in checks.items())])
    (ROOT / "inspect.json").write_text(json.dumps(inspect), encoding="utf8")
    report = json.dumps(totals, indent=2, sort_keys=True)
    (ROOT / "summary.json").write_text(report, encoding="utf8")
    print(report)
    if any(totals[k] for k in totals if k.endswith(("_failed", "_failure", "_pending", "_incomplete", "_error"))
           or k in ("unexpected_blank", "android_unexpected_blank", "invalid_figure_target")):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
