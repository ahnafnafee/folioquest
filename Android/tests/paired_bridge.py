"""Run with Python on Windows after a debug build. Uses only loopback and synthetic data."""
import json
import os
from pathlib import Path
import queue
import subprocess
import sys
import tempfile
import threading

android = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(android.parent / "bridge"))
from test_library import EmbeddedTest


def round_trip(java, cp):
    fixture = EmbeddedTest()
    fixture.setUp()
    try:
        fixture.share()
        proc = subprocess.Popen(
            [java, "-cp", cp, "app.folioquest.reader.PcModelsTest", str(fixture.port)],
            stdin=subprocess.PIPE,
        )
        try:
            link = "https://fixture.test.opentunnel.xyz#" + fixture.headers["Authorization"].split()[1]
            proc.stdin.write((link + "\n").encode())
            proc.stdin.close()
            messages = queue.Queue()
            threading.Thread(target=lambda: messages.put(fixture.worker.stdout.readline()), daemon=True).start()
            message = json.loads(messages.get(timeout=8))
            fixture.assertEqual(message["request"], fixture.query)
            fixture.respond(message["id"], 200, {"answer": "one Ω"})
            fixture.assertEqual(proc.wait(timeout=5), 0)
            fixture.stop()
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
    finally:
        fixture.doCleanups()


def main():
    jdk = Path(os.environ["JAVA_HOME"]) / "bin"
    sdk = Path(os.environ["ANDROID_HOME"]) / "platforms/android-36/android.jar"
    gradle = Path(os.environ.get("GRADLE_USER_HOME", Path.home() / ".gradle"))
    jars = gradle / "caches/modules-2/files-2.1/org.json/json"
    json_jar = max(jars.glob("*/*/json-[0-9]*.jar"))
    java = jdk / "java.exe"
    with tempfile.TemporaryDirectory() as classes:
        cp = os.pathsep.join([classes, str(json_jar), str(sdk)])
        tests = ["PairingTest", "ModelTest", "PcModelsTest"]
        files = ["src/Library.java", "src/Passages.java", "src/Model.java", "src/PageQuality.java"]
        files.extend(f"tests/{name}.java" for name in tests)
        subprocess.run([jdk / "javac.exe", "-encoding", "UTF-8", "-cp", cp, "-d", classes, *files],
                       cwd=android, check=True)
        for name in tests:
            subprocess.run([java, "-cp", cp, "app.folioquest.reader." + name], check=True)
        round_trip(java, cp)


if __name__ == "__main__":
    main()
