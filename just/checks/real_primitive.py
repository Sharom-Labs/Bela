"""Offline real-domain primitive certificates. Not a runtime permission.

The input is the *raw* FullForm tree; obligations are taken before cancellation.
Positive-base powers use the positive real branch. Variable endpoints where
roots are zero are deliberately outside the open differentiability domain.
"""

import ast
import re
from dataclasses import dataclass
from functools import lru_cache

import sympy as s


class Refuse(ValueError):
    pass


class LogAbs(s.Function):
    """Real log(abs(u)), only for nonzero u."""

    def fdiff(self, argindex=1):
        if argindex != 1:
            raise ValueError("unary LogAbs")
        return 1 / self.args[0]


HEADS = {"Plus", "Times", "Power", "Sqrt", "Log", "ArcTan", "Exp", "Sin", "Cos"}
SPECIALS = {"Pi": s.pi, "E": s.E}


@lru_cache(maxsize=256)
def parse(source):
    """Bounded data-only FullForm reader; no evaluator, imports or attributes."""
    tokens = re.findall(r"-?\d+|[A-Za-z][A-Za-z0-9]*|[][ ,]", source)
    if "".join(tokens) != source or len(tokens) > 700:
        raise Refuse("function-class: unsupported FullForm or tree budget")
    tokens = [t for t in tokens if t != " "]
    i = 0

    def read(depth):
        nonlocal i
        if depth > 20 or i >= len(tokens):
            raise Refuse("function-class: tree budget")
        atom = tokens[i]
        i += 1
        if atom in "[],":
            raise Refuse("function-class: invalid FullForm")
        if i == len(tokens) or tokens[i] != "[":
            return atom
        i += 1
        args = [read(depth + 1)]
        while i < len(tokens) and tokens[i] == ",":
            i += 1
            args.append(read(depth + 1))
        if i == len(tokens) or tokens[i] != "]":
            raise Refuse("function-class: invalid FullForm")
        i += 1
        return atom, *args

    tree = read(0)
    if i != len(tokens):
        raise Refuse("function-class: invalid FullForm")
    return tree


@lru_cache(maxsize=2048)
def inspect(tree):
    """Shape only; reuses common subexpressions across the immutable corpus."""
    if isinstance(tree, str):
        return frozenset() if tree.lstrip("-").isdigit() else frozenset(
            [tree]
        ), frozenset()
    head, *args = tree
    children = [inspect(t) for t in args]
    return frozenset().union(*(a for a, _ in children)), frozenset([head]).union(
        *(b for _, b in children)
    )


def classification(tree, var, carrier):
    atoms, heads = inspect(tree)
    found = set()
    if heads - HEADS or atoms & {"I"}:
        found.add("function-class")
    if atoms - SPECIALS.keys() - {var, "I"}:
        found.add("parameter")

    def domain(t):
        if isinstance(t, str):
            return False
        op, *args = t
        return (
            op in {"Sqrt", "Log"}
            or (
                op == "Power"
                and (not isinstance(args[-1], str) or not args[-1].isdigit())
            )
            or any(domain(a) for a in args)
        )

    if domain(tree):
        found.add("branch/domain")
    if carrier:
        found.add("carrier")

    @lru_cache(maxsize=256)
    def degree_class(t):
        if isinstance(t, str):
            return "polynomial"
        head, *children = t
        if head not in {"Plus", "Times", "Power", "Sqrt"}:
            return "analytic/other"
        if head == "Sqrt":
            return "algebraic-power"
        if head == "Power":
            n = children[1]
            if not isinstance(n, str):
                # Corpus rational exponents are FullForm arithmetic, not code.
                names, _ = inspect(n)
                if names:
                    return "symbolic-power"
                return "algebraic-power"
            if not n.lstrip("-").isdigit():
                return "symbolic-power"
            if n.startswith("-") and degree_class(children[0]) == "polynomial":
                return "rational"
        levels = (
            "polynomial",
            "rational",
            "algebraic-power",
            "symbolic-power",
            "analytic/other",
        )
        return max((degree_class(c) for c in children), key=levels.index)

    kind = degree_class(tree)
    if kind in {"symbolic-power", "analytic/other"}:
        found.add("function-class")
    return sorted(found or {"function-class"}), kind


def scalar_power(expr):
    if expr.is_Rational and abs(expr.p) <= 128 and expr.q <= 12:
        return expr
    raise Refuse("parameter: symbolic exponent or power budget")


def require(kind, e, obligations):
    """Certify unconditional easy signs; otherwise record a canonical predicate."""
    if e.is_number and (e.is_nonpositive if kind == ">0" else e.is_zero):
        raise Refuse("branch/domain: empty real domain")
    if kind == ">0" and e.is_positive or kind == "!=0" and e.is_nonzero:
        return
    if e.is_Mul and kind == "!=0":
        for a in e.args:
            require(kind, a, obligations)
        return
    if e.is_Pow and e.exp.is_Integer and e.exp != 0 and kind == "!=0":
        require(kind, e.base, obligations)
        return
    if s.count_ops(e) > 50:
        raise Refuse("branch/domain: predicate budget")
    # Split exact numeric polynomial denominators into primitive factors so
    # an expanded original denominator and its factored derivative carry the
    # same obligations. A positive discriminant is NOT a no-root proof.
    if kind == "!=0" and len(e.free_symbols) == 1:
        (v,) = e.free_symbols
        if e.is_polynomial(v) and s.degree(e, v) <= 10:
            try:
                q = s.Poly(e, v, domain=s.QQ)
            except (s.PolynomialError, s.polys.polyerrors.CoercionFailed):
                pass
            else:
                for base, _ in q.factor_list()[1]:
                    if base.degree() == 2 and base.discriminant() < 0:
                        continue
                    _, base = base.as_expr().as_content_primitive()
                    obligations.add((kind, base))
                return
    e = s.expand(e)
    scale, e = e.as_content_primitive()
    if kind == "!=0" and e.could_extract_minus_sign():
        e = -e
    if scale <= 0:  # defensive: content is positive
        raise Refuse("branch/domain: predicate normalization")
    obligations.add((kind, e))


def covers(needed, available):
    return all(
        (kind, e) in available or kind == "!=0" and (">0", e) in available
        for kind, e in needed
    )


def input_expression(tree, x):
    obligations = set()

    @lru_cache(maxsize=256)
    def read(t):
        if isinstance(t, str):
            if t.lstrip("-").isdigit():
                if len(t) > 7:
                    raise Refuse("function-class: coefficient budget")
                return s.Integer(t)
            if t == "I":
                raise Refuse("function-class: complex constant")
            return SPECIALS.get(t, s.Symbol(t, real=True))
        head, *args = t
        a = [read(k) for k in args]
        if head == "Plus":
            return s.Add(*a)
        if head == "Times":
            return s.Mul(*a)
        if head in {"Power", "Sqrt"}:
            b, n = a if head == "Power" else (a[0], s.S.Half)
            n = scalar_power(n)
            if n.q != 1:
                # A rational power in an exponent is exact arithmetic, too.
                require(">0", b, obligations)
            elif n < 0:
                require("!=0", b, obligations)
            return b**n
        if head == "Log":
            require(">0", a[0], obligations)
        functions = {
            "Log": s.log,
            "ArcTan": s.atan,
            "Exp": s.exp,
            "Sin": s.sin,
            "Cos": s.cos,
        }
        if head not in functions or len(a) != 1:
            raise Refuse("function-class: unsupported head")
        return functions[head](*a, evaluate=False)

    f = read(tree)
    # Reject expressions whose canonical data cannot be checked by the same grammar.
    expression_domain(f, x)
    return f, obligations


@lru_cache(maxsize=512)
def expression_domain(e, x):
    """Collect domain requirements from a candidate before differentiation."""
    obligations = set()
    seen = set()
    todo = [(e, 0)]
    while todo:
        node, depth = todo.pop()
        if node in seen:
            continue
        if depth > 24 or len(seen) >= 350:
            raise Refuse("function-class: expression budget")
        seen.add(node)
        if node.is_Rational or node in (s.S.Pi, s.S.Exp1):
            continue
        if node.is_Symbol and node.is_real is True:
            continue
        if node.is_Pow:
            b, n = node.args
            n = scalar_power(n)
            if n.q != 1:
                require(">0", b, obligations)
            elif n < 0:
                require("!=0", b, obligations)
        elif node.func in {LogAbs, s.log}:
            require("!=0" if node.func is LogAbs else ">0", node.args[0], obligations)
        elif not (
            node.is_Add or node.is_Mul or node.func in {s.atan, s.exp, s.sin, s.cos}
        ):
            raise Refuse("carrier: unsupported primitive expression")
        todo.extend((a, depth + 1) for a in node.args)
    return frozenset(obligations)


def read_strict(source):
    """Read only finite scalar srepr constructors; retain raw branch heads."""
    constructors = {
        "Integer": s.Integer,
        "Rational": s.Rational,
        "Add": s.Add,
        "Mul": s.Mul,
        "Pow": s.Pow,
        "log": s.log,
        "atan": s.atan,
        "exp": s.exp,
        "sin": s.sin,
        "cos": s.cos,
    }
    if len(source) > 16_384:
        raise Refuse("carrier: strict structure budget")

    def read(node, depth=0):
        if depth > 24:
            raise Refuse("carrier: strict structure budget")
        if isinstance(node, ast.Name) and node.id in {"pi", "E"}:
            return s.pi if node.id == "pi" else s.E
        if isinstance(node, ast.Constant) and type(node.value) in {int, str}:
            return node.value
        if (
            isinstance(node, ast.UnaryOp)
            and isinstance(node.op, ast.USub)
            and (
                isinstance(node.operand, ast.Constant)
                and type(node.operand.value) is int
            )
        ):
            return -node.operand.value
        if (
            isinstance(node, ast.Call)
            and isinstance(node.func, ast.Name)
            and not node.keywords
        ):
            name = node.func.id
            if name == "log" and len(node.args) == 1:
                child = node.args[0]
                if (
                    isinstance(child, ast.Call)
                    and isinstance(child.func, ast.Name)
                    and child.func.id == "Abs"
                    and len(child.args) == 1
                    and not child.keywords
                ):
                    return LogAbs(read(child.args[0], depth + 2))
            args = [read(a, depth + 1) for a in node.args]
            if name == "Symbol" and len(args) == 1 and isinstance(args[0], str):
                return s.Symbol(args[0], real=True)
            if name in constructors:
                return constructors[name](
                    *args,
                    **(
                        {"evaluate": False}
                        if name not in {"Integer", "Rational"}
                        else {}
                    ),
                )
        raise Refuse("carrier: strict outside scalar grammar")

    return read(ast.parse(source, mode="eval").body)


def real_witness(domain):
    """Rule out vacuous proofs; a witness is not used as an identity proof."""
    if not domain:
        return {}
    variables = sorted(
        set().union(*(e.free_symbols for _, e in domain)), key=s.default_sort_key
    )
    import random

    rng = random.Random(1713)
    values = [-5, -2, -1, 0, 1, 2, 5]
    trials = ([n] * len(variables) for n in values)
    for trial in [
        *trials,
        *([rng.choice(values) for _ in variables] for _ in range(24)),
    ]:
        at = dict(zip(variables, trial, strict=True))
        good = True
        for kind, e in domain:
            v = s.sympify(e.xreplace(at))
            if v.is_Rational:
                ok = v > 0 if kind == ">0" else v != 0
            else:
                try:
                    interval = arb_value(v, 80)
                    ok = (
                        interval > 0
                        if kind == ">0"
                        else interval.is_finite() and not interval.contains(0)
                    )
                except (Refuse, ValueError, ZeroDivisionError):
                    ok = False
            if not ok:
                good = False
                break
        if good:
            return {str(k): v for k, v in at.items()}
    raise Refuse("branch/domain: no certified nonempty real chart")


@lru_cache(maxsize=256)
def normal_form(e, symbols):
    """Clear denominators, then reduce monic radical relations R**q - base.

    A zero numerator in the quotient implies zero on the previously certified
    positive branch. Nonzero normal forms are not necessarily refutations.
    """
    roots = {}
    analytic = {}

    @lru_cache(maxsize=512)
    def lift(t):
        if t.is_Pow and t.exp.is_Rational and t.exp.q != 1:
            base, n = t.args
            key = (base, n.q)
            if key not in roots:
                b = lift(base)
                if (
                    b.free_symbols - symbols
                    or len(roots) >= 5
                    or not b.is_polynomial(*symbols)
                ):
                    raise Refuse(
                        "branch/domain: nested or nonpolynomial radical relation"
                    )
                roots[key] = (s.Dummy("root"), b)
            return roots[key][0] ** n.p
        if t.func in {s.sin, s.cos, s.exp, s.atan, s.log, LogAbs} or t in (s.pi, s.E):
            return analytic.setdefault(t, s.Dummy("analytic"))
        return t.func(*(lift(a) for a in t.args)) if t.args else t

    p = s.cancel(lift(e)).as_numer_denom()[0]
    for (_, degree), (r, b) in roots.items():
        p = s.rem(p, r**degree - b, r)
    return p, analytic, roots


def arb_value(e, precision):
    """Whole constant-expression enclosure; no floating-point tolerances."""
    from flint import arb, ctx

    with ctx.workprec(precision):
        if e.is_Rational:
            return arb(int(e.p)) / arb(int(e.q))
        if e == s.pi:
            return arb.pi()
        if e == s.E:
            return arb(1).exp()
        a = [arb_value(v, precision) for v in e.args]
        if e.is_Add:
            return sum(a, arb(0))
        if e.is_Mul:
            out = arb(1)
            for v in a:
                out *= v
            return out
        if e.is_Pow:
            return a[0] ** a[1]
        if e.func is LogAbs:
            return abs(a[0]).log()
        fn = {
            s.sin: "sin",
            s.cos: "cos",
            s.exp: "exp",
            s.atan: "atan",
            s.log: "log",
        }.get(e.func)
        if fn:
            return getattr(a[0], fn)()
        raise Refuse("function-class: Arb expression unsupported")


def existing_zero_equivalence(e):
    """Use the native bela zero equivalence on the same closed constant DAG."""
    import sympy_bela.sympy as m

    constructors = {
        s.Add: m.Add,
        s.Mul: m.Mul,
        s.Pow: m.Pow,
        s.sin: m.sin,
        s.cos: m.cos,
        s.log: m.log,
        s.atan: m.atan,
        s.exp: m.exp,
    }

    @lru_cache(maxsize=256)
    def convert(t):
        if t.is_Rational:
            return m.Rational(int(t.p), int(t.q))
        if t == s.pi:
            return m.pi
        if t == s.E:
            return m.E
        if t.func is LogAbs:
            return m.log(m.Abs(convert(t.args[0])), evaluate=False)
        if t.func not in constructors:
            raise Refuse("checker: zero-equivalence input unsupported")
        return constructors[t.func](*(convert(v) for v in t.args), evaluate=False)

    return convert(e).equals(m.S.Zero) is True


@dataclass(frozen=True)
class Verdict:
    level: str
    reason: str


@lru_cache(maxsize=384)
def derivative_form(candidate, variable):
    # The candidate's domain was checked before this call. Keep the derivative
    # obligations separate: cached cancellation is not a domain certificate.
    d = s.diff(candidate, variable)
    return d, expression_domain(d, variable)


def check(f, variable, candidate, domain):
    try:
        if candidate.free_symbols - (f.free_symbols | {variable}):
            return Verdict("refused", "parameter: new free symbol")
        if not covers(expression_domain(candidate, variable), domain):
            return Verdict("refused", "branch/domain: candidate narrows original chart")
        derivative, derivative_domain = derivative_form(candidate, variable)
        if not covers(derivative_domain, domain):
            return Verdict(
                "refused", "branch/domain: derivative introduces an obligation"
            )
        symbols = f.free_symbols | {variable}
        p, analytic, roots = normal_form(derivative - f, frozenset(symbols))
        if p == 0:
            return Verdict(
                "proved",
                "radical quotient normal form"
                if roots
                else "exact rational/atom normal form",
            )
        # Only a finite, exhaustive coefficient check can give checked. A ball
        # overlapping zero is not sufficient, even with an equals() heuristic.
        reverse = {
            dummy: expr for expr, dummy in analytic.items() if not expr.free_symbols
        }
        if not reverse:
            return Verdict("refused", "checker: nonzero or undecided residual")
        gens = sorted(p.free_symbols - reverse.keys(), key=s.default_sort_key)
        coeffs = s.Poly(p, *gens).coeffs() if gens else [p]
        for coefficient in coeffs:
            coefficient = coefficient.xreplace(reverse)
            if coefficient.free_symbols or not existing_zero_equivalence(coefficient):
                return Verdict(
                    "refused", "checker: coefficient zero equivalence not established"
                )
            if not any(
                (v := arb_value(coefficient, bits)).is_exact() and v.is_zero()
                for bits in (80, 160, 320)
            ):
                return Verdict(
                    "refused", "checker: Arb did not certify exact zero coefficient"
                )
        return Verdict(
            "checked", "zero equivalence plus exhaustive exact Arb coefficient balls"
        )
    except Refuse as err:
        return Verdict("refused", str(err))


def legacy_produce(f, x):
    """Bounded independent candidate producer: polynomial, Laurent or one affine chart."""
    # Expand a polynomial once and integrate coefficients instead of invoking
    # general heuristics or repeating a CSE-heavy Rubi rule load.
    if f.is_polynomial(x):
        if s.count_ops(f) > 100:
            raise Refuse("function-class: polynomial producer budget")
        poly = s.Poly(f, x)
        if not poly.is_zero and poly.degree() >= 128:
            raise Refuse("function-class: polynomial degree budget")
        return poly.integrate().as_expr()
    terms = s.Add.make_args(f)
    out = []
    for term in terms:
        coefficient, body = term.as_independent(x, as_Add=False)
        base, exponent = body.as_base_exp()
        if exponent.is_Rational and base.is_polynomial(x):
            affine = s.Poly(base, x)
            if affine.degree() == 1:
                a = affine.nth(1)
                out.append(
                    coefficient
                    / a
                    * (
                        LogAbs(base)
                        if exponent == -1
                        else base ** (exponent + 1) / (exponent + 1)
                    )
                )
                continue
        # Rational products with x-only (possibly symbolic) polynomial numerators.
        numerator, denominator = s.fraction(term)
        if numerator.is_polynomial(x) and denominator.is_polynomial(x):
            d = s.Poly(denominator, x)
            if len(d.terms()) == 1 and d.LC() == 1:
                for (power,), k in s.Poly(numerator, x).terms():
                    n = power - d.degree()
                    out.append(k * (LogAbs(x) if n == -1 else x ** (n + 1) / (n + 1)))
                continue
        raise Refuse("function-class: no bounded producer for this form")
    return s.Add(*out)


def rational_power_product(term, x):
    """One power substitution or a bounded polynomial times radical ansatz.

    For a product H of rational powers, search coefficients of P such that
    (P H)'/H = P' + P sum(e_i b_i'/b_i). The final independent checker is
    mandatory: formal rational solving may introduce parameter poles.
    """
    from sympy.polys.rings import ring
    from sympy.polys.solvers import solve_lin_sys

    factors = s.Mul.make_args(term)
    powers = []
    rest = []
    for factor in factors:
        base, exp = factor.as_base_exp()
        if x in base.free_symbols and exp.is_Rational and exp.q != 1:
            powers.append((base, exp))
        else:
            rest.append(factor)
    if not 1 <= len(powers) <= 4:
        raise Refuse("function-class: radical factor budget")
    prefactor = s.Mul(*rest)
    if len(powers) == 1:
        base, exp = powers[0]
        g = s.diff(base, x)
        if g != 0 and s.cancel(prefactor / g).is_polynomial(x):
            scaled = s.cancel(prefactor / g)
            if x not in scaled.free_symbols:
                return scaled * base ** (exp + 1) / (exp + 1)
            if base.is_polynomial(x) and s.degree(base, x) == 1:
                u = s.Dummy("u", real=True)
                q = s.Poly(scaled.subs(x, (u - base.subs(x, 0)) / g), u)
                if q.degree() < 12:
                    return s.Add(
                        *(
                            c * base ** (k + exp + 1) / (k + exp + 1)
                            for (k,), c in q.terms()
                        )
                    )
    parameters = sorted(term.free_symbols - {x}, key=s.default_sort_key)
    if len(parameters) > 3 or any(not base.is_polynomial(x) for base, _ in powers):
        raise Refuse("function-class: radical coefficient field or base budget")
    # Allow a known rational denominator, but never invent an unconstrained
    # divisor in the domain. The independent checker enforces this below.
    num, den = s.cancel(prefactor).as_numer_denom()
    if not (num.is_polynomial(x) and den.is_polynomial(x)):
        raise Refuse("function-class: radical prefactor is not rational")
    bases = [base for base, _ in powers]
    degrees = [s.degree(b, x) for b in bases]
    n = s.degree(num, x) + 1
    if not (0 <= n <= 9 and s.degree(den, x) <= 8 and sum(degrees) <= 8):
        raise Refuse("function-class: radical linear system budget")
    product = s.Mul(*bases)
    drift = s.Add(
        *(
            exp * s.diff(base, x) * s.Mul(*(bases[:i] + bases[i + 1 :]))
            for i, (base, exp) in enumerate(powers)
        )
    )
    coeffs = s.symbols(f"p:{n + 1}", cls=s.Dummy)
    p = s.Add(*(v * x**i for i, v in enumerate(coeffs)))
    residual = s.Poly(
        den * product * s.diff(p, x)
        + (den * drift - product * s.diff(den, x)) * p
        - num * den * product,
        x,
    )
    field = s.QQ.frac_field(*parameters) if parameters else s.QQ
    try:
        system = ring(coeffs, field)[0]
        solution = solve_lin_sys(
            [system.from_expr(v) for v in residual.all_coeffs()], system, _raw=False
        )
    except (s.PolynomialError, ValueError, TypeError):
        solution = None
    if solution is None:
        raise Refuse("function-class: no radical derivative ansatz solution")
    p = p.xreplace(solution).xreplace(dict.fromkeys(coeffs, s.S.Zero))
    return p / den * s.Mul(*(base**exp for base, exp in powers))


def rational_product(f, x):
    """Bounded Hermite/partial fractions with no assumed parameter inverses."""
    params = sorted(f.free_symbols - {x}, key=s.default_sort_key)
    if len(params) > 3 or not f.is_rational_function(x):
        raise Refuse("function-class: rational coefficient field not supported")
    from sympy.integrals.rationaltools import ratint

    num, den = s.cancel(f).as_numer_denom()
    try:
        field = s.QQ.frac_field(*params) if params else s.QQ
        p, q = (s.Poly(part, x, domain=field) for part in (num, den))
    except (s.PolynomialError, s.polys.polyerrors.CoercionFailed) as err:
        raise Refuse("function-class: rational polynomial grammar") from err
    if p.degree() > 12 or q.degree() > 10:
        raise Refuse("function-class: rational degree budget")
    if params:
        # Generic partial fractions may divide by a slope or resultant. The
        # caller checks every resulting divisor on the original domain;
        # there is no "parameters are generic" admission mode.
        if (
            p.degree() > 8
            or q.degree() > 6
            or any(factor.degree() > 1 for factor, _ in q.factor_list()[1])
        ):
            raise Refuse("function-class: symbolic rational pole budget")
        try:
            decomposed = s.apart(p.as_expr() / q.as_expr(), x)
        except (s.PolynomialError, NotImplementedError) as err:
            raise Refuse("function-class: symbolic partial fractions refused") from err
        out = []
        for term in s.Add.make_args(decomposed):
            top, bottom = s.fraction(term)
            denominator = s.Poly(bottom, x, domain=field)
            scale, factors = denominator.factor_list()
            if not factors:
                out.append(s.Poly(top / scale, x).integrate().as_expr())
            elif len(factors) == 1 and x not in top.free_symbols:
                base, order = factors[0]
                b = base.as_expr()
                slope = base.LC()
                out.append(
                    top
                    / (scale * slope)
                    * (LogAbs(b) if order == 1 else b ** (1 - order) / (1 - order))
                )
            else:
                raise Refuse("function-class: unexpected partial fraction carrier")
        return s.Add(*out)
    if any(
        v.p.bit_length() > 64 or v.q.bit_length() > 64
        for v in p.all_coeffs() + q.all_coeffs()
    ):
        raise Refuse("function-class: rational coefficient budget")
    if any(factor.degree() > 2 for factor, _ in q.factor_list()[1]):
        raise Refuse("function-class: rational pole degree budget")
    result = ratint(p.as_expr() / q.as_expr(), x, real=True)
    # This proposal is differentiated on the original chart, not the
    # principal complex log branch of ratint. Zeros are still obligations.
    return result.replace(s.log, LogAbs)


def produce(f, x):
    try:
        return legacy_produce(f, x)
    except Refuse as err:
        if str(err) != "function-class: no bounded producer for this form":
            raise
    if s.count_ops(f) > 80:
        raise Refuse("function-class: product prefilter budget")
    if f.is_rational_function(x):
        return rational_product(f, x)
    terms = s.Add.make_args(f)
    if len(terms) > 8:
        raise Refuse("function-class: algebraic term budget")
    out = []
    for term in terms:
        try:
            out.append(legacy_produce(term, x))
        except Refuse as err:
            if str(err) != "function-class: no bounded producer for this form":
                raise
            out.append(rational_power_product(term, x))
    return s.Add(*out)
