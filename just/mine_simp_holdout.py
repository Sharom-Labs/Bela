# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Freeze scalar simplification expectations from trusted, pinned SymPy sources."""

from __future__ import annotations

import argparse
import ast
import doctest
import hashlib
import inspect
import json
from collections import Counter
from itertools import permutations
from pathlib import Path
from types import SimpleNamespace

import simp_audit as audit

VERSION = "1.14.0"
OPS = {"simplify", "trigsimp", "radsimp", "powsimp", "logcombine"}
TESTS = ("simplify", "trigsimp", "radsimp", "powsimp")
# Columns are permuted across variables. Discard singular/uncertified points,
# not individual cases with enough independent usable points left.
POINTS = ("-7/4", "3/8", "11/4", "-1/8", "5/3", "2/7", "7/8", "9/4")
INTEGER_POINTS = (-3, 2, 5, -1, 3, 1, 4, 7)


def operation(node):
    if (
        isinstance(node, ast.Call)
        and isinstance(node.func, ast.Name)
        and node.func.id in OPS
        and len(node.args) == 1
        and not isinstance(node.args[0], ast.Starred)
        and all(
            k.arg not in {None, "force", "inverse", "rational"} for k in node.keywords
        )
    ):
        return node.func.id
    return None


class Capture(ast.NodeTransformer):
    def visit_Assert(self, node):
        test = node.test
        if (
            isinstance(test, ast.Compare)
            and len(test.ops) == 1
            and isinstance(test.ops[0], ast.Eq)
        ):
            for call, expected in (
                (test.left, test.comparators[0]),
                (test.comparators[0], test.left),
            ):
                if op := operation(call):
                    return ast.copy_location(
                        ast.Expr(
                            ast.Call(
                                ast.Name("_capture", ast.Load()),
                                [
                                    ast.Constant(op),
                                    ast.Constant(node.lineno),
                                    thunk(call.args[0]),
                                    thunk(expected),
                                ],
                                [],
                            )
                        ),
                        node,
                    )
        # Other assertions aren't expectations in this corpus. Keep setup and
        # control flow, but don't gate extraction on unrelated assertions.
        return ast.copy_location(ast.Pass(), node)


def thunk(body):
    return ast.Lambda(
        ast.arguments(
            posonlyargs=[], args=[], kwonlyargs=[], kw_defaults=[], defaults=[]
        ),
        body,
    )


def test_cases(sympy, add, counts, sources):
    for name in TESTS:
        path = f"simplify/tests/test_{name}.py"
        body = (Path(sympy.__file__).parent / path).read_bytes()
        sources[path] = hashlib.sha256(body).hexdigest()
        env = {"__name__": f"sympy.simplify.tests.test_{name}"}

        def capture(op, line, source, target, path=path):
            try:
                a, b = source(), target()
            except Exception:  # noqa: BLE001 - count unextractable upstream code
                counts["test_expression_error"] += 1
            else:
                add(op, f"{path}:{line}", "test", a, b)

        env["_capture"] = capture
        exec(  # noqa: S102 - pinned upstream fixtures
            compile(
                ast.fix_missing_locations(Capture().visit(ast.parse(body))),
                path,
                "exec",
            ),
            env,
        )
        for key, fn in sorted(env.items()):
            if (
                key.startswith("test_")
                and inspect.isfunction(fn)
                and not inspect.signature(fn).parameters
            ):
                try:
                    fn()
                except Exception:  # noqa: BLE001 - count unextractable upstream code
                    counts["test_setup_error"] += 1


def doc_cases(sympy, add, counts, sources):
    for op in sorted(OPS):
        fn = getattr(sympy, op)
        path = inspect.getsourcefile(fn)
        relative = Path(path).relative_to(Path(sympy.__file__).parent).as_posix()
        sources[relative] = hashlib.sha256(Path(path).read_bytes()).hexdigest()
        env = dict(vars(sympy))
        for example in doctest.DocTestParser().get_examples(inspect.getdoc(fn)):
            if example.options.get(doctest.SKIP):
                continue
            try:
                module = ast.parse(example.source)
                if len(module.body) == 1 and isinstance(module.body[0], ast.Expr):
                    call = module.body[0].value
                    if operation(call) == op and example.want:
                        a = eval(
                            compile(ast.Expression(call.args[0]), relative, "eval"), env
                        )
                        want = ast.parse(example.want, mode="eval")
                        # A printed 1/2 must use exact SymPy arithmetic.
                        b = sympy.sympify(ast.unparse(want), locals=env, rational=True)
                        add(
                            op,
                            f"{relative}:{op}:doc+{example.lineno + 1}",
                            "docstring",
                            a,
                            b,
                        )
                exec(compile(module, relative, "exec"), env)  # noqa: S102 - pinned docstrings
            except Exception:  # noqa: BLE001 - count unextractable upstream code
                counts["doc_expression_error"] += 1


def tree_key(expr, aliases):
    if expr.is_Symbol:
        return aliases[expr]
    head = expr.func.__name__
    if not expr.args:
        return f"{head}:{expr}"
    children = [tree_key(a, aliases) for a in expr.args]
    if head in {"Add", "Mul"}:
        children.sort()
    return f"{head}({','.join(children)})"


def alpha_key(expr):
    return min(
        tree_key(expr, dict(zip(expr.free_symbols, p, strict=True)))
        for p in permutations("abcd"[: len(expr.free_symbols)])
    )


def serialize(expr):
    head = expr.func.__name__
    if expr.is_Symbol:
        return str(expr)
    if expr.is_Integer:
        return str(int(expr))
    if expr.is_Rational:
        return f"Rational({expr.p},{expr.q})"
    if head in {"Pi", "Exp1"}:
        return {"Pi": "pi", "Exp1": "E"}[head]
    if head in (*audit.CONSTRUCTORS, *audit.HELD_OUT_CONSTRUCTORS) and expr.args:
        return f"{head}({','.join(map(serialize, expr.args))})"
    raise ValueError(head)


def samples(symbols):
    for i in range(len(POINTS)):
        values = []
        for j, s in enumerate(symbols):
            k = (i + j * 3) % len(POINTS)
            v = audit.Fraction(INTEGER_POINTS[k] if s.is_integer else POINTS[k])
            if s.is_negative or s.is_nonpositive:
                v = -abs(v)
            elif s.is_positive or s.is_nonnegative:
                v = abs(v)
            if s.is_even:
                v *= 2
            if s.is_odd and v % 2 == 0:
                v += -1 if v < 0 else 1
            values.append(str(v))
        yield values


def freeze(sympy, oracle):
    counts, sources = Counter(), {}
    cases = []
    training = {alpha_key(audit.compile_case(sympy, c)[0]) for c in audit.load_cases()}
    seen = set()

    def add(op, provenance, kind, a, b):
        counts["candidates"] += 1
        a, b = (sympy.Integer(x) if type(x) is int else x for x in (a, b))
        if not all(isinstance(x, sympy.Expr) and x.is_commutative for x in (a, b)):
            counts["not_scalar"] += 1
            return
        if len(a.free_symbols) > 4 or not b.free_symbols <= a.free_symbols:
            counts["symbol_scope"] += 1
            return
        if any(
            not s.is_Symbol or s.is_real is False or s.is_zero is True
            for s in a.free_symbols
        ):
            counts["unsupported_domain"] += 1
            return
        key = alpha_key(a)
        if key in training or key in seen:
            counts["training_overlap" if key in training else "duplicate"] += 1
            return
        symbols = sorted(a.free_symbols, key=sympy.srepr)
        # Preserve explicit assumptions; untyped/complex-capable symbols are
        # sampled on the real slice, not declared real to either engine.
        aliases = [
            sympy.Symbol(f"v{i}", **s._assumptions_orig) for i, s in enumerate(symbols)
        ]
        replacements = dict(zip(symbols, aliases, strict=True))
        a, b = a.xreplace(replacements), b.xreplace(replacements)
        variables = list(map(str, aliases))
        assumptions = {str(s): dict(s._assumptions_orig) for s in aliases}
        try:
            expression, target = serialize(a), serialize(b)
            case = {
                "id": f"sympy-{len(cases) + 1:03}",
                "category": op,
                "source": provenance,
                "kind": kind,
                "variables": variables,
                "assumptions": assumptions,
                "expression": expression,
                "target": target,
                "points": [],
            }
            if audit.compile_case(sympy, SimpleNamespace(**case)) != (a, b):
                raise ValueError("construction changed source or target")
        except (ValueError, TypeError, KeyError, AttributeError):
            counts["unsupported_tree"] += 1
            return
        for values in samples(aliases) if variables else [()]:
            point = dict(zip(variables, map(audit.Fraction, values), strict=True))
            if any(
                s.is_rational is False
                or s.is_integer is False
                and v.denominator == 1
                or s.is_positive is False
                and v > 0
                or s.is_negative is False
                and v < 0
                for s, v in zip(aliases, point.values(), strict=True)
            ):
                continue
            try:
                original = audit.encode(oracle, a, point)
                if audit.judge(oracle, original, b, point)[0] == "pass":
                    case["points"].append(list(values))
            except (audit.Inconclusive, audit.Undefined):
                pass
        if len(case["points"]) < (3 if variables else 1):
            counts["insufficient_certified_points"] += 1
            return
        seen.add(key)
        cases.append(case)

    # Prefer doc provenance when exactly the same input appears in both.
    doc_cases(sympy, add, counts, sources)
    test_cases(sympy, add, counts, sources)
    return {
        "sympy_version": VERSION,
        "source_sha256": sources,
        "screening": dict(counts),
        "cases": cases,
    }


def main():
    import sympy

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--oracle", type=Path, default=audit.ORACLE)
    args = parser.parse_args()
    if sympy.__version__ != VERSION:
        parser.error(f"mining requires SymPy {VERSION}")
    with audit.BallOracle(args.oracle) as oracle:
        result = freeze(sympy, oracle)
    print(result["screening"])
    print(Counter((c["kind"], c["category"]) for c in result["cases"]))
    with args.output.open("x", encoding="utf-8", newline="\n") as f:
        cases = result.pop("cases")
        # One case per line keeps the frozen fixtures reviewable in git.
        f.write(json.dumps(result, sort_keys=True, indent=2)[:-2] + ',\n  "cases": [\n')
        f.write(",\n".join("    " + json.dumps(c, sort_keys=True) for c in cases))
        f.write("\n  ]\n}\n")


if __name__ == "__main__":
    main()
