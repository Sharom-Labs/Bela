"""Pinned public SymPy-format inputs; only literal lst rows are read with AST."""

import ast
import hashlib
from dataclasses import asdict, dataclass
from pathlib import Path
from zipfile import ZipFile

EDITION = "summer-2024"
REPORT = "https://www.12000.org/my_notes/CAS_integration_tests/reports/summer_2024/"
URL = REPORT + "input/CAS_integration_tests_2023_Sympy_format.zip"
SHA256 = "17db7974c344822ea7add21a72309758b6edbaf43f10263715e13a69465df6a6"
CACHE = Path.home() / ".cache" / "bela" / "cas-suite" / EDITION


@dataclass(frozen=True)
class Problem:
    suite: str
    number: int  # one-based input order; duplicates intentionally retained
    integrand: str
    variable: str
    source_member: str
    source_sha256: str
    # Rubi's optimal antiderivative, used ONLY for Abbasi-style size/function
    # class grading; never to produce or verify an answer.
    optimal: str | None = None

    def record(self):
        return asdict(self)


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def parse_source(source: str, member: str) -> list[Problem]:
    tree = ast.parse(source)
    assignments = [
        n
        for n in tree.body
        if isinstance(n, ast.Assign)
        and any(isinstance(t, ast.Name) and t.id == "lst" for t in n.targets)
    ]
    if len(assignments) != 1 or not isinstance(assignments[0].value, ast.List):
        raise ValueError(f"{member}: expected one literal lst assignment")
    suite = member.removeprefix("SYMPY/").removesuffix(".py")
    checksum = hashlib.sha256(source.encode()).hexdigest()
    problems = []
    for i, row in enumerate(assignments[0].value.elts, 1):
        if not isinstance(row, (ast.List, ast.Tuple)) or len(row.elts) < 4:
            raise ValueError(f"{member}:{i}: invalid input row")
        expr, var = row.elts[:2]
        if not isinstance(expr, ast.Constant) or not isinstance(expr.value, str):
            raise TypeError(f"{member}:{i}: integrand is not a string")
        if not isinstance(var, ast.Name):
            raise TypeError(f"{member}:{i}: variable is not a symbol name")
        optimal = row.elts[3]
        optimal = (
            optimal.value
            if isinstance(optimal, ast.Constant) and isinstance(optimal.value, str)
            else None
        )
        problems.append(
            Problem(suite, i, expr.value, var.id, member, checksum, optimal)
        )
    if not problems:
        raise ValueError(f"{member}: empty suite")
    return problems


def load(cache=CACHE) -> dict[str, list[Problem]]:
    archive = Path(cache) / "inputs.zip"
    if not archive.is_file():
        raise ValueError("inputs absent; run just cas-suite-fetch first")
    if digest(archive) != SHA256:
        raise ValueError("input archive checksum mismatch; refusing changed inputs")
    suites = {}
    with ZipFile(archive) as z:
        for member in sorted(z.namelist()):
            if member.startswith("SYMPY/") and member.endswith(".py"):
                problems = parse_source(z.read(member).decode("utf-8-sig"), member)
                if problems[0].suite in suites:
                    raise ValueError(f"duplicate suite name: {member}")
                suites[problems[0].suite] = problems
    return suites
