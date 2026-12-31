"""Extract declarative reproducer calls, not executable Markdown programs."""

import ast
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from just.fuzzing._fuzz_adversarial import OPS

CALLS = (set(OPS) - {"integrate-definite", "rubi_integrate"}) | {
    "diff",
    "manualintegrate",
    "risch_integrate",
    "checksol",
    "mellin_transform",
    "parse_mathematica",
    "msubs",
    "matrix_tensor_product",
    "matrix_to_density",
    "deltaproduct",
    "is_scalar_nonsparse_matrix",
}
# The table's source parser handles these constructor expressions. Do not
# execute imports, program control flow, assignment statements, or unknown calls.
CONSTRUCTORS = {
    "Symbol",
    "Function",
    "Integer",
    "Rational",
    "Float",
    "Matrix",
    "Mul",
    "Add",
    "Pow",
    "Poly",
    "Piecewise",
    "Abs",
    "Max",
    "Min",
    "sign",
    "Eq",
    "Ne",
    "And",
    "Or",
    "Not",
    "Xor",
    "Equivalent",
    "exp",
    "log",
    "sqrt",
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "sinh",
    "cosh",
    "tanh",
    "coth",
    "cot",
    "sec",
    "csc",
    "sinc",
    "erf",
    "erfi",
    "frac",
    "gamma",
    "uppergamma",
    "factorial",
    "li",
    "zeta",
    "meijerg",
    "AccumBounds",
    "Ci",
    "Ei",
    "O",
    "acoth",
    "besseli",
    "chebyshevt",
    "ceiling",
    "exp_polar",
    "fresnels",
    "Ge",
    "Le",
    "Heaviside",
    "rf",
    "KroneckerDelta",
    "Integral",
    "Sum",
    "Derivative",
    "eye",
    "zeros",
    "diff",
    "expand",
    "sympify",
}
GLOBALS = {
    "x",
    "y",
    "z",
    "t",
    "a",
    "b",
    "c",
    "d",
    "k",
    "m",
    "n",
    "r",
    "s",
    "u",
    "v",
    "f",
    "p",
    "q",
    "oo",
    "zoo",
    "nan",
    "E",
    "I",
    "pi",
    "GoldenRatio",
    "true",
    "false",
    "S",
}


class Translate(ast.NodeTransformer):
    def __init__(self, names):
        self.names = names

    def visit_Name(self, node):
        return self.names.get(node.id, node)

    def visit_Attribute(self, node):
        if isinstance(node.value, ast.Name) and node.value.id in ("sp", "sympy"):
            return ast.Name(id=node.attr, ctx=ast.Load())
        return self.generic_visit(node)


def source(node, bindings):
    node = Translate(bindings).visit(ast.parse(ast.unparse(node), mode="eval").body)
    for child in ast.walk(node):
        if isinstance(child, ast.Name) and child.id not in CONSTRUCTORS | GLOBALS:
            return None
        if isinstance(child, ast.Attribute) and child.attr not in {
            "diff",
            "Reals",
            "Complexes",
            "Zero",
            "One",
            "Integers",
        }:
            return None
        if isinstance(
            child,
            (ast.Lambda, ast.NamedExpr, ast.Subscript, ast.comprehension, ast.Starred),
        ):
            return None
        if isinstance(child, ast.Call) and not isinstance(
            child.func, (ast.Name, ast.Attribute, ast.Call)
        ):
            return None
    return ast.unparse(node)


# Examples embedded as prose or tables rather than as declarative calls.
# Keep the stated assumptions, even when a fully numeric case is cheaper.
INLINE_CASES = {
    "mellin-transform-crashes-when-convergence-strips-cannot-be-ordered": [
        ("integrate", ("exp(x)*(x + 1)**(1/y)", "x")),
        ("integrate", ("x + exp(x)*(x + 100)**(k/y)", "x")),
    ],
    "upstream-reported-correction-adopted-by-bela": [
        ("series", ("sinc(sqrt(x))", "x", "0", "6")),
        ("Expr.nseries", ("Piecewise((sinc(y), x > 0), (x, True))", "x", "0", "3")),
    ],
    "investigated-integral-inconsistencies-not-fixed": [
        ("manualintegrate", ("x*asin(a*x)", "x")),
        ("integrate", ("x**2*(a+x**6)**Rational(1,3)", "x")),
        ("integrate", ("(c+d*x)**m*uppergamma(3,a+b*x)", "x")),
    ],
    "floating-secant-cancellation-invents-pole-adjacent-solve-roots": [
        ("solve", ("sec(x)/(-2.5/((x+y)*cos(x)))", "x")),
    ],
    "meijer-g-antiderivatives-wrong-inside-their-own-region-with-no-piece-to-keep": [
        ("integrate", (src, var))
        for src, var in (
            ("1/sqrt(a**2-x**2)", "x"),
            ("(a**2-x**2)**Rational(5,2)", "x"),
            ("sqrt(x**2-a**2)/x**4", "x"),
            ("x**2/(a**2-x**2)**Rational(3,2)", "x"),
            ("1/(x**2+y**2)**Rational(3,2)", "x"),
            ("x*(c+x)**Rational(1,3)", "x"),
            ("asin(x)/x**2", "x"),
            ("1/(x**3*sqrt(x**2-16))", "x"),
            ("x**4/sqrt(x**10-2)", "x"),
            ("log(t)/(1+t)", "t"),
            ("1/(x*sqrt(a**2+x**2))", "x"),
            ("1/sqrt((x-I)**2-1)", "x"),
        )
    ],
    "parametric-solve-keeps-branch-roots-that-fail-at-valid-parameters": [
        ("solve", ("-x*p*(x/4+k+log(x))*(y-Rational(5,6)+x+Rational(1,3)**x)", "x")),
        ("solve", ("12/y+x**Rational(3,2)-pi**2*cosh(2**64+1)-p", "x")),
        ("solve", ("x*(y+Rational(1,2)+r)+log(x-Rational(1,2))", "x")),
    ],
    "reciprocal-trigonometric-zero-candidates-are-undefined-not-roots": [
        ("solveset", ("csc(x)", "x")),
        ("solveset", ("sec(x)", "x")),
        ("solveset", ("csc(Symbol('p', positive=True)*x)", "x")),
        (
            "solveset",
            ("sec(log(x)/(Float('3.14159', 5)*Symbol('q', rational=True)))", "x"),
        ),
    ],
    "qr-returns-two-orthonormal-columns-with-only-one-row-support": [
        ("MatrixBase.QRdecomposition", ("Matrix([[0,0],[x+1,2]])",)),
        (
            "MatrixBase.QRdecomposition",
            ("Matrix([[0,0],[Symbol('r', real=True)+x,x/z]])",),
        ),
    ],
}


def structured_cases(stem):
    # Constructors and their inputs are authored here; Markdown is never run.
    from _native_case_types import ST, E, T

    def construct(name, *args):
        return ST("_obj_construct", T("sympy." + name), *args)

    if stem == "seriesdoit-drops-state-space-components-after-the-second":
        state = construct(
            "physics.control.StateSpace",
            *(E(f"Matrix([[{v}]])") for v in (-1, 1, 1, 0)),
        )
        for count in (1, 3):
            yield (
                "Series.doit",
                [construct("physics.control.Series", *([state] * count))],
            )
    elif stem == "symbolicsystemconstant-symbols-fails-when-time-is-absent":
        for rhs in (E("a"), E("0")):
            yield (
                "SymbolicSystem.constant_symbols",
                [construct("physics.mechanics.SymbolicSystem", [E("x")], [rhs])],
            )
    elif stem == "cableapply-length-uses-a-difference-of-squares-for-distance":
        yield (
            "Cable.apply_length",
            [
                construct(
                    "physics.continuum_mechanics.cable.Cable",
                    (T("A"), 0, 0),
                    (T("B"), 4, 3),
                ),
                4,
            ],
        )

    elif stem in (
        "cablechange-support-checks-load-labels-instead-of-coordinates",
        "cableremove-loads-cannot-remove-a-distributed-load",
    ):
        constructor = "physics.continuum_mechanics.cable.Cable"
        if stem.startswith("cablechange-"):
            cable = construct(constructor, (T("A"), 0, 10), (T("B"), 10, 10))
            cable = ST(
                "_obj_setup", cable, (T("apply_load"), (-1, (T("P"), 5, 5, 9, 270)), ())
            )
            yield "Cable.change_support", [cable, T("B"), (T("C"), 8, 10)]
        else:
            cable = construct(constructor, (T("A"), 0, 0), (T("B"), 4, 3))
            cable = ST("_obj_setup", cable, (T("apply_load"), (0, (T("w"), 9)), ()))
            yield "Cable.remove_loads", [cable, T("w")]
    elif stem == "archremove-load-deletes-discontinuities-still-used-by-other-loads":
        arch = ST(
            "_obj_construct_kw",
            T("sympy.physics.continuum_mechanics.arch.Arch"),
            ((0, 0), (10, 0)),
            ((T("crown_x"), 5), (T("crown_y"), 5)),
        )
        arch = ST(
            "_obj_setup",
            arch,
            (T("apply_load"), (-1, T("C"), 2, 15), ((T("angle"), 90),)),
            (T("apply_load"), (-1, T("D"), 2, 10), ((T("angle"), 90),)),
            (T("remove_load"), (T("C"),), ()),
        )
        yield "Arch.remove_load", [arch, T("D")]

    elif (
        stem
        == "polycyclic-constructive-membership-can-cycle-instead-of-dividing-exponents"
    ):
        g = construct("combinatorics.permutations.Permutation", [1, 2, 3, 4, 0])
        group = construct("combinatorics.perm_groups.PermutationGroup", g)
        identity = construct("combinatorics.permutations.Permutation", 4)
        trivial = construct("combinatorics.perm_groups.PermutationGroup", identity)
        pc = construct(
            "combinatorics.pc_groups.PolycyclicGroup", [g], [group, trivial], [5]
        )
        collector = ST("_obj_attr_get", pc, T("collector"))
        yield (
            "Collector.constructive_membership_test",
            [collector, [ST("_obj_slot", g, T("pow"), 2)], g],
        )


LEGACY_SCENARIOS = {
    "coordinatesymbols-symbol-cache-overwrites-its-coordinate-system": (
        "CoordinateSymbol.chart_identity",
        None,
        ["int", 0],
    ),
    "printing-under-evaluatefalse-shows-231": (
        "str",
        "evaluate-false",
        ["div", ["int", 2], ["int", 3]],
    ),
    "a-product-with-a-zero-factor-is-sometimes-nonzero": (
        "assumptions",
        "held-zero-product",
        ["pow", ["neg", ["fn", "cos", ["const", "GoldenRatio"]]], ["rat", -1, 2]],
    ),
}


def doc_cases(root):
    for path in sorted((root / "docs/sympy-bugs").glob("*.md")):
        text = path.read_text(encoding="utf-8")
        origin = path.relative_to(root).as_posix()
        if path.stem in LEGACY_SCENARIOS:
            op, arg, desc = LEGACY_SCENARIOS[path.stem]
            yield {
                "kind": "expr",
                "op": op,
                "arg": arg,
                "desc": desc,
                "source": origin,
                "raw_reference": True,
            }
        if path.stem == "asincoth8is-extended-real-is-sometimes-true":
            yield {
                "kind": "expr",
                "op": "assumptions",
                "arg": "coth-asin-warmed",
                "desc": ["fn", "asin", ["fn", "coth", ["int", 8]]],
                "source": origin,
                "raw_reference": True,
            }
        if path.stem == "oo-1sqrtnis-extended-positive-is-true-for-negative-n":
            for inf, fact in (
                ("oo", "is_extended_positive"),
                ("-oo", "is_extended_negative"),
            ):
                yield {
                    "kind": "expr",
                    "op": "assumptions",
                    "arg": fact,
                    "desc": [
                        "add",
                        ["const", inf],
                        ["div", ["int", 1], ["fn", "sqrt", ["sym", "n"]]],
                    ],
                    "source": origin,
                    "raw_reference": True,
                }
        for op, args in structured_cases(path.stem):
            from just.fuzzing._fuzz_table import encode

            yield {
                "kind": "table",
                "op": "@" + op,
                "arg": None,
                "desc": [
                    "table",
                    op,
                    0,
                    [encode(arg, [i]) for i, arg in enumerate(args)],
                    {},
                ],
                "source": origin,
                "raw_reference": True,
            }
        for op, args in INLINE_CASES.get(path.stem, ()):
            yield {
                "kind": "table",
                "op": "@" + op,
                "arg": None,
                "desc": ["table", op, 0, [["$s", "E", arg] for arg in args], {}],
                "source": origin,
                "raw_reference": True,
            }
        for block in re.findall(r"```python\n(.*?)```", text, re.DOTALL):
            if any(line.startswith(">>> ") for line in block.splitlines()):
                block = "\n".join(
                    line[4:]
                    for line in block.splitlines()
                    if line.startswith((">>> ", "... "))
                )
            try:
                tree = ast.parse(block)
            except SyntaxError:
                continue
            bindings = {}
            for stmt in tree.body:
                if isinstance(stmt, ast.Assign) and len(stmt.targets) == 1:
                    lhs = stmt.targets[0]
                    if (
                        isinstance(lhs, ast.Name)
                        and (value := source(stmt.value, bindings)) is not None
                    ):
                        bindings[lhs.id] = ast.parse(value, mode="eval").body
                    elif (
                        isinstance(lhs, ast.Tuple)
                        and isinstance(stmt.value, ast.Call)
                        and ast.unparse(stmt.value.func)
                        in ("symbols", "sp.symbols", "sympy.symbols")
                        and stmt.value.args
                        and isinstance(stmt.value.args[0], ast.Constant)
                        and isinstance(stmt.value.args[0].value, str)
                    ):
                        names = stmt.value.args[0].value.split()
                        if len(names) == len(lhs.elts) and all(
                            isinstance(e, ast.Name) for e in lhs.elts
                        ):
                            for target, name in zip(lhs.elts, names, strict=True):
                                value = ast.Call(
                                    func=ast.Name(id="Symbol", ctx=ast.Load()),
                                    args=[ast.Constant(name)],
                                    keywords=stmt.value.keywords,
                                )
                                if source(value, bindings) is not None:
                                    bindings[target.id] = value
                if isinstance(stmt, (ast.Expr, ast.Assign)):
                    candidate = stmt.value
                elif isinstance(stmt, ast.Assert):
                    candidate = stmt.test
                else:
                    continue
                for call in ast.walk(candidate):
                    if not isinstance(call, ast.Call):
                        continue
                    fn = call.func
                    op = (
                        fn.id
                        if isinstance(fn, ast.Name)
                        else fn.attr
                        if isinstance(fn, ast.Attribute)
                        and isinstance(fn.value, ast.Name)
                        and fn.value.id in ("sp", "sympy")
                        else None
                    )
                    args = call.args
                    if (
                        isinstance(fn, ast.Attribute)
                        and fn.attr in ("charpoly", "QRdecomposition")
                        and op is None
                    ):
                        op = "MatrixBase." + fn.attr
                        args = [fn.value, *args]
                    if op not in CALLS and op not in (
                        "MatrixBase.charpoly",
                        "MatrixBase.QRdecomposition",
                    ):
                        continue
                    rendered = [source(a, bindings) for a in args]
                    kwargs = {k.arg: source(k.value, bindings) for k in call.keywords}
                    if None in rendered or None in kwargs or None in kwargs.values():
                        continue

                    def leaf(s):
                        node = ast.parse(s, mode="eval").body
                        return (
                            ["$s", "T", node.value]
                            if isinstance(node, ast.Constant)
                            and isinstance(node.value, str)
                            else ["$s", "E", s]
                        )

                    yield {
                        "kind": "table",
                        "op": "@" + op,
                        "arg": None,
                        "desc": [
                            "table",
                            op,
                            0,
                            [leaf(s) for s in rendered],
                            {k: leaf(s) for k, s in kwargs.items()},
                        ],
                        "source": origin,
                        "raw_reference": True,
                    }
        for name in sorted(set(re.findall(r"tests/[\w/.-]+\.json", text))):
            data = root / name
            if not data.is_file():
                continue

            def walk(obj, provenance=f"{origin}:{name}"):
                if isinstance(obj, dict):
                    if all(k in obj for k in ("kind", "op", "desc")):
                        yield dict(obj, source=provenance, raw_reference=True)
                    else:
                        for v in obj.values():
                            yield from walk(v, provenance)
                elif isinstance(obj, list):
                    for v in obj:
                        yield from walk(v, provenance)

            yield from walk(json.loads(data.read_text(encoding="utf-8")))


def replay_coverage(root, paths):
    """Separate page provenance, encoded inputs, mutations, and actual runs."""
    from just.fuzzing.hunt_adversarial import BACKENDS

    pages = {
        p.relative_to(root).as_posix(): {}
        for p in sorted((root / "docs/sympy-bugs").glob("*.md"))
    }
    for path in paths:
        with path.open(encoding="utf-8") as stream:
            for line in stream:
                row = json.loads(line)
                case = row.get("case", row)
                source = case.get("source", "").split(":", 1)[0].split("#", 1)[0]
                if source not in pages:
                    continue
                key = json.dumps(
                    [case[k] for k in ("kind", "op", "desc", "arg")], sort_keys=True
                )
                state = pages[source].setdefault(key, [False, False])
                state[0] |= bool(case.get("mutation"))
                backends = row.get("backends", {})
                state[1] |= all(
                    backends.get(b, {}).get("value", [None])[0] == "ok"
                    for b in BACKENDS
                )
    for page, rows in pages.items():
        yield (
            page,
            len(rows),
            sum(m for m, _ in rows.values()),
            sum(r for _, r in rows.values()),
        )


def main():
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit-replays", nargs="+", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    if args.audit_replays:
        print(
            "| Bug page | Distinct inputs | Mutated inputs | Three returned outputs |"
        )
        print("|---|---:|---:|---:|")
        for page, cases, mutated, dispatched in replay_coverage(
            root, args.audit_replays
        ):
            print(f"| `{page}` | {cases} | {mutated} | {dispatched} |")
        return
    for c in doc_cases(root):
        print(json.dumps(c, sort_keys=True))


if __name__ == "__main__":
    main()
