"""Writes the manifests of a release, with its version and checksums filled in.

    python packaging/fill.py <version> <SHA256SUMS of the release> <folder to write>
"""

import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main() -> None:
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    version, sums, out = sys.argv[1].removeprefix("v"), Path(sys.argv[2]), Path(sys.argv[3])
    hashes = {}
    for line in sums.read_text(encoding="utf-8").splitlines():
        if len(parts := line.split()) == 2:
            hashes[parts[1].lstrip("*")] = parts[0].lower()
    values = {
        "@VERSION@": version,
        "@SHA_WINDOWS@": hashes["graft-windows-x86_64.zip"],
        "@SHA_LINUX@": hashes["graft-linux-x86_64.tar.gz"],
    }
    for folder in ("winget", "scoop", "homebrew", "npm"):
        for source in (p for p in (HERE / folder).rglob("*") if p.is_file()):
            text = source.read_text(encoding="utf-8")
            for mark, value in values.items():
                text = text.replace(mark, value)
            target = out / source.relative_to(HERE)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text, encoding="utf-8", newline="\n")
    shutil.copy(HERE.parent / "LICENSE", out / "npm" / "LICENSE")
    print(f"wrote the manifests of {version} to {out}")


if __name__ == "__main__":
    main()
