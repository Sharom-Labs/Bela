"""Corpus sources: each yields item records (runnable or with a skip reason).

An item is a dict with:
  id               "<source>:<stable key>"
  source           stack | marimo | stackoverflow | fricas | reduce | fungrim | known_good
  origin           where it came from (repository and path, post id, problem id)
  licenses         SPDX-like licence names
  redistributable  False for CC BY-SA posts: local evaluation only, never in
                   a committed or published file
  cells, numpy, dropped_cells, notes, code_sha256   (runnable items)
  skip             the reason an item cannot run (unrunnable items)

Nothing here executes item code.
"""

from __future__ import annotations

import ast
import gzip
import html
import json
import re
import sys
import warnings
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT)]

from just.benchmarks.speed_corpora import permissive  # noqa: E402
from just.realworld import _programs  # noqa: E402

PROBLEM_LICENCES = {
    "fricas": ["BSD-3-Clause"],
    "reduce": ["BSD-2-Clause"],
    "fungrim": ["MIT"],
}


def _jsonl(path: Path):
    opener = gzip.open if path.suffix == ".gz" else open
    with opener(path, "rt", encoding="utf-8") as stream:
        for line in stream:
            if line.strip():
                yield json.loads(line)


def stack(dataset: Path):
    """The Stack notebooks; licence decides only whether an item is redistributable."""
    shards = sorted(dataset.glob("*.jsonl.gz"))
    if not shards:
        raise FileNotFoundError(f"no the-stack shards under {dataset}")
    for shard in shards:
        for row in _jsonl(shard):
            item = {
                "id": f"stack:{row['hexsha']}",
                "source": "stack",
                "origin": {
                    "repo": row.get("max_stars_repo_name"),
                    "path": row.get("max_stars_repo_path"),
                    "head": row.get("max_stars_repo_head_hexsha"),
                },
                "licenses": row.get("max_stars_repo_licenses"),
                "redistributable": True,
            }
            # Non-permissive (GPL, unlicensed) code is a fine test input: run
            # locally, never redistributed (user decision 2026-12-15).
            item["redistributable"] = permissive(item["licenses"])
            cells, problem = _programs.notebook_cells(row.get("content") or "")
            if cells is None:
                yield {**item, "skip": problem}
                continue
            yield {**item, **_programs.build(cells)}


MARIMO_ONLY = re.compile(r"^\s*(?:mo\.md\(|import marimo as mo\s*$)", re.DOTALL)


def marimo_cells(text: str) -> list[str] | None:
    """Bodies of `@app.cell` functions, minus marimo's own markdown cells."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            module = ast.parse(text)
        except (SyntaxError, ValueError, RecursionError):
            return None
    cells = []
    for fn in module.body:
        if not isinstance(fn, ast.FunctionDef):
            continue
        if not any(
            (isinstance(d, ast.Attribute) and d.attr == "cell")
            or (isinstance(d, ast.Call) and isinstance(d.func, ast.Attribute) and d.func.attr == "cell")
            for d in fn.decorator_list
        ):
            continue
        body = [s for s in fn.body if not isinstance(s, ast.Return)]
        code = "\n".join(ast.unparse(s) for s in body)
        if code.strip() and not MARIMO_ONLY.match(code):
            cells.append(code)
    return cells


def marimo(home: Path, stack_status: dict):
    """marimo conversions kept only where they add something: the Stack
    original of the same repository path is not runnable but this is."""
    index = home / "index.jsonl"
    if not index.is_file():
        raise FileNotFoundError(f"no marimo index under {home}")
    for n, record in enumerate(_jsonl(index)):
        key = (record.get("repo"), record.get("path"))
        name = record.get("file")
        item = {
            "id": f"marimo:{name or n}",
            "source": "marimo",
            "origin": {"repo": key[0], "path": key[1], "file": name},
            "licenses": record.get("licenses"),
            "redistributable": True,
        }
        original = stack_status.get(key)
        if not name:
            yield {**item, "skip": "marimo conversion failed"}
            continue
        item["redistributable"] = permissive(item["licenses"])
        if original == "runnable":
            yield {**item, "skip": "duplicate of a runnable Stack item"}
            continue
        path = (home / name).resolve()
        if not path.is_relative_to(home.resolve()) or path.suffix != ".py":
            yield {**item, "skip": "unsafe path in marimo index"}
            continue
        cells = marimo_cells(path.read_text(encoding="utf-8", errors="replace"))
        if cells is None:
            yield {**item, "skip": "unparseable marimo file"}
            continue
        built = _programs.build(cells)
        if "skip" not in built:
            # Most kept items are Python 2 notebooks the marimo converter
            # rewrote to Python 3: a different program from the original,
            # but the same program for both engines.
            built["notes"] = sorted(set(built["notes"]) | {f"Stack original: {original or 'absent'}"})
        yield {**item, **built}


CODE_BLOCK = re.compile(r"<pre[^>]*>\s*<code[^>]*>(.*?)</code>\s*</pre>", re.DOTALL)
DOCTEST = re.compile(r"^\s*(>>>|\.\.\.)( |$)")
IPY_IN = re.compile(r"^\s*In \[\d*\]:\s?")
IPY_CONT = re.compile(r"^\s*\.\.\.+:\s?")
SYMPY_USE = re.compile(
    r"\bsympy\b|\b(?:symbols|Symbol|simplify|integrate|solve|dsolve|Matrix|diff|"
    r"expand|factor|limit|series|lambdify|nsolve|Eq|Rational|sympify|Function)\s*\("
)


def snippet(block: str) -> str:
    """Code of one block: doctest and IPython prompts kept, outputs dropped."""
    lines = html.unescape(block).replace("\r\n", "\n").split("\n")
    if any(DOCTEST.match(l) for l in lines):
        return "\n".join(re.sub(r"^\s*(>>>|\.\.\.) ?", "", l) for l in lines if DOCTEST.match(l))
    if any(IPY_IN.match(l) for l in lines):
        kept = []
        for l in lines:
            if IPY_IN.match(l):
                kept.append(IPY_IN.sub("", l))
            elif IPY_CONT.match(l) and kept:
                kept.append(IPY_CONT.sub("", l))
        return "\n".join(kept)
    return "\n".join(lines)


def stackoverflow(home: Path):
    """Code blocks of sympy-tagged questions and answers, one item per post.

    Posts are CC BY-SA: items are flagged non-redistributable. Posts that use
    SymPy names without importing it get `from sympy import *` first (they sit
    under the sympy tag), with a note.
    """
    for kind, file, key in (("q", "questions.jsonl", "question_id"), ("a", "answers.jsonl", "answer_id")):
        path = home / file
        if not path.is_file():
            raise FileNotFoundError(f"missing {path}")
        for post in _jsonl(path):
            licence = (post.get("content_license") or "CC BY-SA").replace(" ", "-")
            item = {
                "id": f"stackoverflow:{kind}{post[key]}",
                "source": "stackoverflow",
                "origin": {"post": f"{kind}{post[key]}", "question": post.get("question_id")},
                "licenses": [licence],
                "redistributable": False,
            }
            blocks = [snippet(b) for b in CODE_BLOCK.findall(post.get("body") or "")]
            blocks = [b for b in blocks if b.strip()]
            if not blocks:
                yield {**item, "skip": "no code blocks"}
                continue
            joined = "\n".join(blocks)
            if not SYMPY_USE.search(joined):
                yield {**item, "skip": "code does not use SymPy"}
                continue
            explicit_import = re.search(r"^\s*(from\s+sympy|import\s+sympy)", joined, re.MULTILINE)
            # Implicit star-import snippets have an unknown static namespace.
            built = _programs.build(blocks, require_sympy=False, post=bool(explicit_import))
            if "skip" in built:
                reason = "no parseable Python code" if built["skip"].startswith("no ") else built["skip"]
                yield {**item, "skip": reason}
                continue
            if not re.search(r"^\s*(from\s+sympy|import\s+sympy)", "\n".join(built["cells"]), re.MULTILINE):
                built["cells"].insert(0, "from sympy import *")
                built["notes"] = sorted(set(built["notes"]) | {"added from sympy import *"})
            yield {**item, **built}


def problem_program(p: dict) -> list[str]:
    """A problem as the few lines a user would type."""
    decls = [
        f"s_{name} = Symbol({name!r}{''.join(f', {k}={v!r}' for k, v in sorted(a.items()))})"
        for name, a in sorted(p.get("symbols", {}).items())
    ]
    cells = ["from sympy import *"]
    if decls:
        cells.append("\n".join(decls))
    kind, var = p["kind"], f"s_{p.get('var')}"
    if kind == "integrate":
        cells.append(f"result = integrate({p['expr']}, {var})\nresult")
    elif kind == "definite":
        cells.append(f"result = integrate({p['expr']}, ({var}, {p['a']}, {p['b']}))\nresult")
    elif kind == "limit":
        cells.append(f"result = limit({p['expr']}, {var}, {p['point']}, {p.get('dir', '+')!r})\nresult")
    elif kind == "diff":
        cells.append(f"result = diff({p['expr']}, {var})\nresult")
    elif kind == "value":
        cells.append(f"result = {p['expr']}\nresult")
    elif kind == "identity":
        cells.append(f"lhs = {p['lhs']}\nrhs = {p['rhs']}\nlhs, rhs")
        cells.append("simplify(lhs - rhs)")
        return cells
    else:
        raise ValueError(f"unknown problem kind {kind}")
    if p.get("expected"):
        cells.append(f"simplify(result - ({p['expected']}))")
    return cells


def problems(path: Path, known_good: Path):
    """FriCAS, REDUCE and Fungrim problems, then known_good entries not
    already among them, in the same item format."""
    seen = set()
    sources = []
    if path.is_file():
        sources.append(_jsonl(path))
    else:
        yield {"id": "problems:absent", "source": "fricas", "origin": {}, "licenses": [],
               "redistributable": True, "skip": f"run `just cas-corpora convert` first ({path.name} absent)"}
    sources.append(("known_good", p) for p in _jsonl(known_good))
    for stream in sources:
        for entry in stream:
            tag, p = entry if isinstance(entry, tuple) else (None, entry)
            source = tag or p["corpus"]
            if p["id"] in seen:
                yield {"id": f"{source}:{p['id']}", "source": source, "origin": {"problem": p["id"]},
                       "licenses": [], "redistributable": True,
                       "skip": "duplicate of a problem-set item"}
                continue
            seen.add(p["id"])
            item = {
                "id": f"{source}:{p['id']}",
                "source": source,
                "origin": {"problem": p["id"], "corpus": p.get("corpus"), "kind": p["kind"]},
                "licenses": PROBLEM_LICENCES.get(p.get("corpus"), ["see tests/corpora/LICENSES"]),
                "redistributable": True,
            }
            try:
                cells = problem_program(p)
            except (KeyError, ValueError) as exc:
                yield {**item, "skip": f"unsupported problem: {exc}"}
                continue
            yield {**item, **_programs.build(cells)}
