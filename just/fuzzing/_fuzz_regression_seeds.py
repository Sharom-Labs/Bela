"""Extract literal historical table-fuzzer fixtures without importing tests."""

import ast
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "just"))


def fixtures(root):
    import _native_case_types as types

    from just.fuzzing._fuzz_table import _has_ref, encode

    constructors = {
        name: getattr(types, name)
        for name in [
            "C",
            "D",
            "DP",
            "E",
            "K",
            "LT",
            "M",
            "OB",
            "P",
            "SM",
            "ST",
            "T",
            "X",
        ]
    }

    from operator import add, mul, pow, sub

    from _native_cases_data.discrete.combinatorics.core.cases import _PERM

    def read(node, names):
        def child(x):
            return read(x, names)

        match node:
            case ast.Name(id=name) if name in names:
                return names[name]
            case ast.Tuple(elts=elts):
                return tuple(map(child, elts))
            case ast.List(elts=elts):
                return list(map(child, elts))
            case ast.Dict(keys=keys, values=values) if None not in keys:
                return {child(k): child(v) for k, v in zip(keys, values, strict=True)}
            case ast.BinOp(left=left, op=operator, right=right) if type(operator) in (
                ast.Add,
                ast.Sub,
                ast.Mult,
                ast.Pow,
            ):
                a, b = child(left), child(right)
                if (
                    type(a) is not int
                    or type(b) is not int
                    or max(a.bit_length(), b.bit_length()) > 256
                ):
                    raise ValueError("outside bounded integer grammar")
                if isinstance(operator, ast.Pow) and not 0 <= b <= 128:
                    raise ValueError("integer exponent budget")
                return {ast.Add: add, ast.Sub: sub, ast.Mult: mul, ast.Pow: pow}[
                    type(operator)
                ](a, b)
            case ast.UnaryOp(op=ast.USub(), operand=operand):
                arg = child(operand)
                if type(arg) not in (int, float):
                    raise ValueError("unsupported negation")
                return -arg
            case ast.JoinedStr(values=values):
                pieces = []
                for item in values:
                    match item:
                        case ast.Constant(value=text) if type(text) is str:
                            pieces.append(text)
                        case ast.FormattedValue(
                            value=ast.Name(id=name), conversion=-1, format_spec=None
                        ) if type(names.get(name)) is str:
                            pieces.append(names[name])
                        case _:
                            raise ValueError("unsupported fixture field interpolation")
                return "".join(pieces)
            case ast.Call(
                func=ast.Name(id="_G"), args=[ast.Constant(value=text)], keywords=[]
            ) if type(text) is str:
                match ast.parse(text, mode="eval").body:
                    case ast.Call(
                        func=ast.Name(id=("SymmetricGroup" | "DihedralGroup") as group),
                        args=[n],
                        keywords=[],
                    ):
                        return types.ST(
                            "_obj_construct",
                            types.T("sympy.combinatorics.named_groups." + group),
                            child(n),
                        )
                raise ValueError("unsupported permutation group")
            case ast.Call(func=ast.Name(id="_p"), args=args, keywords=[]):
                values = list(map(child, args))
                if any(type(v) is not int for v in values):
                    raise ValueError("invalid permutation entries")
                return types.ST(
                    "_obj_construct", types.T("sympy.combinatorics.Permutation"), values
                )
            case ast.Call(func=ast.Name(id=name), args=args, keywords=kw) if (
                name in constructors
            ):
                if any(k.arg is None for k in kw):
                    raise ValueError("keyword expansion unsupported")
                return constructors[name](
                    *map(child, args), **{k.arg: child(k.value) for k in kw}
                )
        return ast.literal_eval(node)

    def expand(node, names):
        if not isinstance(node, ast.Starred):
            yield read(node, names)
            return
        expr = node.value
        if not isinstance(expr, ast.GeneratorExp) or not 1 <= len(expr.generators) <= 3:
            raise ValueError("unsupported starred fixture")
        produced = 0

        def step(at, env):
            nonlocal produced
            if at == len(expr.generators):
                produced += 1
                if produced > 64:
                    raise ValueError("fixture expansion budget")
                yield read(expr.elt, env)
                return
            gen = expr.generators[at]
            if (
                gen.ifs
                or gen.is_async
                or not isinstance(gen.iter, (ast.List, ast.Tuple))
            ):
                raise ValueError("unsupported fixture iterator")
            for value in read(gen.iter, env):
                target = gen.target
                if isinstance(target, ast.Name):
                    child = {target.id: value}
                elif isinstance(target, ast.Tuple) and all(
                    isinstance(t, ast.Name) for t in target.elts
                ):
                    child = {t.id: v for t, v in zip(target.elts, value, strict=True)}
                else:
                    raise ValueError("unsupported fixture binding")
                yield from step(at + 1, env | child)

        yield from step(0, names)

    for path in sorted((root / "tests/py").rglob("test_fuzz_table_findings.py")):
        tree = ast.parse(path.read_text(encoding="utf-8"))
        names = {"_PERM": _PERM}
        for statement in tree.body:
            if not isinstance(statement, ast.Assign) or not isinstance(
                statement.value, (ast.List, ast.Tuple)
            ):
                continue
            if not any(
                isinstance(t, ast.Name)
                and (t.id.endswith("CASES") or t.id == "REFUSED")
                for t in statement.targets
            ):
                continue
            names["_S3"] = types.ST(
                "_obj_construct",
                types.T("sympy.combinatorics.named_groups.SymmetricGroup"),
                3,
            )
            for node in statement.value.elts:
                try:
                    expanded = list(expand(node, names))
                except (ValueError, TypeError, SyntaxError):
                    continue
                for op, args, kw in expanded:
                    if (
                        not isinstance(op, str)
                        or not isinstance(args, (list, tuple))
                        or not isinstance(kw, dict)
                    ):
                        continue
                    positional = [encode(a, [i]) for i, a in enumerate(args)]
                    named = {k: encode(v, [k]) for k, v in kw.items()}
                    if _has_ref([positional, named]):
                        continue
                    yield {
                        "kind": "table",
                        "op": "@" + op,
                        "arg": None,
                        "desc": ["table", op, 0, positional, named],
                        "source": f"{path.relative_to(root).as_posix()}:{node.lineno}",
                        "raw_reference": True,
                    }


def structured_expression(expression, invocation, symbols, source):
    """Translate the non-sympify holonomic and quantum fixture vocabulary."""
    from _native_case_types import E, ST, T

    def receiver(node):
        match node:
            case ast.Call(
                func=ast.Name(id="expr_to_holonomic"),
                args=[expr, variable],
                keywords=[],
            ):
                args = [source(a, symbols) for a in (expr, variable)]
                if None not in args:
                    return ST(
                        "_obj_construct",
                        T("sympy.holonomic.expr_to_holonomic"),
                        *map(E, args),
                    )
            case ast.Call(
                func=ast.Name(
                    id=("Operator" | "Bra" | "Ket" | "TensorProduct") as name
                ),
                args=args,
                keywords=[],
            ):
                rendered = [receiver(a) for a in args]
                if all(a is not None for a in rendered):
                    return ST(
                        "_obj_construct", T("sympy.physics.quantum." + name), *rendered
                    )
            case ast.BinOp(left=left, op=operator, right=right) if type(operator) in (
                ast.Mult,
                ast.Pow,
            ):
                a, b = receiver(left), receiver(right)
                if a is not None and b is not None:
                    return ST(
                        "_obj_slot",
                        a,
                        T("mul" if isinstance(operator, ast.Mult) else "pow"),
                        b,
                    )
            case ast.Constant(value=text) if isinstance(text, str):
                return T(text)
            case _:
                text = source(node, symbols)
                if text is not None:
                    return E(text)
        return None

    def observe(node, obj):
        match node:
            case ast.Name(id="E"):
                return obj
            case ast.Call(
                func=ast.Attribute(
                    value=ast.Name(id="E"),
                    attr=("integrate" | "diff" | "to_sequence") as method,
                ),
                args=args,
                keywords=[],
            ):
                args = [receiver(a) for a in args]
                if all(a is not None for a in args):
                    return ST("_obj_call", obj, T(method), *args)
            case ast.Call(
                func=ast.Name(id=("Dagger" | "qapply") as name),
                args=[ast.Name(id="E")],
                keywords=[],
            ):
                return ST("_obj_construct", T("sympy.physics.quantum." + name), obj)
        return None

    obj = receiver(expression)
    if not isinstance(obj, ST):
        return None
    match invocation:
        case ast.Call(func=ast.Name(id="str"), args=[term], keywords=[]):
            if (arg := observe(term, obj)) is not None:
                return "_obj_call", [arg, T("__str__")]
        case ast.Call(func=ast.Name(id="srepr"), args=[term], keywords=[]):
            if (arg := observe(term, obj)) is not None:
                return "srepr", [arg]
        case ast.Compare(left=ast.Name(id="E"), ops=[ast.Eq()], comparators=[term]):
            if (arg := receiver(term)) is not None:
                return "_obj_slot", [obj, T("eq"), arg]
        case ast.Call(func=ast.Name(id="Dagger"), args=[ast.Name(id="E")], keywords=[]):
            return "srepr", [observe(invocation, obj)]
    return None


def historical_projection(expression, invocation, symbols, source):
    """Replay the legacy observations that are not method or function calls."""
    from _native_case_types import E, ST, T

    def argument(node):
        match node:
            case ast.Call(
                func=ast.Attribute(value=ast.Name(id="Mul"), attr="_from_args"),
                args=[ast.List(elts=elts)],
                keywords=[],
            ):
                args = [source(v, symbols) for v in elts]
                if None not in args:
                    return ST(
                        "_obj_call",
                        ST("_obj_class", E("x*y")),
                        T("_from_args"),
                        [E(v) for v in args],
                    )
            case ast.BinOp(left=left, op=ast.Add(), right=right):
                a, b = argument(left), argument(right)
                if a is not None and b is not None:
                    return ST("_obj_slot", a, T("add"), b)
            case ast.Call(
                func=ast.Name(id="Basic"), args=[ast.Constant(value=None)], keywords=[]
            ):
                return ST("_obj_construct", T("sympy.core.basic.Basic"), None)
            case _:
                if (text := source(node, symbols)) is not None:
                    return E(text)
        return None

    if ast.unparse(invocation) == "count_ops(E, visual=True)":
        if (obj := argument(expression)) is not None:
            return "count_ops", [obj], {"visual": True}
    selector = {
        "E": "identity",
        "(E.func.__name__, E.args)": "head-and-args",
        "(E.args, E == Basic(None), str(E))": "null-basic",
        "[a.args for a in (E + y).args]": "add-y-child-args",
    }.get(ast.unparse(invocation))
    if selector and (obj := argument(expression)) is not None:
        return "history.observe", [obj, T(selector)], {}
    return None


def expression_fixtures(root):
    from just.fuzzing._fuzz_document_seeds import CALLS, source
    from just.fuzzing._fuzz_gen import SYMBOLS
    from just.fuzzing._fuzz_table import encode

    path = root / "tests/py/fuzz/core/test_fuzz_differential_findings.py"
    tree = ast.parse(path.read_text(encoding="utf-8"))
    cases = next(
        statement.value
        for statement in tree.body
        if isinstance(statement, ast.Assign)
        and any(isinstance(t, ast.Name) and t.id == "CASES" for t in statement.targets)
    )
    symbols = {
        key: ast.parse(
            f"Symbol({key!r}, "
            + ", ".join(f"{k}={v!r}" for k, v in facts.items())
            + ")",
            mode="eval",
        ).body
        for key, facts in SYMBOLS.items()
        if facts
    }

    def leaf(text):
        node = ast.parse(text, mode="eval").body
        if isinstance(node, ast.Constant) and isinstance(node.value, str):
            return ["$s", "T", node.value]
        return ["$s", "E", text]

    for node in cases.elts:
        try:
            setup, call = ast.literal_eval(node)
            expression = ast.parse(setup, mode="eval").body
            invocation = ast.parse(call, mode="eval").body
        except (ValueError, SyntaxError, TypeError):
            continue
        origin = f"{path.relative_to(root).as_posix()}:{node.lineno}"
        expr = source(expression, symbols)
        structured = (
            structured_expression(expression, invocation, symbols, source)
            if expr is None
            else None
        )
        projection = (
            (structured[0], structured[1], {})
            if structured
            else (historical_projection(expression, invocation, symbols, source))
        )
        if projection:
            op, args, options = projection
            yield {
                "kind": "table",
                "op": "@" + op,
                "arg": None,
                "desc": [
                    "table",
                    op,
                    0,
                    [encode(a, [i]) for i, a in enumerate(args)],
                    options,
                ],
                "source": origin,
                "raw_reference": True,
            }
            continue
        if not isinstance(invocation, ast.Call) or any(
            k.arg is None for k in invocation.keywords
        ):
            continue
        receiver = []
        function = invocation.func
        if isinstance(function, ast.Name) and function.id in CALLS | {
            "str",
            "repr",
            "srepr",
            "pretty",
            "latex",
            "manual_diff",
        }:
            op = {"str": "Expr.__str__", "repr": "Expr.__repr__"}.get(
                function.id, function.id
            )
        elif (
            isinstance(function, ast.Attribute)
            and isinstance(function.value, ast.Name)
            and function.value.id == "E"
        ):
            method = function.attr
            constructor = (
                expression.func.id
                if isinstance(expression, ast.Call)
                and isinstance(expression.func, ast.Name)
                else None
            )
            if constructor == "Matrix" and method in {
                "trace",
                "jordan_form",
                "eigenvects",
            }:
                op = "MatrixBase." + method
            elif constructor == "Poly" and method in {"eval", "subs", "xreplace"}:
                op = "Poly." + method
            elif method in {
                "diff",
                "expand",
                "as_real_imag",
                "conjugate",
                "as_leading_term",
                "nseries",
                "_eval_nseries",
                "as_terms",
            }:
                op = "Expr." + method
            else:
                continue
            receiver = [function.value]
        else:
            continue
        if expr is None:
            continue
        names = symbols | {"E": ast.parse(expr, mode="eval").body}
        args = [source(arg, names) for arg in [*receiver, *invocation.args]]
        kw = {k.arg: source(k.value, names) for k in invocation.keywords}
        if None in args or None in kw.values():
            continue
        yield {
            "kind": "table",
            "op": "@" + op,
            "arg": None,
            "desc": [
                "table",
                op,
                0,
                [leaf(x) for x in args],
                {k: leaf(v) for k, v in kw.items()},
            ],
            "source": f"{path.relative_to(root).as_posix()}:{node.lineno}",
            "raw_reference": True,
        }


def descriptor_fixtures(root):
    """Recover raw and minimized replay descriptors from archival JSON."""
    seen = set()

    def walk(value, location=()):
        if isinstance(value, dict):
            if {"kind", "op", "desc"} <= value.keys():
                yield location, value
                return
            for key, child in value.items():
                yield from walk(child, (*location, key))
        elif isinstance(value, list):
            for i, child in enumerate(value):
                yield from walk(child, (*location, i))

    for path in sorted((root / "tests/py/fuzz").rglob("*.json")):
        for location, item in walk(json.loads(path.read_text(encoding="utf-8"))):
            descriptor = {key: item.get(key) for key in ("kind", "op", "desc", "arg")}
            identity = json.dumps(descriptor, sort_keys=True)
            if identity in seen:
                continue
            seen.add(identity)
            identifier = "/".join(map(str, location))
            yield dict(
                descriptor,
                raw_reference=True,
                source=f"{path.relative_to(root).as_posix()}:{identifier}",
            )


if __name__ == "__main__":
    from itertools import chain

    for row in chain(
        fixtures(ROOT), expression_fixtures(ROOT), descriptor_fixtures(ROOT)
    ):
        print(json.dumps(row, sort_keys=True))
