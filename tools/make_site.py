"""Makes the website of Graft from the markdown in docs/ and the measurements in benchmarks/.

    python tools/make_site.py [--out site] [--base https://tranhoangtu-it.github.io/graft-lang/]

The pages that exist only for the website are in docs/site/. In them `{{..}}` stands for
something that is taken from the repository, so that a number on a page cannot differ from the
one that was measured. A link to a file that has no page of its own goes to GitHub, and the
script stops if that file is not there or a link between pages leads nowhere.
"""

from __future__ import annotations

import argparse
import html
import json
import posixpath
import re
import shutil
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"
REPOSITORY = "https://github.com/tranhoangtu-it/graft-lang"
BASE = "https://tranhoangtu-it.github.io/graft-lang/"
SUMMARY = (
    "Graft is a small compiled language for command line programs. It reads most of what an "
    "ordinary Rust program is made of and builds native executables for Windows and Linux on x86-64."
)
NAV = [
    ("index.html", "Graft"),
    ("guide.html", "Guide"),
    ("reference/index.html", "Reference"),
    ("cookbook/index.html", "Cookbook"),
    ("compare.html", "Comparison"),
    ("install.html", "Install"),
    ("faq.html", "FAQ"),
]
GROUPS = {
    "Command line tools": "arguments word-count csv-summary log-filter duplicate-lines duplicate-files "
    "text-template todo-list config-file hex-dump histogram days-between",
    "Data": "group-and-count join-tables percentiles matrix running-statistics merge-intervals top-k",
    "Algorithms": "shortest-path knapsack lru-cache trie topological-order union-find big-numbers primes "
    "binary-search n-queens",
    "Text": "tokenizer calculator word-wrap caesar-cipher diff-files anagrams balanced-brackets "
    "roman-numerals run-length-encoding",
}
OTHER_GROUP = "Simulations, types and tests"
# Sources that have a page, and the page without its extension.
PAGES = {
    "docs/site/index.md": "index",
    "docs/guide.md": "guide",
    "docs/language.md": "reference/all",
    "docs/protocol.md": "protocol",
    "docs/site/cookbook.md": "cookbook/index",
    "docs/site/compare.md": "compare",
    "docs/site/install.md": "install",
    "docs/site/faq.md": "faq",
}


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8").replace("\r\n", "\n")


def slug(heading: str) -> str:
    """The same names as `graft guide <topic>` takes."""
    words = [w.lower() for w in re.split(r"[^A-Za-z0-9]+", heading) if w]
    if words and words[0] in ("a", "the"):
        words = words[1:]
    return "-".join(words)


@dataclass
class Page:
    path: str  # without extension, relative to the site
    title: str
    description: str
    markdown: str
    source: str  # the file of the repository that relative links start from
    kind: str = "TechArticle"


# ---- numbers from the repository


def measurements() -> dict:
    folder = ROOT / "benchmarks" / "results"
    return {name: json.loads(read(folder / f"{name}.json")) for name in ("build", "edit", "run")}


def milliseconds(value: float | None) -> str:
    if value is None:
        return "–"
    if value < 1:
        return f"{value:.2f} ms"
    return f"{value:,.0f} ms" if value >= 10 else f"{value:.1f} ms"


def table(head: list[str], rows: list[list[str]]) -> str:
    lines = [head, ["---"] * len(head), *rows]
    return "\n".join("| " + " | ".join(line) + " |" for line in lines)


RUN_PROGRAMS = {
    "fib": "`fib(38)`, calls that call themselves",
    "loop": "arithmetic in a loop",
    "calls": "small functions called in a loop",
    "sieve": "a growing list and a sieve",
    "mandel": "Mandelbrot set",
    "nbody": "planets that attract each other",
    "matrix": "product of two matrices",
    "tree": "trees of two million nodes",
    "map": "a million keys in a map",
    "sorted": "sorting two million numbers and counting them",
    "text": "a text of 27 MB, put together and read",
    "split": "six million bytes of input, split and added up",
}
FASTEST_OF = ["C, gcc -O2", "C, clang -O2", "Rust, -O", "Go"]


def ratios(run: dict, others: list[str]) -> list[float]:
    """The time of Graft for each program, divided by that of the fastest of the others."""
    graft = run["Graft --release"]
    known = [p for p in RUN_PROGRAMS if any(p in run[r] for r in others)]
    return [graft[p] / min(run[r][p] for r in others if p in run[r]) for p in known]


def placeholders(data: dict) -> dict:
    build, edit, run = (data[n]["milliseconds"] for n in ("build", "edit", "run"))
    versions = data["run"]["versions"]
    # The last number of the line of gcc is its version; the others say it behind their name.
    named = [
        "gcc " + re.findall(r"\d+\.\d+\.\d+", versions["gcc"])[-1],
        "clang " + re.search(r"version (\d+\.\d+\.\d+)", versions["clang"]).group(1),
        "rustc " + re.search(r"rustc (\d+\.\d+\.\d+)", versions["rustc"]).group(1),
        "Go " + re.search(r"go(\d+\.\d+(\.\d+)?)", versions["go"]).group(1),
    ]

    agents = json.loads(read(ROOT / "benchmarks" / "agents" / "everyday" / "results.json"))
    agent_rows = []
    for language, label in (("graft", "Graft"), ("rust", "Rust"), ("go", "Go")):
        own = [a for a in agents["agents"] if a["language"] == language]
        programs = [p for a in own for p in a["programs"].values()]
        right = sum(1 for p in programs if not p["failed"])
        mean = lambda values: sum(values) / len(own)
        agent_rows.append(
            [
                label,
                f"{right} of {len(programs)}",
                f"{sum(1 for p in programs if p['first_compiles'])} of {len(programs)}",
                f"{mean(p['lines'] for p in programs):,.0f}",
                f"{mean(a['tokens'] for a in own):,.0f}",
                f"{mean(a['seconds'] for a in own):.0f} s",
            ]
        )

    version = re.search(r'^version = "(.+)"', read(ROOT / "Cargo.toml"), re.M).group(1)
    release_note = (
        "The newest release, 0.0.1, is much older than these pages and does not compile most of the "
        "programs shown here. Until a newer release is out, build the compiler from source."
        if version == "0.0.1"
        else f"These pages describe version {version}. `graft --version` says which one you have."
    )
    rust = list((ROOT / "tests" / "rust").glob("*.rs"))
    rust += list((ROOT / "benchmarks" / "agents" / "programs").glob("rust-*/*.rs"))
    return {
        "version": version,
        "release-note": release_note,
        "date": data["run"]["date"],
        "versions": f"{', '.join(named[:-1])} and {named[-1]}",
        "ratio:min": f"{min(ratios(run, FASTEST_OF)):.1f}",
        "ratio:max": f"{max(ratios(run, FASTEST_OF)):.1f}",
        "ratio:go:min": f"{min(ratios(run, ['Go'])):.1f}",
        "ratio:go:max": f"{max(ratios(run, ['Go'])):.1f}",
        "run-programs": str(len(RUN_PROGRAMS)),
        "rust-programs": str(len(rust)),
        "recipes": str(len(recipe_names())),
        "agents:model": f"`{agents['model']}`",
        "table:agents": table(
            ["", "programs right", "compiled at the first try", "lines per agent", "tokens per agent", "time per agent"], agent_rows
        ),
        "table:build": table(
            ["10,000 small functions", "built from nothing", "after one function changed"],
            [
                [label, milliseconds(build[a]["10000"]), milliseconds(edit[b]["build"])]
                for label, a, b in (
                    ("Graft", "Graft", "Graft, one process per step"),
                    ("C, gcc -O0", "C, gcc -O0", "C, gcc -O0, one file and link"),
                    ("Go", "Go", "Go, go build"),
                    ("Rust, debug", "Rust, debug", "Rust, cargo incremental"),
                )
            ],
        ),
        "table:small": table(
            ["A small program", "time to build", "size of the executable"],
            [
                [label, milliseconds(row["fib"]), f"{row['bytes'] / 1024:,.0f} KB"]
                for label, row in build.items()
            ],
        ),
        "table:run": table(
            ["", *FASTEST_OF, "Graft --release"],
            [
                [what, *(milliseconds(run[label].get(p)) for label in (*FASTEST_OF, "Graft --release"))]
                for p, what in RUN_PROGRAMS.items()
            ],
        ),
    }


def expand(text: str, values: dict, data: dict) -> str:
    def one(match: re.Match) -> str:
        key = match.group(1)
        if key in values:
            return values[key]
        kind, _, rest = key.partition(":")
        if kind == "recipe":
            return recipe_body(rest)
        if kind in ("ms", "kb"):
            part, row, column = rest.split(".")
            value = data[part]["milliseconds"][row][column]
            return milliseconds(value) if kind == "ms" else f"{value / 1024:,.0f} KB"
        sys.exit(f"nothing is known about {{{{{key}}}}}")

    return re.sub(r"\{\{([^{}\n]+)\}\}", one, text)


# ---- the cookbook


def recipe_names() -> list[str]:
    return sorted(p.stem for p in (DOCS / "cookbook").glob("*.gft"))


def recipe_parts(name: str) -> tuple[str, str]:
    """What the first comment says, without the lines about usage, and the usage."""
    comment = []
    for line in read(DOCS / "cookbook" / f"{name}.gft").split("\n"):
        if not line.startswith("//"):
            break
        comment.append(line[2:].strip())
    about = [line for line in comment if not line.startswith("usage:")]
    usage = [line[len("usage:"):].strip() for line in comment if line.startswith("usage:")]
    return " ".join(about), " ".join(usage)


def recipe_body(name: str) -> str:
    folder = DOCS / "cookbook"
    about, usage = recipe_parts(name)
    out = [about]
    if usage:
        out.append(f"Usage: `{usage}`")
    # The first comment is what the paragraphs above say.
    source = re.sub(r"\A(//.*\n)+\n*", "", read(folder / f"{name}.gft"))
    out.append(f"```rust\n{source}```")
    given = []
    if (folder / f"{name}.args").exists():
        given = [line.split() for line in read(folder / f"{name}.args").splitlines()]
        shown = "\n".join(f"$ graft run {name}.gft {' '.join(args)}" for args in given)
        out.append(f"Run with these arguments:\n\n```console\n{shown}\n```")
    for word in dict.fromkeys(w for args in given for w in args):
        path = folder / "files" / word
        if path.is_file():
            out.append(f"The file `{word}`:\n\n```text\n{read(path)}```")
        elif path.is_dir():
            names = sorted(p.relative_to(folder / "files").as_posix() for p in path.rglob("*") if p.is_file())
            out.append(f"The folder `{word}` holds " + ", ".join(f"`{n}`" for n in names) + ".")
    if (folder / f"{name}.in").exists():
        out.append(f"Given this on the standard input:\n\n```text\n{read(folder / f'{name}.in').rstrip()}\n```")
    printed = read(folder / f"{name}.out").rstrip()
    out.append(f"It prints{' (all runs together)' if len(given) > 1 else ''}:\n\n```text\n{printed}\n```")
    return "\n\n".join(out)


def title_of(name: str) -> str:
    return name.replace("-", " ").capitalize()


def cookbook_pages() -> list[Page]:
    names = recipe_names()
    listed = {n for group in GROUPS.values() for n in group.split()}
    groups = {**GROUPS, OTHER_GROUP: " ".join(n for n in names if n not in listed)}
    index = [
        "# Cookbook",
        f"{len(names)} complete programs. A test of the repository compiles each of them and compares "
        "what it prints with what its page shows. `graft guide examples` has them without a network.",
    ]
    for group, members in groups.items():
        index.append(f"## {group}")
        index.append(
            "\n".join(f"- [{title_of(n)}](../cookbook/{n}.gft): {recipe_parts(n)[0]}" for n in members.split() if n in names)
        )
    pages = [
        Page(
            "cookbook/index",
            "Graft cookbook: complete programs to start from",
            "Complete Graft programs for command line tools, data, algorithms and text, each with its input and output.",
            "\n\n".join(index),
            "docs/site/cookbook.md",
        )
    ]
    for name in names:
        about = recipe_parts(name)[0]
        markdown = f"# {title_of(name)}\n\n{recipe_body(name)}\n\n[All programs](../site/cookbook.md)"
        pages.append(Page(f"cookbook/{name}", f"{title_of(name)} in Graft", about, markdown, "docs/cookbook/page.md"))
    return pages


# ---- the other pages


def plain(text: str) -> str:
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)
    return re.sub(r"[`*]", "", " ".join(text.split()))


def shorten(text: str, most: int = 160) -> str:
    text = plain(text)
    return text if len(text) <= most else text[: most - 1].rsplit(" ", 1)[0] + "…"


def sections(markdown: str) -> list[tuple[str, str]]:
    """The `## ` parts of a page, with their headings. Fenced blocks are code."""
    found: list[tuple[str, list[str]]] = []
    in_code = False
    for line in markdown.split("\n"):
        if line.startswith("```"):
            in_code = not in_code
        elif line.startswith("## ") and not in_code:
            found.append((line[3:].strip(), []))
            continue
        if found:
            found[-1][1].append(line)
    return [(heading, "\n".join(lines).strip()) for heading, lines in found]


def first_paragraph(markdown: str) -> str:
    for block in re.sub(r"```.*?```", "", markdown, flags=re.S).split("\n\n"):
        if block.strip() and not block.lstrip().startswith(("#", "|", "-", "{")):
            return block
    return ""


def reference_pages() -> list[Page]:
    language = read(DOCS / "language.md")
    pages = [
        Page(
            "reference/all",
            "The Graft language reference on one page",
            "Types, statements, printing, effects, structs, ownership, errors, generics, modules, tests and the library of Graft.",
            language,
            "docs/language.md",
        )
    ]
    index = ["# Language reference", "[The whole reference on one page](../language.md), or one topic:"]
    listed = []
    for heading, body in sections(language):
        name = slug(heading)
        PAGES[f"docs/reference/{name}.md"] = f"reference/{name}"
        listed.append(f"- [{heading}]({name}.md)")
        markdown = f"# {heading}\n\n{body}\n\n[All topics](reference/index.md)"
        about = shorten(first_paragraph(body)) or f"{plain(heading)} in the Graft language."
        pages.append(Page(f"reference/{name}", f"{plain(heading)}: Graft reference", about, markdown, "docs/language.md"))
    index.append("\n".join(listed))
    index.append("How a program or an agent works with the compiler is in [the protocol](../protocol.md).")
    PAGES["docs/reference/index.md"] = "reference/index"
    pages.append(
        Page(
            "reference/index",
            "Graft language reference",
            "The topics of the Graft language reference.",
            "\n\n".join(index),
            "docs/reference/index.md",
        )
    )
    return pages


def written_pages(values: dict, data: dict) -> list[Page]:
    pages = []
    for name in ("index", "compare", "install", "faq"):
        front, body = read(DOCS / "site" / f"{name}.md").removeprefix("---\n").split("\n---\n", 1)
        meta = dict(line.split(": ", 1) for line in front.split("\n"))
        kind = {"index": "SoftwareApplication", "faq": "FAQPage"}.get(name, "TechArticle")
        markdown = expand(body.strip(), values, data)
        pages.append(Page(name, meta["title"], meta["description"], markdown, f"docs/site/{name}.md", kind))
    for name, title, description in (
        ("guide", "The Graft guide: the language on one page", "Enough of Graft to write a program, for someone who knows Rust."),
        ("protocol", "Working with the Graft compiler from a program", "Errors as JSON, patches and the session of graft serve, for agents and editors."),
    ):
        pages.append(Page(name, title, description, read(DOCS / f"{name}.md"), f"docs/{name}.md"))
    return pages


# ---- links


class Links:
    def __init__(self, base: str, written: set[str]):
        self.base = base
        self.written = written

    def target(self, href: str, source: str) -> tuple[str | None, str]:
        """The page of the site that a link of a source means, without extension, or a full
        address; and what follows the `#`."""
        if re.match(r"[a-z]+:", href):
            return None, href
        path, _, anchor = href.partition("#")
        if not path:
            return PAGES.get(source), anchor
        full = posixpath.normpath(posixpath.join(posixpath.dirname(source), path))
        if full == "docs/language.md" and anchor:
            return f"reference/{anchor}", ""
        if full in PAGES:
            return PAGES[full], anchor
        if posixpath.basename(full) in ("llms.txt", "llms-full.txt"):
            return None, self.base + posixpath.basename(full)
        recipe = re.fullmatch(r"docs/cookbook/([a-z0-9-]+)\.gft", full)
        if recipe:
            return f"cookbook/{recipe.group(1)}", anchor
        if not (ROOT / full).exists():
            sys.exit(f"{source}: the link {href} leads to nothing")
        kind = "tree" if (ROOT / full).is_dir() else "blob"
        return None, f"{REPOSITORY}/{kind}/main/{full}" + (f"#{anchor}" if anchor else "")

    def html(self, href: str, source: str, page: str) -> str:
        to, rest = self.target(href, source)
        if to is None:
            return rest
        if to not in self.written:
            sys.exit(f"{source}: there is no page {to} for {href}")
        relative = posixpath.relpath(f"{to}.html", posixpath.dirname(page) or ".")
        return relative + (f"#{rest}" if rest else "")

    def markdown(self, text: str, source: str) -> str:
        """The same text with links that work from anywhere."""

        def one(match: re.Match) -> str:
            to, rest = self.target(match.group(2), source)
            address = rest if to is None else f"{self.base}{to}.md" + (f"#{rest}" if rest else "")
            return f"[{match.group(1)}]({address})"

        parts = re.split(r"(^```.*?^```)", text, flags=re.S | re.M)
        link = r"\[((?:`[^`]*`|[^\]`])*)\]\(([^)\s]+)\)"
        return "".join(p if p.startswith("```") else re.sub(link, one, p) for p in parts)


# ---- markdown to HTML


def inline(text: str, link) -> str:
    kept: list[str] = []

    def keep(markup: str) -> str:
        kept.append(markup)
        return f"\x00{len(kept) - 1}\x00"

    text = re.sub(r"(`+)(.+?)\1", lambda m: keep(f"<code>{html.escape(m.group(2).strip())}</code>"), text)
    text = re.sub(
        r"\[([^\]]*)\]\(([^)\s]+)\)",
        lambda m: keep(f'<a href="{html.escape(link(m.group(2)))}">{inline_marks(m.group(1))}</a>'),
        text,
    )
    text = re.sub(r"<(https?://[^>\s]+)>", lambda m: keep(f'<a href="{m.group(1)}">{m.group(1)}</a>'), text)
    text = inline_marks(text)
    while "\x00" in text:
        text = re.sub("\x00(\\d+)\x00", lambda m: kept[int(m.group(1))], text)
    return text


def inline_marks(text: str) -> str:
    text = html.escape(text, quote=False)
    text = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", text)
    return re.sub(r"(?<![\w*])\*(?![\s*])(.+?)(?<![\s*])\*(?![\w*])", r"<em>\1</em>", text)


def cells(line: str) -> list[str]:
    """The cells of a table row, where a `|` inside of code is part of the code."""
    return [c.strip() for c in re.findall(r"((?:`[^`]*`|[^|`])*)\|", line.strip().removeprefix("|"))]


LIST_ITEM = r"(?:[-*]|\d+\.) +"


def to_html(markdown: str, link) -> str:
    lines = markdown.split("\n")
    out: list[str] = []
    at = 0

    def starts_block(line: str) -> bool:
        return line.startswith(("```", "#", "|", "> ")) or re.match(LIST_ITEM, line) is not None

    while at < len(lines):
        line = lines[at]
        if not line.strip():
            at += 1
        elif line.startswith("```"):
            end = at + 1
            while end < len(lines) and not lines[end].startswith("```"):
                end += 1
            language = line[3:].strip()
            class_ = f' class="language-{language}"' if language else ""
            code = html.escape("\n".join(lines[at + 1 : end]), quote=False)
            out.append(f'<pre tabindex="0"><code{class_}>{code}</code></pre>')
            at = end + 1
        elif heading := re.match(r"(#{1,4}) +(.*)", line):
            level, text = len(heading.group(1)), heading.group(2)
            out.append(f'<h{level} id="{slug(text)}">{inline(text, link)}</h{level}>')
            at += 1
        elif line.startswith("|") and at + 1 < len(lines) and re.match(r"\|[\s:|-]+\|$", lines[at + 1]):
            head, rows = cells(line), []
            at += 2
            while at < len(lines) and lines[at].startswith("|"):
                rows.append(cells(lines[at]))
                at += 1
            is_number = all(re.match(r"(–|\d)", c) for row in rows for c in row[1:])
            class_ = ' class="numbers"' if rows and is_number else ""
            top = "".join(f'<th scope="col">{inline(c, link)}</th>' for c in head)
            body = "".join("<tr>" + "".join(f"<td>{inline(c, link)}</td>" for c in row) + "</tr>\n" for row in rows)
            out.append(f'<div class="table" tabindex="0"><table{class_}>\n<thead><tr>{top}</tr></thead>\n<tbody>\n{body}</tbody></table></div>')
        elif re.match(LIST_ITEM, line):
            tag = "ol" if line[0].isdigit() else "ul"
            items: list[str] = []
            while at < len(lines):
                if start := re.match(LIST_ITEM, lines[at]):
                    items.append(lines[at][start.end() :])
                elif lines[at].startswith("  ") and lines[at].strip():
                    items[-1] += " " + lines[at].strip()
                else:
                    break
                at += 1
            out.append(f"<{tag}>\n" + "".join(f"<li>{inline(i, link)}</li>\n" for i in items) + f"</{tag}>")
        elif line.startswith("> "):
            quoted = []
            while at < len(lines) and lines[at].startswith(">"):
                quoted.append(lines[at][1:].strip())
                at += 1
            out.append(f"<blockquote><p>{inline(' '.join(quoted), link)}</p></blockquote>")
        else:
            paragraph = [line]
            at += 1
            while at < len(lines) and lines[at].strip() and not starts_block(lines[at]):
                paragraph.append(lines[at])
                at += 1
            out.append(f"<p>{inline(' '.join(paragraph), link)}</p>")
    return "\n".join(out)


# ---- the files


def address(base: str, path: str) -> str:
    """The address of a page; an index is asked for by its folder."""
    return base + re.sub(r"(^|/)index$", r"\1", path) if path.endswith("index") else f"{base}{path}.html"


def structured_data(page: Page, base: str, version: str) -> dict:
    data = {"@context": "https://schema.org", "@type": page.kind, "url": address(base, page.path)}
    if page.kind == "SoftwareApplication":
        data |= {
            "name": "Graft",
            "description": page.description,
            "applicationCategory": "DeveloperApplication",
            "operatingSystem": "Windows, Linux",
            "softwareVersion": version,
            "license": f"{REPOSITORY}/blob/main/LICENSE",
            "downloadUrl": f"{REPOSITORY}/releases/latest",
            "sameAs": REPOSITORY,
            "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
        }
    elif page.kind == "FAQPage":
        data["mainEntity"] = [
            {"@type": "Question", "name": question, "acceptedAnswer": {"@type": "Answer", "text": plain(answer)}}
            for question, answer in sections(page.markdown)
        ]
    else:
        data |= {"headline": page.title, "description": page.description, "inLanguage": "en"}
    return data


def render(page: Page, links: Links, version: str) -> str:
    here = posixpath.dirname(page.path) or "."
    to_root = lambda file: posixpath.relpath(file, here)
    nav = "".join(
        f'<li><a href="{to_root(href)}"' + (' aria-current="page"' if href == f"{page.path}.html" else "") + f">{name}</a></li>"
        for href, name in NAV
    )
    body = to_html(page.markdown, lambda href: links.html(href, page.source, page.path))
    url = address(links.base, page.path)
    title, description = html.escape(page.title), html.escape(page.description)
    data = json.dumps(structured_data(page, links.base, version), ensure_ascii=False).replace("<", "\\u003c")
    name = posixpath.basename(page.path)
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{description}">
<link rel="canonical" href="{url}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Graft">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{description}">
<meta property="og:url" content="{url}">
<link rel="alternate" type="text/markdown" href="{name}.md">
<link rel="stylesheet" href="{to_root('style.css')}">
<script type="application/ld+json">{data}</script>
</head>
<body>
<header><nav aria-label="Site"><ul>{nav}<li><a href="{REPOSITORY}">GitHub</a></li></ul></nav></header>
<main>
{body}
</main>
<footer><p>Graft {version}, MIT license. <a href="{name}.md">This page as Markdown</a>.
<a href="{to_root('llms.txt')}">llms.txt</a>.</p></footer>
</body>
</html>
"""


def llms(pages: list[Page], links: Links) -> tuple[str, str]:
    by_path = {p.path: p for p in pages}

    def entry(path: str, name: str) -> str:
        return f"- [{name}]({links.base}{path}.md): {by_path[path].description}"

    topics = [p for p in pages if p.path.startswith("reference/") and p.path not in ("reference/all", "reference/index")]
    short = "\n".join(
        [
            "# Graft",
            "",
            f"> {SUMMARY}",
            "",
            "Graft is an experiment under the MIT license. It has no build for macOS or ARM. A program "
            "is a `.gft` file or a folder of them; `graft check --fix`, `graft test` and `graft run` are "
            "the usual loop, and `graft guide` prints the language without a network.",
            "",
            "## Writing programs",
            "",
            entry("guide", "Guide"),
            entry("reference/all", "Language reference"),
            entry("cookbook/index", "Cookbook"),
            f"- [Skill file for agents]({REPOSITORY}/blob/main/docs/agents/SKILL.md): install, the loop, the guide and how errors look.",
            entry("protocol", "Protocol"),
            "",
            "## Deciding and installing",
            "",
            entry("install", "Install"),
            entry("compare", "Comparison with measurements"),
            entry("faq", "FAQ"),
            "",
            "## Optional",
            "",
            f"- [Everything in one file]({links.base}llms-full.txt): the guide, the reference and the cookbook.",
            *(entry(p.path, p.title) for p in topics),
            "",
        ]
    )
    whole = [by_path["guide"], by_path["reference/all"]]
    whole += [p for p in pages if p.path.startswith("cookbook/") and p.path != "cookbook/index"]
    full = f"# Graft\n\n> {SUMMARY}\n\n" + "\n\n".join(links.markdown(p.markdown.strip(), p.source) for p in whole)
    return short, full + "\n"


def check_anchors(out: Path) -> None:
    """Every `#..` of a link between pages has to be there."""
    ids = {p: set(re.findall(r' id="([^"]+)"', read(p))) for p in out.rglob("*.html")}
    for page in ids:
        for href in re.findall(r'<a href="([^":]*#[^"]+)"', read(page)):
            path, _, anchor = href.partition("#")
            target = (page.parent / path).resolve() if path else page
            if anchor not in ids.get(target, set()):
                sys.exit(f"{page.relative_to(out)}: there is no {href}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", type=Path, default=ROOT / "site")
    parser.add_argument("--base", default=BASE)
    args = parser.parse_args()
    out, base = args.out.resolve(), args.base.rstrip("/") + "/"

    # Only a folder that this script made is emptied.
    if out.exists() and any(out.iterdir()) and not (out / ".nojekyll").exists():
        sys.exit(f"{out} is not empty and was not made by this script")
    shutil.rmtree(out, ignore_errors=True)

    data = measurements()
    values = placeholders(data)
    pages = written_pages(values, data) + reference_pages() + cookbook_pages()
    links = Links(base, {p.path for p in pages})

    def write(path: str, text: str) -> None:
        file = out / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding="utf-8", newline="\n")

    # First, so that a run that stops half way leaves a folder that the next one may empty.
    write(".nojekyll", "")
    for page in pages:
        write(f"{page.path}.html", render(page, links, values["version"]))
        write(f"{page.path}.md", links.markdown(page.markdown.rstrip(), page.source) + "\n")
    for name in recipe_names():
        write(f"cookbook/{name}.gft", read(DOCS / "cookbook" / f"{name}.gft"))
    write("style.css", read(DOCS / "site" / "style.css"))
    short, full = llms(pages, links)
    write("llms.txt", short)
    write("llms-full.txt", full)
    urls = "".join(f"<url><loc>{html.escape(address(base, p.path))}</loc></url>\n" for p in pages)
    write("sitemap.xml", f'<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n{urls}</urlset>\n')
    write("robots.txt", f"User-agent: *\nAllow: /\n\nSitemap: {base}sitemap.xml\n")
    check_anchors(out)
    print(f"{len(pages)} pages in {out}")


if __name__ == "__main__":
    main()
