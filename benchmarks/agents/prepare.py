"""Makes a folder for each agent and prints what to tell it.

    python prepare.py <folder> <path of graft> <agents for each language> [<problems>]

`<problems>` is a folder with other problems: `problems.txt`, and `examples.json` with the input
and the answer of the example of each.
"""

from __future__ import annotations

import json
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
NAMES = {"graft": ("Graft", ".gft"), "rust": ("Rust", ".rs"), "go": ("Go", ".go")}
EXAMPLES = {
    "p1": ("20", "13 10 1"),
    "p2": ("8 1 3 1 2", "3"),
    "p3": ("2 10 1000\n1 1\n0 1", "55"),
    "p4": ("360\n7", "360 = 2^3 * 3^2 * 5\n7 = 7"),
    "p5": ("5", "3 9"),
    "p6": ("3\n0 0\n4 0\n0 3", "2.500000"),
    "p7": ("2 3\n...\n...", "3"),
    "p8": ("1/2 + 1/3\n(2 -\n1/(2-2)", "5/6\nsyntax error\ndivision by zero"),
}
TASK = """Solve eight small mathematical problems with programs in {name}.

Your folder is {folder}
The problems are in `problems.txt` there. Write one program for each: p1{suffix} to p8{suffix}, each a
single file, with nothing but the standard library of {name}.
{introduction}
Rules:
- Work in that folder only. Do not look at anything outside of it, and do not use the web.
- Compile and run only with `python tool.py`, never by calling a compiler yourself. `python tool.py`
  without arguments says how; `samples/` has the examples of the problems.
- Use only {name}, also for checking your answers. Do not start other agents.
- Take the problems in their order. Write a whole program before you compile it for the first time.
- The programs are judged afterwards with hidden inputs, among them the largest ones that are allowed.
  A program counts only if all of its answers are right and each takes less than 10 seconds. You may
  make your own inputs to test what you are not sure about.

When you are finished, answer with one line for each problem (done or not, and what was hard about
it), and then with at most five lines on what in the language or in the messages of the compiler held
you up or helped you."""
NEW = """
Graft is a new language that you do not know. This is what there is to know about it.

<guide>
{guide}
</guide>
"""


def main() -> None:
    base, graft, count = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), int(sys.argv[3])
    problems = Path(sys.argv[4]).resolve() if len(sys.argv) > 4 else HERE
    others = problems / "examples.json"
    examples = json.loads(others.read_text(encoding="utf-8")) if others.is_file() else EXAMPLES
    for language, (name, suffix) in NAMES.items():
        for i in range(1, count + 1):
            folder = base / f"{language}-{i}"
            (folder / "samples").mkdir(parents=True)
            settings = {"language": language} | ({"graft": str(graft)} if language == "graft" else {})
            (folder / "settings.json").write_text(json.dumps(settings), encoding="utf-8")
            shutil.copy(HERE / "tool.py", folder)
            shutil.copy(problems / "problems.txt", folder)
            for program, (text, answer) in examples.items():
                (folder / "samples" / f"{program}-1.in").write_text(text + "\n", encoding="utf-8", newline="\n")
                (folder / "samples" / f"{program}-1.out").write_text(answer + "\n", encoding="utf-8", newline="\n")
            guide = (ROOT / "docs" / "guide.md").read_text(encoding="utf-8").strip()
            introduction = NEW.replace("{guide}", guide) if language == "graft" else ""
            task = TASK.format(name=name, suffix=suffix, folder=folder, introduction=introduction)
            (base / f"{language}-{i}.txt").write_text(task, encoding="utf-8", newline="\n")
            print(folder)


if __name__ == "__main__":
    main()
