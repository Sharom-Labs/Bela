# /// script
# requires-python = ">=3.12"
# ///
"""Translate our extension of Rubi's rules, which are proved in Lean, for bela-rubi.

The rules are kept in Rubi's own form in the folder `rubi-extension` of
https://github.com/Sharom-Labs/OSR-Lean, one marker with the rule's name before
each, and `data/rubi-extension.tsv` says of each what gap it fills. Rules
that need another form here are corrected by corrections.toml, which gives the
reasons.

    python just/rubi/rubi_extension.py <clone of OSR-Lean> [--commit <commit>]

writes crates/bela-rubi/rules/extension.m.
"""

from __future__ import annotations

import argparse
import csv
import io
import re
import subprocess
from pathlib import Path

from rubi_corrections import ExtensionCorrections
from rubi_parse import fullform, int_rules, parse_cells

OUT = Path(__file__).resolve().parents[2] / "crates/bela-rubi/rules/extension.m"
MARKER = re.compile(r"\(\* (integration\.rubiExtension\w+) \*\)")
PREFIX = "integration.rubiExtension"


def git(clone: Path, *args: str) -> str:
    return subprocess.run(
        ["git", "-C", str(clone), *args], check=True, capture_output=True, text=True
    ).stdout


def distributed(e):
    """`Dist[u, v, x]` as `u \\[Star] v`, which Rubi's rules have."""
    if not isinstance(e, list) or e[:1] == ["String"]:
        return e
    e = [distributed(a) for a in e]
    return ["Star", e[1], e[2]] if e[0] == "Dist" and len(e) == 4 else e


def rules_of(name: str, text: str) -> list:
    statements, errors = parse_cells(Path(name), [text])
    rules = [distributed(r) for s in statements for r in int_rules(s)]
    if errors or not rules or len(statements) != len(rules):
        raise SystemExit(f"{name}: not only rules: {errors}")
    return rules


def translate(clone: Path, commit: str) -> tuple[list[str], int]:
    commit = git(clone, "rev-parse", f"{commit}^{{commit}}").strip()
    table = git(clone, "show", f"{commit}:data/rubi-extension.tsv")
    known = {r["id"] for r in csv.DictReader(io.StringIO(table), delimiter="\t")}
    files = [
        f
        for f in git(clone, "ls-tree", "--name-only", commit, "rubi-extension/").split()
        if f.endswith(".m")
    ]
    lines = [
        "(* Rules that extend Rubi, translated by just/rubi/rubi_extension.py from *)",
        f"(* https://github.com/Sharom-Labs/OSR-Lean, commit {commit}. *)",
        "(* They are not part of Rubi. Each is proved in Lean there, under its name. *)",
        "(* One rule per line in FullForm, as in rubi.m, after a line with its name. *)",
        "(* Corrected by just/rubi/corrections.toml, which gives the reasons. A rule *)",
        "(* with a + after its name is added there, and not proved. *)",
    ]
    corrections, seen = ExtensionCorrections.load(), set()
    for file in sorted(files, key=lambda f: [int(n) for n in re.findall(r"\d+", f)]):
        parts = MARKER.split(git(clone, "show", f"{commit}:{file}"))
        lines.append(f"(* section {Path(file).stem} *)")
        for name, text in zip(parts[1::2], parts[2::2], strict=True):
            if name in seen or name not in known:
                raise SystemExit(f"{file}: {name} is there twice or not in the table")
            seen.add(name)
            short = name.removeprefix(PREFIX)
            text = corrections.apply(short, text)
            if text is None:
                continue
            if short in corrections.credits:
                lines.append(f"(* {corrections.credits[short]} *)")
            for number, rule in enumerate(rules_of(name, text)):
                lines += [f"(* rule {short}{'+' * number} *)", fullform(rule)]
    if known != seen:
        raise SystemExit(f"only in the table: {sorted(known - seen)}")
    corrections.assert_all_used()
    return lines, len(seen)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("clone", type=Path)
    parser.add_argument("--commit", default="HEAD")
    parser.add_argument("--out", type=Path, default=OUT)
    args = parser.parse_args()
    lines, count = translate(args.clone, args.commit)
    args.out.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"translated {count} rules to {args.out}")


if __name__ == "__main__":
    main()
