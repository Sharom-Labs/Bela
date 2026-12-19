"""Recheck saved polynomial Rubi primitives without rerunning any producer."""

import ast
import re

from just.fuzzing._fuzz_adversarial_oracle import parametric_primitive

_SOURCE = re.compile(
    r"Symbol\('p', (positive|negative|integer|real|complex)=True\)"
    r"\*\(\(x-\((-?\d+)\)\)\)\*\*(\d+)"
)


def _parse(m, source):
    # These are constructor-only srepr trees; do not evaluate a ledger string
    # as Python or let it refer to modules, attributes, or arbitrary functions.
    allowed = {
        k: getattr(m, k) for k in ("Add", "Mul", "Pow", "Integer", "Rational", "Symbol")
    }
    facts = {"positive", "negative", "integer", "real", "complex"}
    fuel = 512

    def walk(node, depth=0):
        nonlocal fuel
        fuel -= 1
        if fuel < 0 or depth > 32:
            raise ValueError("constructor tree budget")
        if isinstance(node, ast.Constant) and type(node.value) in (bool, int, str):
            return node.value
        if (
            isinstance(node, ast.UnaryOp)
            and isinstance(node.op, ast.USub)
            and isinstance(node.operand, ast.Constant)
            and type(node.operand.value) is int
        ):
            return -node.operand.value
        if (
            isinstance(node, ast.Call)
            and isinstance(node.func, ast.Name)
            and node.func.id in allowed
        ):
            if any(
                k.arg not in facts or node.func.id != "Symbol" for k in node.keywords
            ):
                raise ValueError("unexpected constructor keyword")
            if node.func.id == "Pow" and (
                len(node.args) != 2
                or not isinstance(node.args[1], ast.Call)
                or not isinstance(node.args[1].func, ast.Name)
                or node.args[1].func.id != "Integer"
            ):
                raise ValueError("not a polynomial power")
            args = [walk(x, depth + 1) for x in node.args]
            kwargs = {k.arg: walk(k.value, depth + 1) for k in node.keywords}
            if node.func.id == "Pow" and not (
                args[1].is_Integer and 0 <= args[1] <= 32
            ):
                raise ValueError("power budget")
            return allowed[node.func.id](*args, **kwargs)
        raise ValueError("outside polynomial constructor fragment")

    if len(source) > 8000:
        raise ValueError("constructor text budget")
    return walk(ast.parse(source, mode="eval").body)


def refinements(row):
    c = row["case"]
    if c["op"] != "@rubi_integrate" or c.get("grammar") != "assumptions-branches":
        return {}
    match c["desc"]:
        case ["table", "rubi_integrate", _, [["$s", "E", src], ["$s", "E", "x"]], {}]:
            shape = _SOURCE.fullmatch(src)
        case _:
            return {}
    if not shape or abs(int(shape[2])) > 7 or int(shape[3]) not in range(1, 12):
        return {}
    import sympy as m

    if m.__version__ != "1.14.0":
        raise RuntimeError(
            "saved certificate requires pinned SymPy 1.14.0 constructors"
        )
    x = m.Symbol("x")
    inp = m.Symbol("p", **{shape[1]: True}) * (x - int(shape[2])) ** int(shape[3])
    proofs = {}
    for side, backend in row["backends"].items():
        value, saved = backend["value"], backend["proof"]
        if value[0] != "ok" or isinstance(saved, dict) and saved["kind"] != "unknown":
            continue
        try:
            proof = parametric_primitive(m, inp, x, _parse(m, value[1]))
        except (AttributeError, TypeError, ValueError, SyntaxError, ZeroDivisionError):
            continue
        if proof["kind"] == "proven-by-exact-check":
            proofs[side] = proof
    return proofs
