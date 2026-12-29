"""Compare Graft with C, Rust and Go on this machine.

    cargo build --release
    python benchmarks/compare.py run     # speed of the compiled programs
    python benchmarks/compare.py build   # time from source to executable
    python benchmarks/compare.py edit    # one function changed in a big project

Each part prints a Markdown table and writes `benchmarks/results/<part>.json`.
A toolchain that is not installed is left out. Times are wall clock, best of
several runs (for `graft serve`, the median of 25 edits), and include starting
the process. The compiled programs run in turns, so that what else the machine
does at a time hits all of them. Nothing runs in parallel with a measurement.
"""

from __future__ import annotations

import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import median
from typing import Callable, Optional

from more_programs import MORE, input_of
from programs import FUNCTIONS_PER_FILE, PROGRAMS, function, graft_name, project

EXE = ".exe" if os.name == "nt" else ""
HERE = Path(__file__).resolve().parent
GRAFT = os.environ.get("GRAFT_BIN", str(HERE.parent / "target" / "release" / f"graft{EXE}"))
RUNS = 5
TURNS = 15
MIN_RUNS = 3
BUDGET_SECONDS = 3.0
# Pause before each timed edit. People and agents do not edit back to back, and an
# antivirus still scanning the last executable would hold up writing the next.
EDIT_PAUSE_SECONDS = 0.5
SERVE_EDITS = 25


def sh(cmd: list[str], cwd: Optional[Path] = None, stdin: str = "") -> str:
    # As bytes, so that Windows does not write its own line breaks into the input.
    done = subprocess.run(cmd, cwd=cwd, input=stdin.encode(), capture_output=True)
    out, err = (text.decode("utf-8", "replace") for text in (done.stdout, done.stderr))
    if done.returncode != 0:
        raise RuntimeError(f"{' '.join(cmd[:6])}: exit {done.returncode}\n{out[-800:]}{err[-800:]}")
    return out


def best(step: Callable[[int], object], runs: int = RUNS) -> float:
    """Milliseconds of the fastest run; slow steps stop early after a few."""
    times: list[float] = []
    while len(times) < runs and (len(times) < MIN_RUNS or sum(times) < BUDGET_SECONDS * 1000):
        start = time.perf_counter()
        step(len(times))
        times.append((time.perf_counter() - start) * 1000)
    return min(times)


def have(tool: str) -> bool:
    return shutil.which(tool) is not None


# ---- compilers: (label, extension, tool, command for source files -> exe) ----

COMPILERS: list[tuple[str, str, str, Callable[[list[str], str], list[str]]]] = [
    ("Graft", "gft", GRAFT, lambda src, out: [GRAFT, "build", src[0], "-o", out]),
    ("Graft --release", "gft", GRAFT, lambda src, out: [GRAFT, "build", src[0], "-o", out, "--release"]),
    ("C, gcc -O0", "c", "gcc", lambda src, out: ["gcc", "-O0", *src, "-o", out]),
    ("C, gcc -O2", "c", "gcc", lambda src, out: ["gcc", "-O2", *src, "-o", out]),
    ("C, clang -O2", "c", "clang", lambda src, out: ["clang", "-O2", *src, "-o", out]),
    ("Rust, debug", "rs", "rustc", lambda src, out: ["rustc", src[0], "-o", out]),
    ("Rust, -O", "rs", "rustc", lambda src, out: ["rustc", "-O", src[0], "-o", out]),
    ("Go", "go", "go", lambda src, out: ["go", "build", "-o", out, src[0]]),
]


def table(head: list[str], rows: list[list[str]]) -> str:
    lines = ["| " + " | ".join(head) + " |", "|" + "|".join(["---"] + ["---:"] * (len(head) - 1)) + "|"]
    return "\n".join(lines + ["| " + " | ".join(r) + " |" for r in rows])


def ms(value: Optional[float]) -> str:
    if value is None:
        return "–"
    return f"{value:,.0f} ms" if value >= 100 else f"{value:.1f} ms"


def part_run(work: Path) -> dict:
    results: dict[str, dict[str, float]] = {}
    for name, sources in {**PROGRAMS, **MORE}.items():
        stdin = input_of(name)
        ready: list[tuple[str, list[str]]] = []
        for i, (label, ext, tool, command) in enumerate(COMPILERS):
            if ext not in sources or not have(tool):
                continue
            src, out = work / f"{name}.{ext}", work / f"{name}-{i}{EXE}"
            src.write_text(sources[ext], encoding="utf-8", newline="\n")
            sh(command([str(src)], str(out)), cwd=work)
            ready.append((label, [str(out)]))
        for label, ext, cmd in (("JavaScript, node", "js", "node"), ("Python", "py", sys.executable)):
            if ext in sources and have(cmd):
                src = work / f"{name}.{ext}"
                src.write_text(sources[ext], encoding="utf-8", newline="\n")
                ready.append((label, [cmd, str(src)]))
        want: Optional[str] = None
        for turn in range(TURNS):
            for label, cmd in ready:
                best_yet = results.setdefault(label, {}).get(name)
                if turn >= MIN_RUNS and best_yet and best_yet * turn > BUDGET_SECONDS * 1000:
                    continue
                start = time.perf_counter()
                got = sh(cmd, stdin=stdin).strip()
                took = (time.perf_counter() - start) * 1000
                want = want or got
                if got != want:
                    raise RuntimeError(f"{name}: {label} printed {got}, expected {want}")
                results[label][name] = min(took, best_yet or took)
    for programs in (PROGRAMS, MORE):
        rows = [[label, *(ms(r.get(p)) for p in programs)] for label, r in results.items() if r.keys() & programs.keys()]
        print(table(["", *programs], rows) + "\n")
    return results

def write_project(folder: Path, lang: str, n: int, bump: int = 0) -> list[str]:
    folder.mkdir(parents=True, exist_ok=True)
    files = project(lang, n, bump)
    for name, text in files.items():
        (folder / name).write_text(text, encoding="utf-8", newline="\n")
    return list(files)


def compile_c_parallel(folder: Path, files: list[str], level: str, out: str) -> None:
    objects = [f.replace(".c", ".o") for f in files]
    with ThreadPoolExecutor(os.cpu_count() or 4) as pool:
        list(pool.map(lambda f: sh(["gcc", level, "-c", f, "-o", f.replace(".c", ".o")], cwd=folder), files))
    sh(["gcc", *objects, "-o", out], cwd=folder)


def build_steps() -> dict[str, tuple[str, Callable[[Path, list[str], str], object]]]:
    return {
        "Graft": ("gft", lambda d, f, o: sh([GRAFT, "build", str(d), "-o", o])),
        "Graft --release": ("gft", lambda d, f, o: sh([GRAFT, "build", str(d), "-o", o, "--release"])),
        "C, gcc -O0": ("c", lambda d, f, o: compile_c_parallel(d, f, "-O0", o)),
        "C, gcc -O2": ("c", lambda d, f, o: compile_c_parallel(d, f, "-O2", o)),
        "Rust, debug": ("rs", lambda d, f, o: sh(["rustc", "main.rs", "-o", o], cwd=d)),
        "Rust, -O": ("rs", lambda d, f, o: sh(["rustc", "-O", "main.rs", "-o", o], cwd=d)),
        "Go": ("go", lambda d, f, o: sh(["go", "build", "-o", o, "."], cwd=d)),
    }


TOOL_OF = {"gft": GRAFT, "c": "gcc", "rs": "rustc", "go": "go"}


def part_build(work: Path) -> dict:
    results: dict[str, dict[str, float]] = {}
    for i, (label, ext, tool, command) in enumerate(COMPILERS):
        if not have(tool):
            continue
        folder = work / f"small-{i}"
        folder.mkdir()
        out = str(folder / f"fib{EXE}")

        def small(run: int) -> None:
            # A fresh constant each time, so no build cache can answer.
            src = folder / f"fib.{ext}"
            src.write_text(PROGRAMS["fib"][ext].replace("(38)", f"({run + 3})"), encoding="utf-8", newline="\n")
            sh(command([str(src)], out), cwd=folder)

        small(90)
        results[label] = {"fib": best(small), "bytes": float(os.path.getsize(out))}
    sizes = [int(a) for a in sys.argv[2:]] or [1000, 10000]
    for n in sizes:
        want: Optional[str] = None
        for label, (ext, step) in build_steps().items():
            if not have(TOOL_OF[ext]):
                continue
            folder = work / f"p{n}-{ext}"
            out = str(work / f"p{n}-{'opt' if label.endswith(('-O2', '-O', '--release')) else 'dev'}-{ext}{EXE}")
            files = write_project(folder, ext, n)
            step(folder, files, out)
            got = sh([out]).strip()
            want = want or got
            if got != want:
                raise RuntimeError(f"project {n}: {label} printed {got}, expected {want}")

            times = []
            for run in range(MIN_RUNS):
                write_project(folder, ext, n, bump=run + 1)
                times.append(timed(lambda _: step(folder, files, out), run))
            results[label][str(n)] = min(times)
    print(table(["", "`fib`", *(f"{n:,} functions" for n in sizes), "size of `fib`"], [
        [label, ms(r["fib"]), *(ms(r.get(str(n))) for n in sizes), f"{r['bytes'] / 1024:,.1f} KB"]
        for label, r in results.items()
    ]))
    return results


def timed(step: Callable[[int], object], run: int) -> float:
    start = time.perf_counter()
    step(run)
    return (time.perf_counter() - start) * 1000


class Serve:
    """A `graft serve` process, one JSON object per line each way."""

    def __init__(self, folder: Path) -> None:
        self.proc = subprocess.Popen([GRAFT, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.ask({"cmd": "open", "path": str(folder)})

    def ask(self, request: dict) -> dict:
        self.proc.stdin.write(json.dumps(request) + "\n")
        self.proc.stdin.flush()
        reply = json.loads(self.proc.stdout.readline())
        if not reply.get("ok"):
            raise RuntimeError(f"{request.get('cmd')}: {json.dumps(reply)[:400]}")
        return reply


def part_edit(work: Path) -> dict:
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 10000
    edited = graft_name(n // 2)
    results: dict[str, dict[str, Optional[float]]] = {}

    folder = work / "gft"
    write_project(folder, "gft", n)
    serve = Serve(folder)
    out = str(work / f"serve{EXE}")

    def patch(run: int) -> None:
        text = function("gft", n // 2, run + 1).strip()
        node = serve.ask({"cmd": "tree", "fn": edited})["nodes"][0]
        request = {"cmd": "patch", "patch": [
            {"op": "replace", "at": edited, "expect_hash": node["hash"], "with": text}]}
        start = time.perf_counter()
        serve.ask(request)
        checks.append((time.perf_counter() - start) * 1000)
        start = time.perf_counter()
        serve.ask({"cmd": "build", "out": out})
        builds.append((time.perf_counter() - start) * 1000)

    checks: list[float] = []
    builds: list[float] = []
    for run in range(SERVE_EDITS):
        time.sleep(EDIT_PAUSE_SECONDS)
        patch(run)
    results["Graft, `graft serve`"] = {"check": median(checks), "build": median(checks) + median(builds)}
    sh([out])
    serve.ask({"cmd": "shutdown"})
    serve.proc.wait(timeout=10)
    # Without a session the whole project is built again each time.
    results["Graft, one process per step"] = {
        "check": edited_builds(folder, "gft", n, lambda: sh([GRAFT, "check", str(folder)])),
        "build": edited_builds(folder, "gft", n, lambda: sh([GRAFT, "build", str(folder), "-o", out])),
    }

    if have("cargo"):
        folder = work / "rs"
        write_project(folder / "src", "rs", n)
        (folder / "Cargo.toml").write_text('[package]\nname = "bench"\nversion = "0.0.0"\nedition = "2021"\n[workspace]\n')
        results["Rust, cargo incremental"] = {
            key: edited_builds(folder / "src", "rs", n, lambda: sh(["cargo", verb, "-q"], cwd=folder))
            for key, verb in (("check", "check"), ("build", "build"))
        }
    if have("go"):
        folder = work / "go"
        write_project(folder, "go", n)
        results["Go, go build"] = {
            "check": None,
            "build": edited_builds(folder, "go", n, lambda: sh(["go", "build", "-o", f"b{EXE}", "."], cwd=folder)),
        }
    if have("gcc"):
        folder = work / "c"
        files = write_project(folder, "c", n)
        compile_c_parallel(folder, files, "-O0", f"b{EXE}")
        touched = f"m{n // 2 // FUNCTIONS_PER_FILE:05}.c"
        objects = [f.replace(".c", ".o") for f in files]

        def relink() -> None:
            sh(["gcc", "-O0", "-c", touched, "-o", touched.replace(".c", ".o")], cwd=folder)
            sh(["gcc", *objects, "-o", f"b{EXE}"], cwd=folder)

        results["C, gcc -O0, one file and link"] = {
            "check": edited_builds(folder, "c", n, lambda: sh(["gcc", "-fsyntax-only", touched], cwd=folder)),
            "build": edited_builds(folder, "c", n, relink),
        }

    def show(value: Optional[float]) -> str:
        return f"{value * 1000:,.0f} µs" if value is not None and value < 1 else ms(value)

    print(table([f"one function of {n:,} changed", "errors known", "new executable"],
                [[label, show(r["check"]), show(r["build"])] for label, r in results.items()]))
    return results


def edited_builds(folder: Path, lang: str, n: int, step: Callable[[], object]) -> float:
    step()
    times = []
    for run in range(RUNS):
        name = f"m{n // 2 // FUNCTIONS_PER_FILE:05}.{lang}"
        (folder / name).write_text(project(lang, n, 100 + run)[name], encoding="utf-8", newline="\n")
        time.sleep(EDIT_PAUSE_SECONDS)
        times.append(timed(lambda _: step(), run))
    return min(times)


def versions() -> dict[str, str]:
    commands = {"gcc": ["gcc", "--version"], "clang": ["clang", "--version"], "rustc": ["rustc", "-vV"],
                "go": ["go", "version"], "node": ["node", "--version"], "python": [sys.executable, "--version"]}
    found = {}
    for name, cmd in commands.items():
        if have(cmd[0]):
            lines = sh(cmd).splitlines()
            host = [line for line in lines if line.startswith("host:")]
            found[name] = " ".join([lines[0], *host])
    return found


def main() -> None:
    parts = {"run": part_run, "build": part_build, "edit": part_edit}
    if len(sys.argv) < 2 or sys.argv[1] not in parts:
        sys.exit(__doc__)
    if not have(GRAFT):
        sys.exit(f"no graft at {GRAFT}: run `cargo build --release` first")
    work = Path(tempfile.mkdtemp(prefix="graft-compare-"))
    try:
        results = parts[sys.argv[1]](work)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    folder = HERE / "results"
    folder.mkdir(exist_ok=True)
    report = {"date": time.strftime("%Y-%m-%d"), "os": platform.platform(), "threads": os.cpu_count(),
              "versions": versions(), "milliseconds": results}
    (folder / f"{sys.argv[1]}.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n",
                                                encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
