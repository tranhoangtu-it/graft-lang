"""What an agent compiles and runs its programs with. It is the same for every language.

    python tool.py check p1            # only look for errors
    python tool.py run p1 [input]      # build for development and run
    python tool.py fast p1 [input]     # build with optimisation and run
    python tool.py sample p1           # build for development and compare with the examples

`p1` is the program p1.gft, p1.rs or p1.go in this folder, and `input` a file that becomes its
standard input. Every call is written down in `log/`, with the program as it was.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
SETTINGS = json.loads((HERE / "settings.json").read_text(encoding="utf-8"))
LANGUAGE = SETTINGS["language"]
GRAFT = SETTINGS.get("graft", "graft")
SECONDS = 10
SHOWN = 6000

COMMANDS = {
    "graft": {"check": [GRAFT, "check", "{src}"], "run": [GRAFT, "build", "{src}", "-o", "{exe}"],
              "fast": [GRAFT, "build", "{src}", "-o", "{exe}", "--release"]},
    "rust": {"check": ["rustc", "--edition", "2021", "--emit=metadata", "{src}", "-o", "{exe}.meta"],
             "run": ["rustc", "--edition", "2021", "{src}", "-o", "{exe}"],
             "fast": ["rustc", "--edition", "2021", "-O", "{src}", "-o", "{exe}"]},
    "go": {"check": ["go", "build", "-o", "{exe}", "{src}"], "run": ["go", "build", "-o", "{exe}", "{src}"],
           "fast": ["go", "build", "-o", "{exe}", "{src}"]},
}
SUFFIX = {"graft": ".gft", "rust": ".rs", "go": ".go"}


def compile_program(name: str, how: str, exe: Path) -> tuple[bool, str, float]:
    source = HERE / f"{name}{SUFFIX[LANGUAGE]}"
    command = [part.format(src=source.name, exe=exe) for part in COMMANDS[LANGUAGE][how]]
    start = time.perf_counter()
    done = subprocess.run(command, cwd=HERE, capture_output=True, text=True, encoding="utf-8", errors="replace")
    return done.returncode == 0, done.stdout + done.stderr, (time.perf_counter() - start) * 1000


def execute(exe: Path, given: bytes) -> tuple[str, str, float]:
    """The output, how it ended if not well, and the milliseconds it took. The input is handed over
    as it is: as text its line ends would be others on Windows."""
    start = time.perf_counter()
    try:
        done = subprocess.run([str(exe)], input=given, capture_output=True, timeout=SECONDS)
    except subprocess.TimeoutExpired:
        return "", f"stopped after {SECONDS} seconds", SECONDS * 1000
    took = (time.perf_counter() - start) * 1000
    said, errors = (b.decode("utf-8", "replace").replace("\r\n", "\n") for b in (done.stdout, done.stderr))
    ended = "" if done.returncode == 0 else f"exit code {done.returncode}\n{errors}"
    return said, ended, took


def main() -> int:
    how, name = (sys.argv[1:3] + ["", ""])[:2]
    source = HERE / f"{name}{SUFFIX[LANGUAGE]}"
    if how not in ("check", "run", "fast", "sample") or not source.is_file():
        print(__doc__)
        return 2
    log = HERE / "log"
    log.mkdir(exist_ok=True)
    number = len(list(log.glob("*.json"))) + 1
    text = source.read_text(encoding="utf-8")
    exe = log / f"{number:03}-{name}.exe"
    entry = {"number": number, "time": time.time(), "how": how, "program": name, "source": text}
    ok, said, took = compile_program(name, "run" if how == "sample" else how, exe)
    entry |= {"compiles": ok, "compile_ms": took, "said": said}
    print(said[:SHOWN] if said else "", end="")
    if ok and how == "check":
        print("no errors")
    elif ok and how == "sample":
        entry["right"] = True
        for given in sorted((HERE / "samples").glob(f"{name}-*.in")):
            out, ended, _ = execute(exe, given.read_bytes())
            want = given.with_suffix(".out").read_text(encoding="utf-8")
            right = not ended and out.split() == want.split()
            entry["right"] = entry["right"] and right
            print(f"{given.name}: right" if right else f"{given.name}: wrong\n--- got\n{out}{ended}\n--- want\n{want}")
    elif ok:
        given = Path(sys.argv[3]).read_bytes() if len(sys.argv) > 3 else b""
        out, ended, ran = execute(exe, given)
        entry |= {"run_ms": ran, "ended": ended}
        print(out[:SHOWN], end="" if out.endswith("\n") or not out else "\n")
        print(f"[{ended.strip() or 'ended well'}, {ran:.0f} ms]")
    (log / f"{number:03}.json").write_text(json.dumps(entry), encoding="utf-8")
    for left in log.glob(f"{number:03}-*"):
        try:
            os.remove(left)
        except OSError:
            pass
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
