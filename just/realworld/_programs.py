"""Turn notebook and snippet text into runnable cells (inert text processing).

Nothing here executes item code. Notebooks (nbformat 2 to 4) become a list of
code cells. IPython-only syntax is rewritten to the plain Python that IPython
would run, without side effects outside the item: shell escapes, help queries
and display/configuration magics become no-ops, `%time stmt` and `%%timeit`
bodies run once, `%pylab` becomes its imports, `%%writefile` writes into the
item's temp dir. Cells in another language (`%%bash`, `%%html`, ...) and cells
that still do not parse are dropped with a note; Python 2 code makes the whole
item unrunnable.
"""

from __future__ import annotations

import ast
import builtins
import hashlib
import json
import re
import symtable
import warnings

MAX_CODE = 2_000_000
MAX_CELLS = 1000

RUN_BODY = {"time", "timeit", "capture", "prun", "debug", "prun", "memit", "px"}
OTHER_LANGUAGE = {
    "bash", "sh", "script", "html", "latex", "markdown", "javascript", "js",
    "svg", "perl", "ruby", "cython", "julia", "R", "octave", "matlab", "sql",
    "python2", "pypy", "file", "system", "cmd", "powershell", "writefile_html",
}
PYLAB = "import numpy\nimport numpy as np\nimport matplotlib\nimport matplotlib.pyplot as plt\nfrom pylab import *"
TIMING = re.compile(r"^(?:-[a-zA-Z]+(?:\s+\d+)?\s+)*")
ASSIGN_MAGIC = re.compile(r"^(\s*)([\w.,\s\[\]()]+?)\s*=\s*(!|%)")
HELP = re.compile(r"^\s*(?:\?{1,2}[\w.]+|[\w.\[\]()]+\?{1,2})\s*$")
PY2_MESSAGES = (
    "Missing parentheses in call to 'print'",
    "Missing parentheses in call to 'exec'",
    "leading zeros in decimal integer literals",
    "multiple exception types must be parenthesized",
)
PY2_SYNTAX = re.compile(
    r"^\s*print\s+[^\s(=,.)\[]|^\s*print\s*$|^\s*print\s*>>|^\s*exec\s+[\"'\w]"
    r"|except\s+[\w.]+\s*,\s*\w+\s*:|^\s*raise\s+\w+\s*,|`[^`\n]+`|\bur[\"']",
    re.MULTILINE,
)


def notebook_cells(text: str) -> tuple[list[str] | None, str | None]:
    """Code cells of an nbformat 2-4 notebook (or the text of a script)."""
    if not text.lstrip().startswith("{"):
        return [text], None
    try:
        doc = json.loads(text)
    except ValueError:
        return None, "unparseable notebook JSON"
    if not isinstance(doc, dict):
        return None, "unparseable notebook JSON"
    if isinstance(doc.get("cells"), list):
        cells, key = doc["cells"], "source"
    elif isinstance(doc.get("worksheets"), list):
        cells = [c for ws in doc["worksheets"] if isinstance(ws, dict) for c in ws.get("cells", [])]
        key = "input"
    else:
        return None, "not a notebook"
    out = []
    for c in cells:
        if not isinstance(c, dict) or c.get("cell_type") != "code":
            continue
        src = c.get(key, c.get("source", ""))
        out.append("".join(src) if isinstance(src, list) else str(src))
    return out, None


def _cell_magic(lines: list[str], first: int) -> tuple[str | None, list[str]]:
    head = lines[first].strip()[2:]
    name, _, rest = head.partition(" ")
    body = lines[first + 1 :]
    if name in RUN_BODY:
        return "\n".join(body), [f"cell magic %%{name} ran once"]
    if name in ("writefile", "file"):
        args = rest.split()
        mode = "a" if "-a" in args or "--append" in args else "w"
        names = [a for a in args if not a.startswith("-")]
        if not names:
            return None, ["cell magic %%writefile without a file name"]
        text = "\n".join(body) + "\n"
        code = f"with open({names[-1]!r}, {mode!r}) as _writefile:\n    _writefile.write({text!r})"
        return code, ["cell magic %%writefile into the temp dir"]
    if name in OTHER_LANGUAGE or name.lower() in OTHER_LANGUAGE:
        return None, [f"cell magic %%{name} (not Python)"]
    return None, [f"unknown cell magic %%{name}"]


def _line_magic(stripped: str, indent: str) -> tuple[str, str]:
    name, _, rest = stripped[1:].partition(" ")
    name = name.lstrip("%")
    rest = rest.strip()
    if name in ("time", "timeit", "prun", "memit") and rest:
        return indent + TIMING.sub("", rest), f"%{name} ran once"
    if name == "pylab":
        return "\n".join(indent + line for line in PYLAB.splitlines()), "%pylab imports"
    return indent + "pass", f"line magic %{name}"


def transform(cell: str) -> tuple[str | None, list[str]]:
    """IPython syntax to plain Python. Returns (code or None if dropped, notes)."""
    lines = cell.splitlines()
    first = next((i for i, l in enumerate(lines) if l.strip()), None)
    if first is None:
        return "", []
    notes: list[str] = []
    if lines[first].lstrip().startswith("%%"):
        code, why = _cell_magic(lines, first)
        if code is None:
            return None, why
        notes += why
        if why[0].startswith("cell magic %%writefile"):
            return code, notes
        lines = code.splitlines()
    out = []
    for line in lines:
        stripped = line.lstrip()
        indent = line[: len(line) - len(stripped)]
        if m := ASSIGN_MAGIC.match(line):
            out.append(f"{m.group(1)}{m.group(2)} = []")
            notes.append("captured shell or magic output replaced by []")
        elif stripped.startswith("!"):
            out.append(indent + "pass")
            notes.append("shell escape")
        elif stripped.startswith("%"):
            code, note = _line_magic(stripped, indent)
            out.append(code)
            notes.append(note)
        elif HELP.match(line):
            out.append(indent + "pass")
            notes.append("help query")
        else:
            out.append(line)
    return "\n".join(out), notes


def parse_problem(code: str) -> str | None:
    """None if the code parses; else 'python2' or 'syntax'."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            ast.parse(code)
            return None
        except SyntaxError as exc:
            message = exc.msg or ""
            if any(m in message for m in PY2_MESSAGES) or PY2_SYNTAX.search(code):
                return "python2"
            return "syntax"
        except (ValueError, RecursionError, MemoryError):
            return "syntax"


def quoted_outputs(code):
    """Indices of post blocks that look like quoted output, not Python to run.

    A notebook code cell has stronger provenance; this heuristic applies
    only to Markdown blocks from posts. Star imports obscure what was bound.
    """
    tables = [symtable.symtable(cell, "<post block>", "exec") for cell in code]
    trees = [ast.parse(cell) for cell in code]
    bound = set(dir(builtins)) | {"_", "display", "get_ipython", "__name__"}
    for tree in trees:
        for n in ast.walk(tree):
            if isinstance(n, ast.alias) and n.name == "*":
                return []
            if not isinstance(n, ast.Call):
                continue
            if isinstance(n.func, ast.Name) and n.func.id in {"exec", "globals", "locals"}:
                return []
            name = n.func.id if isinstance(n.func, ast.Name) else getattr(n.func, "attr", None)
            if name == "var":
                if not n.args or not isinstance(n.args[0], ast.Constant) or not isinstance(n.args[0].value, str):
                    return []
                bound.update(re.findall(r"\b[A-Za-z_]\w*\b", n.args[0].value))
    for table in tables:
        bound.update(s.get_name() for s in table.get_symbols() if s.is_assigned() or s.is_imported() or s.is_namespace())
    return [
        i for i, (table, tree) in enumerate(zip(tables, trees))
        if len(tree.body) == 1 and isinstance(tree.body[0], ast.Expr)
        and any(s.is_referenced() and s.get_name() not in bound for s in table.get_symbols())
    ]


def build(cells: list[str], *, require_sympy: bool = True, post: bool = False) -> dict:
    """Cells to a runnable program, or {'skip': reason}."""
    code, notes, dropped, bad = [], [], 0, 0
    for cell in cells[:MAX_CELLS]:
        transformed, why = transform(cell)
        notes.extend(why)
        if transformed is None:
            dropped += 1
            continue
        if not transformed.strip():
            continue
        problem = parse_problem(transformed)
        if problem == "python2":
            return {"skip": "Python 2"}
        if problem == "syntax":
            bad += 1
            continue
        code.append(transformed)
    if len(cells) > MAX_CELLS:
        notes.append(f"truncated to {MAX_CELLS} cells")
    if bad:
        notes.append(f"{bad} unparseable cell(s) dropped")
    if not code:
        return {"skip": "no runnable code cells" if (bad or dropped) else "no code cells"}
    if sum(map(len, code)) > MAX_CODE:
        return {"skip": "code larger than 2 MB"}
    projection = {}
    if post:
        try:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", SyntaxWarning)
                quoted = quoted_outputs(code)
        except (SyntaxError, ValueError, RecursionError, MemoryError):
            quoted = []  # fail open on ambiguous or too deeply nested source
        if quoted:
            keep = [i for i in range(len(code)) if i not in quoted]
            if not keep:
                return {"skip": "only quoted output blocks"}
            if keep == list(range(len(keep))):
                projection["reference_prefix_sha256"] = hashlib.sha256("\n".join(code).encode()).hexdigest()
            code = [code[i] for i in keep]
            dropped += len(quoted)
            notes.append("quoted output block(s) dropped: " + ", ".join(map(str, quoted)))
    joined = "\n".join(code)
    if require_sympy and not re.search(r"\bsympy\b", joined):
        return {"skip": "does not use sympy"}
    return {
        "cells": code,
        "numpy": bool(re.search(r"\bnumpy\b|%pylab", joined)),
        "dropped_cells": dropped + bad,
        "notes": sorted(set(notes)),
        "code_sha256": hashlib.sha256(joined.encode()).hexdigest(),
        **projection,
    }


def calls(code: str, limit: int = 8) -> list[str]:
    """The functions a cell calls, outermost first (for the heavy index)."""
    try:
        tree = ast.parse(code)
    except (SyntaxError, ValueError, RecursionError):
        return []
    names = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Call):
            try:
                text = ast.unparse(node.func)
            except (ValueError, RecursionError):
                continue
            text = text if len(text) <= 48 else text[:45] + "..."
            if text not in names:
                names.append(text)
        if len(names) >= limit:
            break
    return names
