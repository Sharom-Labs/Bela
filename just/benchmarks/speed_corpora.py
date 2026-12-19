"""Build inert timing rows from the standing local release corpora."""

import ast
import gzip
import json
import warnings
from collections import Counter
from pathlib import Path
from urllib.error import URLError

from just.benchmarks.speed_math import CONSTANTS, FUNCTIONS, expression

ROOT = Path(__file__).resolve().parents[2]
CORPORA = ROOT / "tests/corpora"
SYMBOLIC = frozenset(
    {"expand", "factor", "simplify", "cancel", "together", "trigsimp", "apart"}
)
ELIGIBLE = SYMBOLIC | {"diff", "integrate"}
MAX_SOURCE = 1_000_000
PERMISSIVE = frozenset(
    {
        "MIT",
        "MIT-0",
        "Apache-2.0",
        "BSD-2-Clause",
        "BSD-3-Clause",
        "ISC",
        "CC0-1.0",
        "Unlicense",
        "0BSD",
        "Zlib",
    }
)


def permissive(licenses):
    return isinstance(licenses, list) and bool(licenses) and set(licenses) <= PERMISSIVE


def jsonl(path):
    opener = gzip.open if path.suffix == ".gz" else open
    with opener(path, "rt", encoding="utf-8") as stream:
        for line in stream:
            if line.strip():
                yield json.loads(line)


class PureExpression(ast.NodeTransformer):
    def __init__(self, aliases, imports, symbols):
        self.aliases, self.imports, self.symbols = aliases, imports, symbols

    def visit_Attribute(self, node):
        if (
            isinstance(node.value, ast.Name)
            and node.value.id in self.aliases
            and node.attr in FUNCTIONS | CONSTANTS
        ):
            return ast.Name(id=node.attr, ctx=ast.Load())
        return node  # validation rejects every other attribute

    def visit_Name(self, node):
        if node.id in self.symbols:
            return ast.Name(id=self.symbols[node.id], ctx=ast.Load())
        if node.id in self.imports:
            return ast.Name(id=self.imports[node.id], ctx=ast.Load())
        # Do not match a locally defined `sin` just because of its spelling.
        return ast.Name(id="__unresolved_symbol", ctx=ast.Load())


def parse_source(text):
    # Historical notebooks use deprecated escapes in unrelated prose. They
    # are ineligible or mined statically, never executed on the timing path.
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", SyntaxWarning)
        return ast.parse(text)


def body_sources(text):
    # The Stack includes Python files and Jupyter notebooks. Only code cells
    # enter the static miner, and their order (including imports) is retained.
    if text.lstrip().startswith("{"):
        try:
            value = json.loads(text)
        except ValueError:
            return text
        if not isinstance(value, dict) or "cells" not in value:
            return text
        return "\n".join(
            "".join(cell.get("source", ""))
            for cell in value["cells"]
            if cell.get("cell_type") == "code"
        )
    return text


def name_list(target):
    if isinstance(target, ast.Name):
        return [target.id]
    if isinstance(target, (ast.Tuple, ast.List)) and all(
        isinstance(e, ast.Name) for e in target.elts
    ):
        return [e.id for e in target.elts]
    return []


def mine(text, *, generated=False):
    """Only literal top-level SymPy calls with statically known symbol inputs."""
    if len(text) > MAX_SOURCE:
        return
    try:
        tree = parse_source(body_sources(text))
    except (SyntaxError, ValueError, RecursionError):
        return
    module_aliases = {"sympy", "sp"} if generated else set()
    imports = (
        {
            name: name
            for name in ELIGIBLE | FUNCTIONS | CONSTANTS | {"Symbol", "symbols"}
        }
        if generated
        else {}
    )
    bindings, assumptions = {}, {}

    def function(head):
        if (
            isinstance(head, ast.Attribute)
            and isinstance(head.value, ast.Name)
            and head.value.id in module_aliases
        ):
            return head.attr
        if isinstance(head, ast.Name):
            return imports.get(head.id)
        return None

    for statement in tree.body:
        if isinstance(statement, ast.Import):
            module_aliases.update(
                entry.asname or entry.name
                for entry in statement.names
                if entry.name == "sympy"
            )
        elif (
            isinstance(statement, ast.ImportFrom)
            and statement.module == "sympy"
            and statement.level == 0
        ):
            for entry in statement.names:
                if entry.name == "*":
                    imports.update(
                        {
                            name: name
                            for name in ELIGIBLE
                            | FUNCTIONS
                            | CONSTANTS
                            | {"Symbol", "symbols"}
                        }
                    )
                else:
                    imports[entry.asname or entry.name] = entry.name
        elif isinstance(statement, (ast.Assign, ast.Expr)):
            value = statement.value
            targets = statement.targets if isinstance(statement, ast.Assign) else []
            if isinstance(value, ast.Call):
                op = function(value.func)
                if (
                    op in {"symbols", "Symbol"}
                    and len(targets) == 1
                    and len(value.args) == 1
                ):
                    literal = value.args[0]
                    if isinstance(literal, ast.Constant) and type(literal.value) is str:
                        names = literal.value.replace(",", " ").split()
                        props = {
                            kw.arg: kw.value.value
                            for kw in value.keywords
                            if kw.arg
                            in {
                                "real",
                                "positive",
                                "negative",
                                "nonnegative",
                                "integer",
                            }
                            and isinstance(kw.value, ast.Constant)
                            and kw.value.value is True
                        }
                        if (
                            len(names) == len(name_list(targets[0]))
                            and all(
                                n.isidentifier() and n not in CONSTANTS | FUNCTIONS
                                for n in names
                            )
                            and len(props) == len(value.keywords)
                        ):
                            bindings.update(
                                zip(name_list(targets[0]), names, strict=True)
                            )
                            assumptions.update({n: props for n in names})
                            continue
                if (
                    op in ELIGIBLE
                    and not value.keywords
                    and len(value.args) == (2 if op in {"diff", "integrate"} else 1)
                ):
                    try:
                        first = PureExpression(module_aliases, imports, bindings).visit(
                            value.args[0]
                        )
                        used = {
                            n.id
                            for n in ast.walk(first)
                            if isinstance(n, ast.Name) and n.id in assumptions
                        }
                        variable = (
                            bindings.get(value.args[1].id)
                            if len(value.args) == 2
                            and isinstance(value.args[1], ast.Name)
                            else None
                        )
                        if len(value.args) == 2 and variable is None:
                            raise ValueError("no scalar symbol")
                        if variable is not None:
                            used.add(variable)
                        source = ast.unparse(first)
                        expression(source, used)
                        yield (
                            {
                                "op": op,
                                "source": source,
                                "symbols": {
                                    name: assumptions[name] for name in sorted(used)
                                },
                                **(
                                    {"variable": variable}
                                    if variable is not None
                                    else {}
                                ),
                            },
                            statement.lineno,
                        )
                    except (ValueError, SyntaxError, RecursionError):
                        pass
            if generated:
                # Some translated notebooks do arithmetic rather than
                # explicitly calling simplify/factor. Measure construction
                # from the parsed inert expression as its own operation.
                try:
                    scalar = PureExpression(module_aliases, imports, bindings).visit(
                        value
                    )
                    used = {
                        n.id
                        for n in ast.walk(scalar)
                        if isinstance(n, ast.Name) and n.id in assumptions
                    }
                    if not isinstance(scalar, (ast.BinOp, ast.Call, ast.UnaryOp)):
                        raise TypeError("trivial cell")
                    source = ast.unparse(scalar)
                    expression(source, used)
                    yield (
                        {
                            "op": "evaluate",
                            "source": source,
                            "symbols": {
                                name: assumptions[name] for name in sorted(used)
                            },
                        },
                        statement.lineno,
                    )
                except (TypeError, ValueError, SyntaxError, RecursionError):
                    pass
            for target in targets:
                for name in name_list(target):
                    bindings.pop(name, None)
                    imports.pop(name, None)
                    module_aliases.discard(name)
        elif isinstance(
            statement, (ast.FunctionDef, ast.ClassDef, ast.AsyncFunctionDef)
        ):
            imports.pop(statement.name, None)
            bindings.pop(statement.name, None)
            module_aliases.discard(statement.name)


def from_known_good(raw):
    op = raw["kind"]
    row = {
        "id": raw["id"],
        "op": "identity" if op == "value" else op,
        "symbols": {f"s_{k}": v for k, v in raw.get("symbols", {}).items()},
        "source": raw.get("expr", raw.get("lhs")),
        "expected": raw.get("expected"),
    }
    if "var" in raw:
        row["variable"] = f"s_{raw['var']}"
    if op == "definite":
        row.update(lower=raw["a"], upper=raw["b"])
    elif op == "limit":
        row.update(point=raw["point"], direction=raw["dir"])
    elif op in {"value", "identity"}:
        row.update(rhs=raw.get("rhs", row["expected"]), expected="0")
    return row


def native_rows(path):
    tree = ast.parse(path.read_text(encoding="utf-8"))
    for node in ast.walk(tree):
        match node:
            case ast.Tuple(
                elts=[
                    ast.Constant(value=str(op)),
                    ast.List(elts=args),
                    ast.Dict(keys=[]),
                ]
            ) if op in SYMBOLIC:
                pass
            case _:
                continue
        expanded = []
        for arg in args:
            match arg:
                case ast.Call(
                    func=ast.Name(id="E"),
                    args=[ast.Constant(value=str(text))],
                    keywords=[],
                ):
                    expanded.append(text)
                case _:
                    break
        else:
            if len(expanded) not in ({1, 2} if op == "apart" else {1}):
                continue
            source, *arguments = expanded
            try:
                parsed = ast.parse(source, mode="eval")
                symbols = (
                    {n.id for n in ast.walk(parsed) if isinstance(n, ast.Name)}
                    - CONSTANTS
                    - FUNCTIONS
                )
                expression(source, symbols)
            except (SyntaxError, ValueError):
                continue
            row = {
                "op": op,
                "source": source,
                "symbols": {key: {} for key in sorted(symbols)},
            }
            if op == "apart":
                if arguments and arguments[0] in symbols:
                    row["variable"] = arguments[0]
                elif arguments or len(symbols) > 1:
                    # The default dialect form rejects multivariate apart as
                    # ambiguous. Only explicit valid variable choices qualify.
                    continue
            yield row, node.lineno


def plans(datasets, limit=None, only=()):
    inventory, rows = {}, []

    def collect(name, iterable):
        if only and name not in only:
            return
        seen = set()
        stat = inventory.setdefault(name, Counter())
        try:
            for row in iterable():
                key = json.dumps(
                    {k: v for k, v in row.items() if k != "id"}, sort_keys=True
                )
                if key in seen:
                    stat["duplicates"] += 1
                    continue
                seen.add(key)
                rows.append({"corpus": name, **row})
                stat["selected"] += 1
                if limit is not None and stat["selected"] >= limit:
                    stat["truncated"] = True
                    break
        except (FileNotFoundError, URLError) as exc:
            stat["unavailable"] = str(exc)
        if not stat["selected"] and not stat.get("unavailable"):
            stat["unavailable"] = "no safely replayable scalar dialect inputs"

    def stack():
        paths = sorted((datasets / "the-stack-sympy").glob("*.jsonl.gz"))
        if not paths:
            raise FileNotFoundError("the-stack-sympy shards are absent")
        for path in paths:
            for n, row in enumerate(jsonl(path), 1):
                if not permissive(row.get("max_stars_repo_licenses")):
                    inventory["the-stack-sympy"]["license_exclusions"] += 1
                    continue
                for position, (case, line) in enumerate(mine(row.get("content") or "")):
                    yield {"id": f"{path.stem}:{n}:{line}:{position}", **case}

    def marimo():
        home = datasets / "the-stack-sympy-marimo"
        index = home / "index.jsonl"
        if not index.is_file():
            raise FileNotFoundError("the-stack-sympy-marimo licensed index is absent")
        for record in jsonl(index):
            name = record.get("file")
            if not name:
                inventory["marimo"]["conversion_exclusions"] += 1
                continue
            if not permissive(record.get("licenses")):
                inventory["marimo"]["license_exclusions"] += 1
                continue
            path = (home / name).resolve()
            if not path.is_relative_to(home.resolve()) or path.suffix != ".py":
                raise ValueError("unsafe path in the marimo corpus index")
            text = path.read_text(encoding="utf-8", errors="replace")
            # marimo puts source in generated `@app.cell` functions. Extract
            # those lexical bodies as inert Python, never import the app.
            if len(text) > MAX_SOURCE:
                continue
            try:
                module = parse_source(text)
                cells = [
                    ast.unparse(s)
                    for fn in module.body
                    if isinstance(fn, ast.FunctionDef)
                    and any(
                        isinstance(d, ast.Attribute) and d.attr == "cell"
                        for d in fn.decorator_list
                    )
                    for s in fn.body
                    if not isinstance(s, ast.Return)
                ]
            except (SyntaxError, RecursionError):
                continue
            for position, (case, line) in enumerate(
                mine("\n".join(cells) if cells else text)
            ):
                yield {"id": f"{path.relative_to(home)}:{line}:{position}", **case}

    def simplify():
        # This dataclass fixture is maintained by the project, not downloaded.
        import runpy

        for c in runpy.run_path(str(CORPORA / "simplify/cases.py"))["CASES"]:
            yield {
                "id": c.id,
                "op": "simplify",
                "source": c.expression,
                "expected": c.target,
                "symbols": {
                    n: {"integer": True}
                    if n == "n"
                    else {"positive": True}
                    if n in "pq"
                    else {"real": True}
                    for n in c.variables
                },
            }

    def native():
        for path in sorted((CORPORA / "native_cases").rglob("*.py")):
            for case, line in native_rows(path):
                yield {"id": f"{path.relative_to(CORPORA)}:{line}", **case}

    collect("the-stack-sympy", stack)
    collect("marimo", marimo)
    collect("simplify", simplify)
    collect(
        "known_good", lambda: map(from_known_good, jsonl(CORPORA / "known_good.jsonl"))
    )
    collect("native_cases", native)
    collect("sage-style", lambda: jsonl(CORPORA / "sage/cases.jsonl"))
    return rows, {k: dict(v) for k, v in inventory.items()}
