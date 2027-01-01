#!/usr/bin/env python3
# =============================================================================
# EH3D-PHOENIX-3DP - tools/check_documents.py
# Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
# GPL-3.0-or-later - see LICENSE
# =============================================================================
"""What the documents say about the program is true. These are the checks of tests/readme.rs and tests/reqs.rs that a change of documents alone can
break, with no build: the Rust workflow leaves such a change out, and this runs for every change. A rule changed in one place is changed in the other.

    python -I tools/check_documents.py

Prints CHECK_DOCUMENTS=PASS, or each problem and CHECK_DOCUMENTS=FAIL (exit code 1). Standard library only."""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
READMES = ("README.md", "README_spa.md", "README_deu.md", "README_fra.md", "README_ita.md", "README_jpn.md", "README_zho.md", "README_por.md")
DOCUMENTS = ("docs/SCOPE.md", "docs/REQUIREMENTS.md", "docs/STATUS.md", "docs/NOT_YET.md", "AGENTS.md")
COMMANDS = {"printers", "machines", "machine", "import", "info", "check-profile", "convert", "slice", "fit", "filaments", "resins", "mesh", "calibrate",
            "export-profile", "export-project", "check-sequence", "link-state", "server-events", "bambu-state", "bambu-direct", "wss", "my-printers",
            "project", "version", "gui", "help", "settings"}
SCRIPTS = ("build.sh", "build.bat", "test.sh", "test.bat", "run.sh", "run.bat", "rust-toolchain.toml", "LICENSE", "CHANGELOG.md")
PROGRESS = {"done": "implemented", "partial": "prototype", "pending": "planned", "blocked": "planned"}
# words written in two pieces so that this file does not hold them
PRIVATE_WORDS = ("son" + "net", "aud" + "it", "cla" + "ude", "anthro" + "pic", "c:" + "\\users", "docu" + "ments\\github", "docu" + "ments/github")
MONTHS = "January|February|March|April|May|June|July|August|September|October|November|December"
DATE = re.compile(rf"20\d\d-\d\d-\d\d|(?:{MONTHS}) 20(?:2[4-9]|30)")


def read(root: Path, name: str) -> str:
    path = root / name
    return path.read_text(encoding="utf-8").replace("\r\n", "\n") if path.is_file() else ""


def tests_in(root: Path) -> int:
    total = 0
    for folder in ("src", "tests", "crates"):
        for path in (root / folder).rglob("*.rs"):
            if not {"target", ".git", "fixtures"} & set(path.relative_to(root).parts):
                total += sum(line.strip() == "#[test]" for line in path.read_text(encoding="utf-8").splitlines())
    return total


def readme_problems(root: Path) -> list[str]:
    found = []
    real = tests_in(root)
    for name in READMES:
        text = read(root, name)
        glance = text.partition("## \U0001f4cb")[2].partition("## \U0001f6a6")[0]
        rows = [line for line in glance.split("\n") if line.startswith("|")]
        stated = rows[4].split("|")[2].strip() if len(rows) > 4 else "nothing"
        if stated != str(real):
            found.append(f"{name} states {stated} tests, there are {real}")
        for line in text.split("\n"):
            words = line.strip().removeprefix("phoenix-3dp ")
            if words != line.strip() and (words.split() or [""])[0] not in COMMANDS:
                found.append(f"{name} shows a command the program does not have: {line.strip()}")
        for link in ("docs/SCOPE.md", "docs/STATUS.md", "docs/REQUIREMENTS.md"):
            if link not in text:
                found.append(f"{name} does not link {link}")
    found += [f"{name} is missing" for name in SCRIPTS if not (root / name).is_file()]
    return found


def test_exists(root: Path, stem: str, name: str) -> bool:
    path = root / (f"{stem}.rs" if "/" in stem else f"tests/{stem}.rs")
    if not path.is_file():
        return False
    lines = path.read_text(encoding="utf-8").splitlines()
    return any(line.lstrip().startswith((f"fn {name}(", f"fn {name} (")) and "#[test]" in (before.strip() for before in lines[max(0, i - 4):i])
               for i, line in enumerate(lines))


def register_problems(root: Path) -> list[str]:
    found, rows = [], []
    for line in read(root, "docs/REQUIREMENTS.md").split("\n"):
        if line.startswith("| P3DP-"):
            cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
            if len(cells) != 7:
                found.append(f"a row of the register does not have seven cells: {line}")
            else:
                rows.append(cells)
    if len(rows) < 60:
        found.append(f"the register has only {len(rows)} requirements")
    for number, (ident, _, state, progress, evidence, test, limits) in enumerate(rows, 1):
        test = test.strip("`")
        if ident != f"P3DP-{number:03d}":
            found.append(f"{ident}: the identifiers do not run on without a gap")
        if PROGRESS.get(progress) != state:
            found.append(f"{ident}: the state {state} does not agree with the progress {progress}")
        if not (evidence in ("simulator", "host-test") and state != "planned" or evidence == "none" and state == "planned"):
            found.append(f"{ident}: the evidence {evidence} does not agree with the state {state}")
        if progress in ("partial", "blocked") and (len(limits) <= 3 or limits == "-"):
            found.append(f"{ident} says no limit")
        spec = test.removeprefix("planned:")
        stem, _, name = spec.partition("::")
        if state == "planned":
            if spec == test or not re.fullmatch("[a-z0-9_]+", name) or test_exists(root, stem, name):
                found.append(f"{ident}: a planned row names planned:file::test, a test that is not written yet")
        elif not test_exists(root, stem, name):
            found.append(f"{ident}: there is no test {test}")
    count = {key: sum(row[2] == key for row in rows) for key in ("implemented", "prototype", "planned")}
    progress = {key: sum(row[3] == key for row in rows) for key in PROGRESS}
    sentences = (f"The register has {len(rows)} requirements: {count['implemented']} implemented, {count['prototype']} prototype, "
                 f"{count['planned']} planned and 0 validated.",
                 f"By progress: {progress['done']} done, {progress['partial']} partial, {progress['pending']} pending and {progress['blocked']} blocked.")
    for name in ("docs/REQUIREMENTS.md", "docs/STATUS.md"):
        found += [f"{name} does not say: {sentence}" for sentence in sentences if sentence not in read(root, name)]
    return found


def document_problems(root: Path) -> list[str]:
    found = []
    for name in DOCUMENTS:
        text = read(root, name)
        if len(text.strip()) <= 400 or not text.startswith("#"):
            found.append(f"{name} is nearly empty or does not start with a title")
        found += [f"{name} holds {word}" for word in PRIVATE_WORDS if word in text.lower()]
        found += [f"{name} holds a date: {date}" for date in DATE.findall(text)]
    scope = read(root, "docs/SCOPE.md")
    if "\nStatus:" not in scope:
        found.append("docs/SCOPE.md does not say its status in a line that begins with Status:")
    for want in ("## purpose", "## what it does", "## what it will not do", "## where it sits", "## what it never decides", "emergency stop", "limits"):
        if want not in scope.lower():
            found.append(f"docs/SCOPE.md lacks: {want}")
    ideas = [line for line in read(root, "docs/NOT_YET.md").split("\n") if line.startswith("| ") and not line.startswith("| Idea")]
    if len(ideas) < 8:
        found.append(f"docs/NOT_YET.md has only {len(ideas)} ideas")
    for line in ideas:
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if len(cells) != 3 or any(len(cell) <= 3 for cell in cells):
            found.append(f"docs/NOT_YET.md: an idea without why and when: {line}")
    crates = len(list((root / "crates").glob("*/Cargo.toml")))
    if crates != 9:
        found.append(f"the documents say nine libraries, there are {crates}")
    for name in ("README.md", "AGENTS.md", "docs/ARCHITECTURE.md", "docs/SCOPE.md"):
        text = read(root, name)
        if "nine " not in text:
            found.append(f"{name} does not say nine")
        found += [f"{name} says: {old}" for old in ("eight libraries", "eight crates", "eight small libraries") if old in text]
    for name in ("docs/SCOPE.md", "docs/THREAT_MODEL.md", "docs/NOT_YET.md", "eh3d.project.json"):
        text = read(root, name)
        found += [f"{name} says: {old}" for old in ("no tree supports", "the slicer does not use yet", "version 0.1.0") if old in text]
    return found


def main() -> int:
    problems = readme_problems(ROOT) + register_problems(ROOT) + document_problems(ROOT)
    for problem in problems:
        print("  FAIL", problem)
    print("CHECK_DOCUMENTS=" + ("FAIL" if problems else "PASS"))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
