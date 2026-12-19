"""Independent exact judge. No producer calls, eval, exec, or bela imports."""

import ast
import operator

import sympy as s

SYMBOLS = {name: s.Symbol(name, real=True) for name in "xyz"}
X = SYMBOLS["x"]
OPS = {ast.Add: operator.add, ast.Sub: operator.sub, ast.Mult: operator.mul}


class Invalid(ValueError):
    """Answer outside the benchmark's bounded grammar."""


def tree(text, mode):
    if not isinstance(text, str) or len(text) > 4096:
        raise Invalid("expected bounded text")
    node = ast.parse(text, mode=mode)
    if sum(1 for _ in ast.walk(node)) > 300:
        raise Invalid("too many syntax nodes")
    return node


def weight(expr):
    """Upper-bound expansion work; include coefficient sizes before powering."""
    if expr.is_Rational:
        return 1 + (int(expr.p).bit_length() + int(expr.q).bit_length()) // 128
    if expr.is_Atom:
        return 1
    if expr.is_Mul:
        value = 1
        for arg in expr.args:
            value *= weight(arg)
            if value > 512:
                break
        return value
    if expr.is_Pow and expr.exp.is_Integer:
        magnitude = abs(int(expr.exp))
        return 513 if magnitude > 128 else min(513, weight(expr.base) ** magnitude)
    value = 0
    for arg in expr.args:
        value += weight(arg)
        if value > 512:
            break
    return max(1, value)


def bounded(f, a, b, cost):
    if cost > 512:
        raise Invalid("expression complexity")
    result = f(a, b)
    if weight(result) > 512:
        raise Invalid("expression complexity")
    return result


def expression(node, env, *, polynomial=False, total=False, code=False, depth=0):
    if depth > 20:
        raise Invalid("expression nesting")

    def sub(child):
        return expression(
            child, env, polynomial=polynomial, total=total, code=code, depth=depth + 1
        )

    if isinstance(node, ast.Name) and node.id in env:
        return env[node.id]
    if (
        isinstance(node, ast.Constant)
        and type(node.value) is int
        and abs(node.value) < 10**12
    ):
        return s.Integer(node.value)
    if isinstance(node, ast.UnaryOp) and type(node.op) in {ast.UAdd, ast.USub}:
        val = sub(node.operand)
        return val if isinstance(node.op, ast.UAdd) else -val
    if isinstance(node, ast.BinOp):
        op = type(node.op)
        if op in OPS:
            a, b = sub(node.left), sub(node.right)
            if any(v.is_finite is False for v in (a, b)):
                raise Invalid("nonfinite arithmetic")
            size_a, size_b = weight(a), weight(b)
            return bounded(
                OPS[op], a, b, size_a * size_b if op is ast.Mult else size_a + size_b
            )
        if op is ast.Div and not code:
            lhs, rhs = sub(node.left), sub(node.right)
            if (
                ((total or polynomial) and not rhs.is_Rational)
                or rhs.is_zero is not False
                and not rhs.free_symbols
            ):
                raise Invalid("division outside domain")
            return bounded(operator.truediv, lhs, rhs, weight(lhs) * weight(rhs))
        if op is ast.Pow:
            base, power = sub(node.left), sub(node.right)
            if (
                not power.is_Integer
                or abs(power) > 12
                or (code and not isinstance(node.right, ast.Constant))
                or (
                    power < 0
                    and (code or ((total or polynomial) and not base.is_Rational))
                )
                or (power < 0 and base.is_zero is True)
            ):
                raise Invalid("unsupported power")
            magnitude = int(abs(power))
            if (
                base.is_Rational
                and max(int(base.p).bit_length(), int(base.q).bit_length()) * magnitude
                > 512
            ):
                raise Invalid("coefficient complexity")
            return bounded(operator.pow, base, power, weight(base) ** magnitude)
    if (
        not (polynomial or code)
        and isinstance(node, ast.Call)
        and isinstance(node.func, ast.Name)
        and node.func.id == "exp"
        and len(node.args) == 1
        and not node.keywords
    ):
        arg = sub(node.args[0])
        arg = s.expand(arg)
        a, b = arg.coeff(X, 1), arg.coeff(X, 0)
        if (
            not a.is_Rational
            or not b.is_Rational
            or arg != a * X + b
            or max(abs(a), abs(b)) > 100
        ):
            raise Invalid("nonaffine or large exponential argument")
        return s.exp(arg)
    raise Invalid("unsupported syntax")


def parse(text, variables="", **options):
    env = {name: SYMBOLS[name] for name in variables}
    node = tree(text, "eval").body
    if not variables and not options.get("polynomial") and not options.get("total"):
        literal = node.operand if isinstance(node, ast.UnaryOp) else node
        if isinstance(literal, ast.Name) and literal.id == "oo":
            if not isinstance(node, ast.UnaryOp) or isinstance(node.op, ast.UAdd):
                return s.oo
            if isinstance(node.op, ast.USub):
                return -s.oo
    return expression(node, env, **options)


def equal(left, right):
    if left == right and left not in (s.nan, s.zoo):
        return True
    if left.has(s.oo, -s.oo, s.zoo, s.nan) or right.has(s.oo, -s.oo, s.zoo, s.nan):
        return False
    return s.expand(s.together(left - right).as_numer_denom()[0]) == 0


def exact(actual, target, **options):
    try:
        return equal(parse(actual, **options), parse(target, **options))
    except (ValueError, TypeError, SyntaxError, ArithmeticError, RecursionError):
        return False


def code_matrix(text, variables, expected):
    body = tree(text, "exec").body
    if len(body) != 1 or not isinstance(body[0], ast.FunctionDef):
        raise Invalid("expected one function definition")
    fn = body[0]
    args = fn.args
    if (
        fn.name != "jacobian"
        or fn.decorator_list
        or fn.returns
        or getattr(fn, "type_params", [])
        or [a.arg for a in args.args] != variables
        or any(a.annotation for a in args.args)
        or args.posonlyargs
        or args.kwonlyargs
        or args.defaults
        or args.vararg
        or args.kwarg
    ):
        raise Invalid("wrong signature")
    env = {name: SYMBOLS[name] for name in variables}
    for stmt in fn.body[:-1]:
        if (
            not isinstance(stmt, ast.Assign)
            or len(stmt.targets) != 1
            or not isinstance(stmt.targets[0], ast.Name)
            or stmt.targets[0].id in env
            or stmt.targets[0].id == "__debug__"
        ):
            raise Invalid("expected single assignments to fresh locals")
        env[stmt.targets[0].id] = expression(stmt.value, env, code=True)
    ret = fn.body[-1]
    if not isinstance(ret, ast.Return):
        raise Invalid("missing final return")
    if not isinstance(ret.value, (ast.List, ast.Tuple)) or len(ret.value.elts) != len(
        expected
    ):
        raise Invalid("row count")
    for row, refs in zip(ret.value.elts, expected, strict=True):
        if not isinstance(row, (ast.List, ast.Tuple)) or len(row.elts) != len(refs):
            raise Invalid("column count")
        for node, ref in zip(row.elts, refs, strict=True):
            yield equal(
                expression(node, env, code=True), parse(ref, variables, polynomial=True)
            )


def score(task, answer):
    """Return a fraction in [0,1]. Malformed or unsupported answers fail closed."""
    criterion = task["acceptance"]
    check, ref = criterion["check"], criterion["reference"]
    args = task["tool_example"]["args"]
    try:
        if check == "scalar":
            return int(exact(answer, ref))
        if check == "polynomial":
            poly = parse(answer, "x", polynomial=True)
            return int(
                poly.is_polynomial(X)
                and s.degree(poly, X) <= 1
                and exact(answer, ref, variables="x", polynomial=True)
            )
        if check in {"roots", "multiset"}:
            if not isinstance(answer, list) or len(answer) > len(ref):
                return 0
            unclaimed = list(ref)
            for item in answer:
                match = next(
                    (i for i, target in enumerate(unclaimed) if exact(item, target)),
                    None,
                )
                if match is None:
                    return 0
                unclaimed.pop(match)
            return len(answer) / len(ref)
        if check in {"matrix", "coefficients"}:
            if not isinstance(answer, list) or len(answer) != len(ref):
                return 0
            if check == "matrix":
                if any(
                    not isinstance(row, list) or len(row) != len(want)
                    for row, want in zip(answer, ref, strict=True)
                ):
                    return 0
                answer, ref = (
                    [item for row in rows for item in row] for rows in (answer, ref)
                )
            return sum(exact(a, b) for a, b in zip(answer, ref, strict=True)) / len(ref)
        if check == "ivp":
            y = parse(answer, "x", total=True)
            residual = y.diff(X) + parse(args["a"]) * y - parse(args["b"], "x")
            if not equal(residual, s.S.Zero):
                return 0
            return 1 if equal(y.subs(X, 0), s.Integer(args["y0"])) else 0.5
        if check == "code":
            cells = list(code_matrix(answer, args["variables"], ref))
            return sum(cells) / len(cells)
        if check == "quantity":
            if not isinstance(answer, dict) or set(answer) != {"unit", "value"}:
                return 0
            return int(
                answer["unit"] == ref["unit"] and exact(answer["value"], ref["value"])
            )
    except (ValueError, TypeError, SyntaxError, ArithmeticError, RecursionError):
        return 0
    raise ValueError(f"unknown criterion: {check}")
