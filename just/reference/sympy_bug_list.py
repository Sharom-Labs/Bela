# /// script
# requires-python = ">=3.12"
# ///
"""Make docs/sympy-bugs.md from docs/sympy-bugs.json, and count the rows.

just gen-sympy-bug-list [--check]
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
from collections import Counter

ROOT = Path(__file__).resolve().parents[2]

# A convention is not a bug: it has a section of its own, and no count adds it.
KINDS = {
    "wrong answer": "Wrong answers",
    "crash or hang": "Crashes and hangs",
    "lost result": "Lost solutions and results",
}
CONVENTION = "convention"
STATUSES = ("corrected", "partly", "same fault")
FIELDS = ("id", "area", "kind", "input", "sympy", "right", "bela", "status", "page")
# Whether the input of a bug fails on SymPy's development version too.
DEVELOPMENT = ("fails", "corrected", "not run")
# Findings that are no bugs by the definition of the list, in a section of their own.
OTHER_KINDS = {"slow": "Slow", "nondeterministic": "Different from run to run"}
OTHER_FIELDS = ("id", "kind", "input", "finding")


def counts(rows: list[dict]) -> dict:
    """Count the bugs by kind, status, and area, without the conventions."""
    bugs = [row for row in rows if row["kind"] != CONVENTION]

    def by(field: str, names) -> dict:
        found = Counter(row[field] for row in bugs)
        return {name: found[name] for name in names}

    return {
        "bugs": len(bugs),
        "conventions": len(rows) - len(bugs),
        "kind": by("kind", KINDS),
        "status": by("status", STATUSES),
        "area": by("area", dict.fromkeys(row["area"] for row in rows)),
        "development": {
            name: sum(row.get("development", "not run") == name for row in bugs)
            for name in DEVELOPMENT
        },
    }


def check_rows(rows: list[dict], root: Path) -> None:
    seen = set()
    for row in rows:
        name = row.get("id")
        if missing := [field for field in FIELDS if field not in row]:
            raise ValueError(f"row {name} lacks {', '.join(missing)}")
        if name in seen:
            raise ValueError(f"two rows have the id {name}")
        seen.add(name)
        if row["kind"] not in (*KINDS, CONVENTION):
            raise ValueError(f"row {name} has an unknown kind: {row['kind']}")
        if row["status"] not in STATUSES and row["kind"] != CONVENTION:
            raise ValueError(f"row {name} has an unknown status: {row['status']}")
        if row["page"] and not (root / "docs" / row["page"]).is_file():
            raise ValueError(f"row {name} links to a missing page: {row['page']}")
        if row.get("development", "not run") not in DEVELOPMENT:
            raise ValueError(f"row {name} has an unknown development status")


def check_other(rows: list[dict]) -> None:
    for row in rows:
        if missing := [field for field in OTHER_FIELDS if field not in row]:
            raise ValueError(f"row {row.get('id')} lacks {', '.join(missing)}")
        if row["kind"] not in OTHER_KINDS:
            raise ValueError(f"row {row['id']} has an unknown kind: {row['kind']}")


def cell(text: str) -> str:
    return " ".join(text.split()).replace("|", "\\|")


def code(text: str) -> str:
    """Put text in a code span that may itself hold a backquote."""
    mark = "``" if "`" in text else "`"
    return f"{mark}{cell(text)}{mark}"


def prose(text: str) -> str:
    """Escape what Markdown would read as emphasis or HTML, but not in code spans."""
    parts = cell(text).split("`")
    for place in range(0, len(parts), 2):
        for mark in "*_<":
            parts[place] = parts[place].replace(mark, f"\\{mark}")
    return "`".join(parts)


def program(text: str) -> str:
    """Give each line of a definition a code span, with its indentation."""
    return "".join(
        "&nbsp;" * (len(line) - len(line.lstrip())) + code(line) + "<br>"
        for line in text.splitlines()
    )


def table(rows: list[dict]) -> list[str]:
    names = ["Input", "SymPy 1.14.0", "Right", "Bela", "Status"]
    bugs = any(row["kind"] != CONVENTION for row in rows)
    if bugs:
        names.append("Development version")
    lines = [f"| {' | '.join(names)} |", f"| {' | '.join('---' for _ in names)} |"]
    for row in rows:
        before = program(row.get("setup", ""))
        notes = [row["note"]] if row.get("note") else []
        if row.get("recorded"):
            notes.append("From the record, not run again for this list.")
        if row.get("known_to_sympy"):
            notes.append("Also known to the SymPy project.")
        status = row["status"]
        if row["page"]:
            status = f"[{status}]({row['page']})"
        cells = [
            f'<a id="{row["id"]}"></a>{before}{code(row["input"])}',
            code(row["sympy"]),
            prose(
                " ".join([row["right"], *([f"({' '.join(notes)})"] if notes else [])])
            ),
            code(row["bela"]),
            status,
            *([row.get("development", "not run")] if bugs else []),
        ]
        lines.append(f"| {' | '.join(cells)} |")
    return lines


def count_tables(rows: list[dict]) -> list[str]:
    total = counts(rows)
    bugs = [row for row in rows if row["kind"] != CONVENTION]
    lines = [
        f"| Kind | {' | '.join(s.capitalize() for s in STATUSES)} | All |",
        "| --- | ---: | ---: | ---: | ---: |",
    ]
    for kind, title in KINDS.items():
        found = Counter(row["status"] for row in bugs if row["kind"] == kind)
        numbers = [found[status] for status in STATUSES]
        lines.append(f"| {title} | {' | '.join(map(str, numbers))} | {sum(numbers)} |")
    numbers = [*total["status"].values(), total["bugs"]]
    lines += [f"| **All** | {' | '.join(f'**{n}**' for n in numbers)} |", ""]
    lines += [
        "| Area | Wrong answers | Crashes and hangs | Lost results | All |",
        "| --- | ---: | ---: | ---: | ---: |",
    ]
    for area, number in total["area"].items():
        found = Counter(row["kind"] for row in bugs if row["area"] == area)
        if number:
            by_kind = " | ".join(str(found[kind]) for kind in KINDS)
            lines.append(f"| {area} | {by_kind} | {number} |")
    lines += ["", "| SymPy's development version | All |", "| --- | ---: |"]
    lines += [f"| {k.capitalize()} | {n} |" for k, n in total["development"].items()]
    return lines


def other_table(rows: list[dict]) -> list[str]:
    lines = ["| Input | Finding |", "| --- | --- |"]
    for row in rows:
        text = f"{program(row.get('setup', ''))}{code(row['input'])}"
        lines.append(f'| <a id="{row["id"]}"></a>{text} | {prose(row["finding"])} |')
    return lines


def list_text(data: dict) -> str:
    rows = data["rows"]
    lines = [
        "# Bugs in SymPy that sympy-Bela's authors found",
        "",
        "<!-- Generated by just/reference/sympy_bug_list.py; edit sympy-bugs.json. -->",
        "",
        *data["introduction"],
        "",
        "## Counts",
        "",
        *count_tables(rows),
        "",
        f"The {counts(rows)['conventions']} conventions at the end are not in these tables.",
        "",
        "## Where Bela still has the fault, or has no answer",
        "",
    ]
    left = [
        row
        for row in rows
        if row["status"] in STATUSES[1:] and row["kind"] != CONVENTION
    ]
    lines += [
        f"- {code(row['input'])} ({row['area']}): [{row['status']}](#{row['id']})"
        for row in left
    ] or ["None of the rows."]
    for kind, title in KINDS.items():
        lines += ["", f"## {title}"]
        for area in dict.fromkeys(row["area"] for row in rows):
            part = [r for r in rows if r["kind"] == kind and r["area"] == area]
            if part:
                lines += ["", f"### {title}: {area}", "", *table(part)]
    lines += ["", "## Conventions, not counted as bugs", "", *data["conventions"], ""]
    lines += table([row for row in rows if row["kind"] == CONVENTION])
    if other := data.get("other_rows"):
        lines += ["", "## Slow or nondeterministic, not counted as bugs", ""]
        lines += data["other"]
        for kind, title in OTHER_KINDS.items():
            part = [row for row in other if row["kind"] == kind]
            lines += ["", f"### {title}", "", *other_table(part)]
    return "\n".join(lines) + "\n"


def generate(root: Path = ROOT, *, check: bool = False) -> None:
    source = root / "docs/sympy-bugs.json"
    page = root / "docs/sympy-bugs.md"
    data = json.loads(source.read_text(encoding="utf-8"))
    check_rows(data["rows"], root)
    check_other(data.get("other_rows", []))
    total = counts(data["rows"])
    text = list_text(data)
    if check:
        if data.get("counts") != total or page.read_text(encoding="utf-8") != text:
            raise ValueError("SymPy bug list is stale; run just gen-sympy-bug-list")
        return
    data["counts"] = total
    source.write_text(
        json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    page.write_text(text, encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    try:
        generate(check=args.check)
    except (ValueError, OSError, KeyError) as error:
        parser.exit(1, f"sympy-bug-list: {error}\n")


if __name__ == "__main__":
    main()
