"""Judges what the agents left in their folders, and writes a table.

    python judge.py <tests> <folder of an agent>.. [-o results.json]

A program is right if it gives the right answer for every hidden test within 10 seconds, built
with optimisation. The rest comes from the log of `tool.py`. `tolerance.json` among the tests says
for which programs a number that is this close is right.
"""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

PROGRAMS = [f"p{i}" for i in range(1, 9)]
SUFFIX = {"graft": ".gft", "rust": ".rs", "go": ".go"}
SECONDS = 10


def build(settings: dict, source: Path, exe: Path) -> tuple[bool, str]:
    command = {
        "graft": [settings.get("graft", "graft"), "build", str(source), "-o", str(exe), "--release"],
        "rust": ["rustc", "--edition", "2021", "-O", str(source), "-o", str(exe)],
        "go": ["go", "build", "-o", str(exe), str(source)],
    }[settings["language"]]
    done = subprocess.run(command, cwd=exe.parent, capture_output=True, text=True, encoding="utf-8", errors="replace")
    return done.returncode == 0, done.stdout + done.stderr


def agrees(got: str, want: str, tolerance: float | None) -> bool:
    if tolerance is not None:
        try:
            return len(got.split()) == 1 and abs(float(got) - float(want)) <= tolerance
        except ValueError:
            return False
    return [line.split() for line in got.strip().splitlines()] == [line.split() for line in want.strip().splitlines()]


def judge(folder: Path, tests: Path, work: Path) -> dict:
    settings = json.loads((folder / "settings.json").read_text(encoding="utf-8"))
    log = [json.loads(p.read_text(encoding="utf-8")) for p in sorted((folder / "log").glob("*.json"))]
    out = {"language": settings["language"], "agent": folder.name, "programs": {}}
    close = tests / "tolerance.json"
    tolerance = json.loads(close.read_text(encoding="utf-8")) if close.is_file() else {}
    for name in PROGRAMS:
        source = folder / f"{name}{SUFFIX[settings['language']]}"
        calls = [e for e in log if e["program"] == name]
        entry: dict = {"calls": len(calls), "refused": sum(not e["compiles"] for e in calls),
                       "first_compiles": bool(calls) and calls[0]["compiles"],
                       "compile_ms": sum(e["compile_ms"] for e in calls), "failed": [],
                       # Right word by word, but with other spaces.
                       "spacing": []}
        out["programs"][name] = entry
        if not source.is_file():
            entry["failed"] = ["no program"]
            continue
        entry["lines"] = sum(bool(line.strip()) for line in source.read_text(encoding="utf-8").splitlines())
        exe = work / f"{folder.name}-{name}.exe"
        ok, said = build(settings, source, exe)
        if not ok:
            entry["failed"] = ["does not compile: " + said[:300]]
            continue
        slowest = 0.0
        for given in sorted(tests.glob(f"{name}-*.in")):
            # As bytes: as text the line ends would be others on Windows.
            fed = given.read_bytes()
            want = given.with_suffix(".out").read_bytes().decode("utf-8").replace("\r\n", "\n")
            times = []
            for _ in range(3):
                start = time.perf_counter()
                try:
                    done = subprocess.run([str(exe)], input=fed, capture_output=True, timeout=SECONDS)
                except subprocess.TimeoutExpired:
                    entry["failed"].append(f"{given.stem}: too slow")
                    break
                times.append((time.perf_counter() - start) * 1000)
                got, errors = (b.decode("utf-8", "replace").replace("\r\n", "\n") for b in (done.stdout, done.stderr))
                if done.returncode != 0:
                    entry["failed"].append(f"{given.stem}: exit code {done.returncode}: {errors[:200]}")
                    break
                if not agrees(got, want, tolerance.get(name)):
                    entry["failed"].append(f"{given.stem}: wrong")
                    break
                if name not in tolerance and got.rstrip("\n") != want.rstrip("\n") and given.stem not in entry["spacing"]:
                    entry["spacing"].append(given.stem)
            if times:
                slowest = max(slowest, min(times))
        entry["slowest_ms"] = slowest
    return out


def main() -> None:
    args = sys.argv[1:]
    target = None
    if "-o" in args:
        at = args.index("-o")
        target = Path(args[at + 1])
        del args[at:at + 2]
    tests, folders = Path(args[0]), [Path(a) for a in args[1:]]
    work = Path(tempfile.mkdtemp(prefix="graft-judge-"))
    try:
        with ThreadPoolExecutor(max_workers=4) as pool:
            results = list(pool.map(lambda f: judge(f, tests, work), folders))
    finally:
        shutil.rmtree(work, ignore_errors=True)
    print(f"{'agent':<10} {'right':>6} {'first':>6} {'refused':>8} {'calls':>6} {'compiler':>9} {'lines':>6}")
    for r in results:
        ps = r["programs"].values()
        print(f"{r['agent']:<10} {sum(not p['failed'] for p in ps):>6} {sum(p['first_compiles'] for p in ps):>6} "
              f"{sum(p['refused'] for p in ps):>8} {sum(p['calls'] for p in ps):>6} "
              f"{sum(p['compile_ms'] for p in ps) / 1000:>7.1f} s {sum(p.get('lines', 0) for p in ps):>6}")
        for name, p in r["programs"].items():
            for why in p["failed"]:
                print(f"    {name}: {why}")
            if p["spacing"]:
                print(f"    {name}: other spaces in {', '.join(p['spacing'])}")
    if target:
        target.write_text(json.dumps(results, indent=1) + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
