"""Compute a shared release version from Cargo and published mainline tags."""
import os
from pathlib import Path
import re
import subprocess
import tomllib


def git(*args):
    return subprocess.check_output(["git", *args], text=True, encoding="utf-8").strip()


def bump(base, subjects, major=False):
    a, b, c = map(int, base.split("."))
    if major:
        return f"{a+1}.0.0"
    if any(re.match(r"feat(?:\([^)]+\))?!?: ", s) for s in subjects):
        return f"{a}.{b+1}.0"
    return f"{a}.{b}.{c+1}"


def plan():
    tags = [t for t in git("tag", "--list", "v*", "--sort=-version:refname").splitlines()
            if re.fullmatch(r"v\d+\.\d+\.\d+", t)]
    previous = tags[0] if tags else ""
    version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
    current = False
    if previous:
        current = git("rev-list", "-1", previous) == git("rev-parse", "HEAD")
        if current:
            version = previous[1:]
        else:
            if os.environ.get("GITHUB_REF") == "refs/heads/main":
                subprocess.run(["git", "merge-base", "--is-ancestor", previous, "HEAD"], check=True)
            messages = git("log", "--format=%s", f"{previous}..HEAD").splitlines()
            major = git("show", "-s", "--format=%(trailers:key=Release-As,valueonly)", "HEAD")
            version = bump(previous[1:], messages, major.lower() == "major")
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Expected a numeric Cargo version")
    return dict(version=version, code=git("rev-list", "--first-parent", "--count", "HEAD"),
                previous=previous, current=str(current).lower())


if __name__ == "__main__":
    result = plan()
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
        for key, value in result.items():
            print(f"{key}={value}", file=out)
    print(result)
