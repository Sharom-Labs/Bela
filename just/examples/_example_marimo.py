"""Generate examples/marimo/<name>.py from examples/jupyter/<name>.ipynb.

The marimo notebook has the Jupyter notebook's cells, in the same order,
with the same markdown. Code cells change only where marimo requires it,
mechanically:

* ``from M import *`` (marimo forbids star imports) lists the names the
  notebook uses from ``M``;
* IPython's ``_`` (the previous cell's output) and ``Out[n]`` (the n-th
  cell's) become a name: that cell's last expression is also stored as
  ``out_<cell>``;
* IPython-only lines (magics, ``name?``) become comments;
* a name one cell imports twice keeps its last import only;
* a name defined in several cells (marimo requires one defining cell) is
  renamed by marimo's own ipynb converter, which also writes the file
  (it reformats the cells it renames in, dropping their comments, and
  drops imports an earlier cell already made).

just/examples/_example_generate.py calls this (``just examples-sync --regenerate``
regenerates every file); tests/py/examples/test_examples*.py check that the
committed files are what it generates.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))





import ast
import importlib
import io
import json
import re
import tokenize


def _code_names(cells: list[str]) -> tuple[set[str], set[str]]:
    """Names the code loads, and names it binds itself (assignments,
    definitions, explicit imports)."""
    loads, binds = set(), set()
    for src in cells:
        for node in ast.walk(ast.parse(src)):
            if isinstance(node, ast.Name):
                (loads if isinstance(node.ctx, ast.Load) else binds).add(node.id)
            elif isinstance(node, (ast.FunctionDef, ast.ClassDef)):
                binds.add(node.name)
            elif isinstance(node, ast.alias) and node.name != "*":
                binds.add((node.asname or node.name).split(".")[0])
            elif isinstance(node, ast.arg):
                binds.add(node.arg)
    return loads, binds


def _public(module: str) -> list[str]:
    mod = importlib.import_module(module)
    names = getattr(mod, "__all__", None)
    if names is None:
        names = [n for n in dir(mod) if not n.startswith("_")]
    return list(names)


def expand_star_imports(cells: list[str]) -> list[str]:
    """Each ``from M import *`` imports, explicitly, the names the notebook
    loads but doesn't bind that ``M`` is the last star import to provide."""
    builtins = set(dir(__builtins__))
    stars = []  # (cell index, node) in order
    for i, src in enumerate(cells):
        for node in ast.walk(ast.parse(src)):
            if isinstance(node, ast.ImportFrom) and node.names[0].name == "*":
                stars.append((i, node))
    owner: dict[tuple[int, int], set[str]] = {}
    bound: set[str] = set()
    for i, src in enumerate(cells):
        loads, binds = _code_names([src])
        # A name the cell uses that no earlier cell bound comes from the
        # last star import so far (this cell's included) that provides it.
        for name in sorted(loads - bound - builtins):
            last = None
            for j, node in stars:
                if j <= i and name in _public(node.module):
                    last = (j, node.lineno)
            if last is not None:
                owner.setdefault(last, set()).add(name)
        bound |= binds
    out = []
    for i, src in enumerate(cells):
        lines = src.split("\n")
        for j, node in [(j, n) for j, n in stars if j == i]:
            names = sorted(owner.get((i, node.lineno), ()))
            indent = lines[node.lineno - 1][: node.col_offset]
            if names:
                body = "".join(f"{indent}    {n},\n" for n in names)
                text = f"{indent}from {node.module} import (\n{body}{indent})"
            else:
                text = f"{indent}import {node.module}  # nothing used from *"
            lines[node.lineno - 1] = text
        out.append("\n".join(lines))
    return out


def _uses_last_output(src: str) -> bool:
    return any(
        isinstance(n, ast.Name) and n.id == "_" and isinstance(n.ctx, ast.Load)
        for n in ast.walk(ast.parse(src))
    )


def _rename_underscore(src: str, name: str) -> str:
    tokens = list(tokenize.generate_tokens(io.StringIO(src).readline))
    out = [
        t._replace(string=name) if t.type == tokenize.NAME and t.string == "_" else t
        for t in tokens
    ]
    return tokenize.untokenize(out)


OUT = re.compile(r"\bOut\[(\d+)\]")


def _ipython_only(line: str) -> bool:
    """A line of IPython syntax that is not Python: a magic, a ``!shell``
    command, or ``name?``/``name??`` help."""
    s = line.strip()
    return s.startswith(("%", "!")) or (s.endswith("?") and not s.startswith("#"))


def comment_ipython(src: str) -> str:
    """IPython-only lines as comments (marimo runs Python only)."""
    return "\n".join(
        f"# (IPython only) {ln.strip()}" if _ipython_only(ln) else ln
        for ln in src.split("\n")
    )


def _bind_output(src: str, name: str) -> str:
    """``src`` with its last expression also assigned to ``name``."""
    tree = ast.parse(src)
    last = tree.body[-1]
    assert isinstance(last, ast.Expr), src
    lines = src.split("\n")
    start, end = last.lineno - 1, last.end_lineno
    expr = "\n".join(lines[start:end])
    lines[start:end] = [f"{name} = {expr}", name]
    return "\n".join(lines)


def name_last_outputs(cells: list[str | None]) -> list[str | None]:
    """IPython's ``_`` (the previous code cell's output) and ``Out[n]``
    (the output of the n-th code cell run, for a notebook run top to
    bottom) as a name, ``out_<cell>``, that cell binds. ``None`` marks
    markdown."""
    cells = list(cells)
    code = [i for i, src in enumerate(cells) if src is not None]
    bound: set[int] = set()

    def name_for(j: int) -> str:
        if j not in bound:
            cells[j] = _bind_output(cells[j], f"out_{j}")
            bound.add(j)
        return f"out_{j}"

    for k, i in enumerate(code):
        src = cells[i]
        if k and _uses_last_output(src):
            src = _rename_underscore(src, name_for(code[k - 1]))
        src = OUT.sub(lambda m: name_for(code[int(m.group(1)) - 1]), src)
        cells[i] = src
    return cells


def drop_reimports(src: str) -> str:
    """A name a cell imports twice keeps only its last import (marimo's
    converter would drop both)."""
    tree = ast.parse(src)
    imports = [n for n in tree.body if isinstance(n, (ast.Import, ast.ImportFrom))]
    lines = src.split("\n")
    for k, node in reversed(list(enumerate(imports))):
        later = {a.asname or a.name for n in imports[k + 1 :] for a in n.names}
        keep = [a for a in node.names if (a.asname or a.name) not in later]
        if len(keep) == len(node.names):
            continue
        start, end = node.lineno - 1, node.end_lineno
        if keep:
            node.names = keep
            lines[start:end] = [ast.unparse(node)]
        else:
            del lines[start:end]
    return "\n".join(lines)


def marimo_cells(nb_text: str) -> list[tuple[str, str]]:
    """The (kind, source) cells of the marimo notebook for the Jupyter
    notebook ``nb_text``, before marimo's converter: kind is ``code`` or
    ``markdown`` (a raw cell's text becomes markdown)."""
    nb = json.loads(nb_text)
    kinds = ["code" if c["cell_type"] == "code" else "markdown" for c in nb["cells"]]
    sources = ["".join(c["source"]) for c in nb["cells"]]
    code = [comment_ipython(s) if k == "code" else None for k, s in zip(kinds, sources)]
    code = name_last_outputs(code)
    indices = [i for i, s in enumerate(code) if s is not None]
    expanded = expand_star_imports([code[i] for i in indices])
    for i, src in zip(indices, expanded):
        code[i] = drop_reimports(src)
    return [
        ("code", c) if k == "code" else ("markdown", s)
        for k, s, c in zip(kinds, sources, code)
    ]


def generate(nb_path: Path) -> str:
    """The marimo notebook's source for the Jupyter notebook at ``nb_path``."""
    return generate_text(Path(nb_path).read_text(encoding="utf-8"))


def generate_text(nb_text: str) -> str:
    """The marimo notebook's source for the Jupyter notebook ``nb_text``."""
    from marimo._convert.converters import MarimoConvert

    cells = [
        {"cell_type": kind, "metadata": {}, "source": src}
        for kind, src in marimo_cells(nb_text)
    ]
    notebook = {"cells": cells, "metadata": {}, "nbformat": 4, "nbformat_minor": 5}
    return MarimoConvert.from_ipynb(json.dumps(notebook)).to_py()
