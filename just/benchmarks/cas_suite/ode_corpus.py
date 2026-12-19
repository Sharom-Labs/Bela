"""Abbasi's October 2025 ODE report: pinned public inputs, cached not vendored.

Unlike the integration report, the ODE report supplies its SymPy commands inline.
Read the published PDF's monospaced input blocks, never execute downloaded code.
No redistribution permission is inferred from public availability.
"""

import ast
import hashlib
import json
import re
import urllib.request
from pathlib import Path

REPORT = "https://www.12000.org/my_notes/CAS_ode_tests/reports/maple_2025_1_mma_14_3/"
URL = REPORT + "index.pdf"
SHA256 = "e7a6a3ecbea1953af9c0691cf91665edaa50e71a25f56d28d2407c3a164bd7d0"
CACHE = Path.home() / ".cache/bela/cas-suite/ode-october-2025"
EXPECTED = 25416


def digest(path):
    h = hashlib.sha256()
    with Path(path).open("rb") as f:
        while block := f.read(1024 * 1024):
            h.update(block)
    return h.hexdigest()


def source_program(lines):
    """Read through the first complete dsolve expression, not its output."""
    start = next((i for i, s in enumerate(lines) if "from sympy import *" in s), None)
    if start is None:
        raise ValueError("no published SymPy input block")
    program = []
    for line in lines[start:]:
        program.append(line)
        try:
            tree = ast.parse("\n".join(program))
        except SyntaxError:
            continue
        if any(
            isinstance(n, ast.Expr)
            and isinstance(n.value, ast.Call)
            and isinstance(n.value.func, ast.Name)
            and n.value.func.id == "dsolve"
            for n in tree.body
        ):
            return "\n".join(program)
    raise ValueError("incomplete published dsolve input")


def parse_problem(pages):
    text = "\n".join(p[1] for p in pages)
    ident = int(re.search(r"Internal\s+problem\s+ID\s*\[(\d+)\]", text)[1])

    def field(start, end):
        match = re.search(start + r"\s*:\s*(.*?)" + end, text, re.DOTALL)
        if not match:
            raise ValueError(f"missing metadata {start}: {ident}")
        return " ".join(match[1].split())

    record = {
        "id": ident,
        "suite": field("Book", r"Section\s*:"),
        "section": field("Section", r"Problem\s+number\s*:"),
        "class": field(r"CAS classi(?:ﬁ|fi)cation", r"\n\s*\n"),
        "pdf_pages": [p[0] + 1 for p in pages],
        # Failed headings use drawn crosses, not text glyphs. Positive
        # Dingbats checkmarks are extractable; global totals are audited below.
        "published": {e: "no_positive_mark" for e in ["Maple", "Mathematica", "Sympy"]},
    }
    mono = []
    for _, _, blocks in pages:
        for block in blocks:
            for line in block.get("lines", []):
                spans = line["spans"]
                label = "".join(s["text"] for s in spans)
                for engine in ["Maple", "Mathematica", "Sympy"]:
                    if re.match(r"[\s\x00-\x1f]*" + engine + r"\.", label):
                        glyphs = [s["text"] for s in spans if s["font"] == "Dingbats"]
                        if len(glyphs) == 1:
                            record["published"][engine] = glyphs[0]
                code = "".join(s["text"] for s in spans if "Mono10" in s["font"])
                if code:
                    mono.append(code)
    try:
        record["source"] = source_program(mono)
    except ValueError as exc:
        record["source_error"] = str(exc)
        record["source"] = "\n".join(mono)
    record["source_sha256"] = hashlib.sha256(record["source"].encode()).hexdigest()
    return record


def extract(cache=CACHE):
    import pymupdf

    cache = Path(cache)
    pdf = cache / "report.pdf"
    if digest(pdf) != SHA256:
        raise ValueError("ODE report checksum mismatch; upstream edition changed")
    document = pymupdf.open(pdf)
    rows, pages = [], []
    # The pinned report's first problem starts at physical PDF page 7667.
    # Preceding pages are summary/lookup tables, not additional input rows.
    for i in range(7666, len(document)):
        page = document[i]
        text = page.get_text(sort=True)
        if re.search(r"Internal\s+problem\s+ID\s*\[\d+\]", text):
            if pages:
                rows.append(parse_problem(pages))
            pages = []
        if pages or re.search(r"Internal\s+problem\s+ID\s*\[\d+\]", text):
            pages.append((i, text, page.get_text("dict")["blocks"]))
        if i % 1000 == 0:
            print(f"PDF {i}/{len(document)}; {len(rows)} problems", flush=True)
    if pages:
        rows.append(parse_problem(pages))
    assert len(rows) == EXPECTED, len(rows)
    # Upstream internal IDs repeat across book occurrences. Preserve all rows;
    # identity is the stable one-based report order, not a deduplicated ODE ID.
    for number, row in enumerate(rows, 1):
        row["internal_id"] = row["id"]
        row["id"] = number
    (cache / "problems.json").write_text(
        json.dumps(rows, ensure_ascii=False, sort_keys=True)
    )
    manifest = {
        "url": URL,
        "sha256": SHA256,
        "problems": len(rows),
        "suites": len({r["suite"] for r in rows}),
        "source_errors": sum("source_error" in r for r in rows),
        "problems_sha256": digest(cache / "problems.json"),
        "pymupdf_version": pymupdf.__version__,
        "license": "No explicit redistribution licence found; local analysis only",
    }
    (cache / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(json.dumps(manifest, indent=2), flush=True)
    return rows


def fetch(cache=CACHE):
    cache = Path(cache)
    cache.mkdir(parents=True, exist_ok=True)
    path = cache / "report.pdf"
    if not path.exists():
        temporary = cache / "report.download"
        try:
            request = urllib.request.Request(
                URL, headers={"User-Agent": "bela CAS benchmark"}
            )
            with (
                urllib.request.urlopen(request, timeout=120) as response,
                temporary.open("wb") as out,
            ):
                while chunk := response.read(1024 * 1024):
                    out.write(chunk)
            if digest(temporary) != SHA256:
                raise ValueError("ODE report checksum mismatch")
            temporary.replace(path)
        finally:
            temporary.unlink(missing_ok=True)
    if (cache / "manifest.json").exists() and (cache / "problems.json").exists():
        return load(cache)
    return extract(cache)


def load(cache=CACHE):
    cache = Path(cache)
    if digest(cache / "report.pdf") != SHA256:
        raise ValueError("changed ODE report")
    manifest = json.loads((cache / "manifest.json").read_text())
    if digest(cache / "problems.json") != manifest["problems_sha256"]:
        raise ValueError("changed extracted ODE inputs; remove cache and fetch again")
    rows = json.loads((cache / "problems.json").read_text())
    assert len(rows) == EXPECTED and len({r["id"] for r in rows}) == EXPECTED
    for engine, expected in [
        ("Maple", 24419),
        ("Mathematica", 24128),
        ("Sympy", 17949),
    ]:
        assert sum(r["published"].get(engine) == "\x13" for r in rows) == expected
    for row in rows:
        assert (
            hashlib.sha256(row["source"].encode()).hexdigest() == row["source_sha256"]
        )
    return rows
