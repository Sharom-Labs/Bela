"""Generate examples/{jupyter,marimo,scripts} from the vendored upstream
examples (examples/upstream/, a pristine copy of sympy/sympy-notebooks).

Every generated file is upstream's file with

1. the fixes recorded in examples/patches.toml applied (each ``old`` text
   replaced by ``new``; a fix whose ``old`` text is not where the table says
   no longer applies and is reported);
2. for notebooks, the format normalised: any nbformat version becomes
   nbformat 4.5 (heading cells become markdown headings ``#``..), trailing
   newlines at the end of each code cell and trailing empty code cells are
   dropped, cell ids are ``<name>-<n>``, cell metadata and outputs are empty
   (the notebooks are stored without outputs);
3. the package swapped: the name ``sympy`` in code (a Python name token,
   not in strings or comments) becomes ``sympy_bela.sympy``, so ``import sympy`` and
   ``from sympy.x import y`` import bela; markdown keeps saying SymPy.

marimo notebooks are then generated from the Jupyter ones by
just/examples/_example_marimo.py, after the table's ``marimo-patch`` fixes (for what
a marimo app can't do that a Jupyter kernel can) are applied to the Jupyter
notebook's cells. ``just examples-sync`` (just/examples/examples_sync.py)
writes the files, or checks them with ``--check``.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))





import io
import json
import tokenize
import tomllib
from dataclasses import dataclass, field

ROOT = Path(__file__).resolve().parents[2]
EXAMPLES = ROOT / "examples"
UPSTREAM = EXAMPLES / "upstream"
PATCHES = EXAMPLES / "patches.toml"
# Generated directories (relative to examples/).
GENERATED = ("jupyter", "marimo", "scripts")


def load_table(path: Path = PATCHES) -> dict:
    return tomllib.loads(path.read_text(encoding="utf-8"))


# -- reading upstream notebooks -------------------------------------------


def _text(source, joiner: str) -> str:
    return joiner.join(source) if isinstance(source, list) else source


def read_cells(path: Path) -> list[tuple[str, str]]:
    """The (kind, source) cells of a notebook in any nbformat version:
    kind is ``code``, ``markdown`` or ``raw``; a heading cell becomes a
    markdown heading."""
    nb = json.loads(path.read_text(encoding="utf-8"))
    version = nb["nbformat"]
    if version >= 4:
        cells = nb["cells"]
    else:
        cells = [c for sheet in nb["worksheets"] for c in sheet["cells"]]
    # nbformat 2 stores lines without their newlines.
    joiner = "\n" if version <= 2 else ""
    out = []
    for cell in cells:
        kind = cell["cell_type"]
        if kind == "code":
            out.append(("code", _text(cell.get("input", cell.get("source")), joiner)))
        elif kind == "heading":
            text = _text(cell["source"], joiner)
            out.append(("markdown", "#" * cell["level"] + " " + text))
        else:
            out.append((kind, _text(cell["source"], joiner)))
    return out


# -- the package swap -------------------------------------------------------


def _ipython_line(line: str) -> bool:
    s = line.strip()
    return s.startswith(("%", "!")) or (s.endswith("?") and not s.startswith("#"))


def swap_package(source: str, *, expression_alias: bool = False) -> str:
    """Rename package tokens, and the expression alias in selected scripts.

    IPython-only lines (magics, ``!shell``, ``name?``) are left as they are.
    Symbol names inside strings are never changed.
    """
    lines = source.split("\n")
    # Mask IPython lines as comments (same length) so the rest tokenizes.
    masked = "\n".join("#" + ln[1:] if _ipython_line(ln) and ln else ln for ln in lines)
    try:
        tokens = list(tokenize.generate_tokens(io.StringIO(masked).readline))
    except (tokenize.TokenError, SyntaxError) as e:
        raise ValueError(f"cannot tokenize:\n{source}") from e
    names = {"sympy": "sympy_bela.sympy"}
    if expression_alias:
        names["e"] = "expr"
    # Late tokens first: e -> expr shifts columns of subsequent tokens.
    for tok in reversed(tokens):
        if tok.type == tokenize.NAME and tok.string in names:
            row, col = tok.start
            ln = lines[row - 1]
            lines[row - 1] = ln[:col] + names[tok.string] + ln[tok.end[1] :]
    return "\n".join(lines)


# -- recorded fixes -----------------------------------------------------------


@dataclass
class Patches:
    """The fixes for each upstream file, applied once each."""

    table: list[dict]
    problems: list[str] = field(default_factory=list)

    def for_file(self, rel: str) -> list[dict]:
        return [p for p in self.table if p["file"] == rel]

    def apply(self, rel: str, parts: list[str], cells: list[int] | None = None):
        """Apply ``rel``'s fixes to its texts (a script's one text, or a
        notebook's cell sources, numbered as upstream numbers them)."""
        parts = list(parts)
        for p in self.for_file(rel):
            want = p.get("count", 1)
            where = range(len(parts)) if p.get("cell") is None else [p["cell"]]
            where = [i for i in where if 0 <= i < len(parts)]
            found = sum(parts[i].count(p["old"]) for i in where)
            if found != want:
                at = f" in cell {p['cell']}" if p.get("cell") is not None else ""
                self.problems.append(
                    f"{rel}: fix no longer applies ({found} matches{at}, "
                    f"expected {want}): {p['why']}\n    old: {p['old']!r}"
                )
                continue
            for i in where:
                parts[i] = parts[i].replace(p["old"], p["new"])
        return parts


# -- writing ------------------------------------------------------------------


def _lines(text: str) -> list[str]:
    return text.splitlines(keepends=True)


def notebook_json(name: str, cells: list[tuple[str, str]]) -> str:
    """An nbformat 4.5 notebook without outputs, ids ``<name>-<n>``."""
    prefix = name.replace("_", "-")[:20]
    out = []
    for i, (kind, source) in enumerate(cells):
        cell = {
            "cell_type": kind,
            "id": f"{prefix}-{i:02d}",
            "metadata": {},
            "source": _lines(source),
        }
        if kind == "code":
            cell["execution_count"] = None
            cell["outputs"] = []
        out.append(cell)
    nb = {
        "cells": out,
        "metadata": {
            "kernelspec": {
                "display_name": "Python 3",
                "language": "python",
                "name": "python3",
            },
            "language_info": {"name": "python"},
        },
        "nbformat": 4,
        "nbformat_minor": 5,
    }
    return json.dumps(nb, indent=1, ensure_ascii=False) + "\n"


def convert_notebook(rel: str, path: Path, patches: Patches) -> str:
    cells = read_cells(path)
    sources = patches.apply(rel, [s for _, s in cells])
    cells = [(k, s) for (k, _), s in zip(cells, sources)]
    while cells and cells[-1][0] == "code" and not cells[-1][1].strip():
        cells.pop()
    cells = [
        (k, swap_package(s.rstrip("\n"))) if k == "code" else (k, s) for k, s in cells
    ]
    return notebook_json(path.stem, cells)


def convert_script(
    rel: str, path: Path, patches: Patches, *, expression_alias: bool
) -> str:
    (text,) = patches.apply(rel, [path.read_text(encoding="utf-8")])
    return swap_package(text, expression_alias=expression_alias)


def marimo_patched(rel: str, nb_text: str, patches: Patches) -> str:
    """The Jupyter notebook ``nb_text`` with ``rel``'s marimo-only fixes."""
    if not patches.for_file(rel):
        return nb_text
    nb = json.loads(nb_text)
    sources = patches.apply(rel, ["".join(c["source"]) for c in nb["cells"]])
    for cell, source in zip(nb["cells"], sources):
        cell["source"] = _lines(source)
    return json.dumps(nb, indent=1, ensure_ascii=False) + "\n"


def classify(upstream: Path, table: dict) -> list[str]:
    """Problems with the table's lists of upstream files: a file it names
    that upstream lacks, or an upstream file it doesn't classify."""
    named = {*table["notebooks"], *table["scripts"], *table["left-out"]}
    present = {
        p.relative_to(upstream).as_posix()
        for p in upstream.rglob("*")
        if p.is_file() and p.name != "UPSTREAM"
    }
    problems = [
        f"{rel}: listed in patches.toml, missing upstream"
        for rel in sorted(named - present)
    ]
    problems += [
        f"{rel}: new upstream file; add it to `notebooks`, `scripts` or "
        "`left-out` in examples/patches.toml"
        for rel in sorted(present - named)
    ]
    return problems


def generate(upstream: Path = UPSTREAM, table: dict | None = None):
    """``({path relative to examples/: text}, problems)`` for every
    generated file: Jupyter notebooks, marimo notebooks and scripts."""
    from just.examples import _example_marimo

    table = load_table() if table is None else table
    patches = Patches(table.get("patch", []))
    marimo = Patches(table.get("marimo-patch", []))
    problems = classify(upstream, table)
    files: dict[str, str] = {}
    for rel in table["notebooks"]:
        path = upstream / rel
        if not path.exists():
            continue
        text = convert_notebook(rel, path, patches)
        files[f"jupyter/{path.stem}.ipynb"] = text
        text = marimo_patched(rel, text, marimo)
        files[f"marimo/{path.stem}.py"] = _example_marimo.generate_text(text)
    aliases = set(table.get("expression-alias-scripts", []))
    for rel in table["scripts"]:
        path = upstream / rel
        if path.exists():
            files[f"scripts/{rel}"] = convert_script(
                rel, path, patches, expression_alias=rel in aliases
            )
    problems += [
        f"{rel}: expression alias listed for a file that is not a generated script"
        for rel in sorted(aliases - set(table["scripts"]))
    ]
    known = {p["file"] for p in patches.table + marimo.table}
    problems += [
        f"{rel}: patched in patches.toml but not generated"
        for rel in sorted(known - {*table["notebooks"], *table["scripts"]})
    ]
    return files, problems + patches.problems + marimo.problems


def generated_files() -> set[str]:
    """The generated files currently in examples/ (relative paths)."""
    return {
        p.relative_to(EXAMPLES).as_posix()
        for d in GENERATED
        for p in (EXAMPLES / d).rglob("*")
        if p.is_file() and "__pycache__" not in p.parts and p.suffix != ".pyc"
    }
