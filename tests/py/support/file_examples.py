"""Values for the tests of `to_bytes` and `from_bytes`: at least one object of
every class that files can hold, many of them held or with unusual details.

Any process that imports this makes the same values, but for the dummies.
"""

import re
from pathlib import Path

import sympy_bela.sympy as s
from sympy_bela.sympy import FiniteSet, Function, Integer, Interval, Lambda, S, Symbol, Tuple
from sympy_bela.sympy.core.function import AppliedUndef, UndefinedFunction
from sympy_bela.sympy.core.symbol import Str
from sympy_bela.sympy.functions.combinatorial.numbers import udivisor_sigma
from sympy_bela.sympy.functions.special.bessel import marcumq
from sympy_bela.sympy.integrals.risch import NonElementaryIntegral
from sympy_bela.sympy.logic.boolalg import Xnor
from sympy_bela.sympy.matrices import expressions as me
from sympy_bela.sympy.matrices.expressions import special as special_matrices
from sympy_bela.sympy.polys.domains import ZZ
from sympy_bela.sympy.polys.orderings import grlex

ROOT = Path(__file__).resolve().parents[3]
ROWS = {}
for line in (ROOT / "crates/bela-serialization/src/catalogue.txt").read_text().splitlines():
    if row := re.fullmatch(r"(\w+) \d+ [\d.]+ :(.*)", line):
        ROWS[row[1]] = [shape.split() for shape in row[2].split("|")]

x, y, z, w = s.symbols("x y z w")
p = Symbol("p", positive=True, integer=True)
k = Symbol("k", integer=True)
n, m = s.symbols("n m", commutative=False)
f, g = Function("f"), Function("g")
d = s.Dummy("t")
A, B = s.MatrixSymbol("A", 3, 3), s.MatrixSymbol("B", 3, 3)
M = s.Matrix([[1, x], [x, 2]])
SHARED = [1]


def functions():
    """Each function of symbols, held, with each number of arguments."""
    for name, shapes in ROWS.items():
        cls = {"marcumq": marcumq, "udivisor_sigma": udivisor_sigma}.get(name) or getattr(s, name, None)
        if not isinstance(cls, type) or not issubclass(cls, (Function, s.Max, s.Min)):
            continue
        for shape in shapes:
            if any(":" in argument for argument in shape):
                continue
            if any("*" in argument for argument in shape):
                shape = "abc"
            yield f"{name} of {len(shape)}", cls(*s.symbols("x y z a b c")[: len(shape)], evaluate=False)


EXAMPLES = {
    **dict(functions()),
    # Numbers and symbols
    "zero": S.Zero,
    "negative big": -(S(7) ** 300),
    "rational": s.Rational(-22, 7),
    "Float 50": s.Float("0.1", 50),
    "Float 0": s.Float(0),
    "Float -2.5": s.Float(-2.5),
    "false facts": Symbol("q", real=False, zero=False),
    "own fact": Symbol("i", below_fermi=True, real=True),
    "equal symbols": Tuple(Symbol("p", complex=True), Symbol("p", complex=True, finite=True)),
    "names": Tuple(Symbol("α\u0301 \x00"), Symbol(""), s.Dummy("a", dummy_index=-3)),
    "wild": s.Wild("w", exclude=[y, x, x]),
    "wild functions": Tuple(s.WildFunction("F"), s.WildFunction("F", nargs=(2, 1))),
    "constants": Tuple(
        s.pi, s.E, s.I, s.EulerGamma, s.Catalan, s.GoldenRatio, S.TribonacciConstant,
        s.oo, -s.oo, s.zoo, s.nan, s.true, s.false,
    ),
    # Held and not
    "sum": x + y + 3 * z**2,
    "held sum": s.Add(y, x, 1, 1, evaluate=False),
    "held sum in the standard order": s.Add(x, y, evaluate=False),
    "held product": s.Mul(3, x, 2, evaluate=False),
    "held power": s.Pow(2, 3, evaluate=False),
    "held functions": Tuple(s.sin(0, evaluate=False), s.exp(s.log(2), evaluate=False)),
    "noncommutative": n * x * m * n + s.Mul(m, x, n, evaluate=False),
    "of noncommutative": Tuple(s.transpose(n), s.adjoint(n)),
    # Functions
    "f(x, y)": f(x, y) + f(0),
    "f with facts": Function("g", real=True)(x),
    "f with nargs": Function("g", nargs=(3, 1))(x),
    "bell": s.bell(5, 3, (x, y, z), evaluate=False),
    "delta in a range": s.KroneckerDelta(x, y, (1, 3)),
    "hyper": s.hyper((1, x), (3,), y),
    "meijerg": s.meijerg(((1, 2), (3,)), ((4,), ()), x),
    "lambdas": Tuple(Lambda((x, y), x * y), Lambda(((x, y), z), x + y + z), S.IdentityFunction),
    "piecewise": s.Piecewise((x, x > 0), (s.nan, True)),
    "unevaluated": s.UnevaluatedExpr(x) * 2,
    # Calculus
    "derivative": f(x, y).diff(x, 2, y),
    "derivative at a point": s.Subs(f(x), x, 0),
    "derivative of a composition": f(g(x)).diff(x, 3),
    "integrals": Tuple(
        s.Integral(s.exp(-(x**2)), (x, -s.oo, s.oo)),
        s.Integral(x * y, (x, 0, y), (y, 0, 1)),
        s.Integral(f(x), x),
        s.Integral(f(x), (x, y)),
        NonElementaryIntegral(x**x, x),
    ),
    "sums": Tuple(s.Sum(1 / k**2, (k, 1, s.oo)), s.Product(k, (k, 1, x))),
    "limits": Tuple(s.Limit(s.sin(x) / x, x, 0), s.Limit(f(x), x, 1, "+-"), s.Limit(f(x), x, 1, "-")),
    "order": s.series(s.exp(x), x, 0, 4),
    "bounds": s.AccumBounds(-1, 1),
    "roots": Tuple(s.rootof(x**5 - x + 1, 0), s.RootSum(x**3 + x + 1, Lambda(x, s.log(x)))),
    # Logic and sets
    "relations": Tuple(
        s.Eq(1, 1, evaluate=False), s.Ne(x, y), x < y, x <= y, s.Gt(x, y), s.Ge(x, y)
    ),
    "logic": s.And(x > 0, s.Or(y < 1, s.Not(x > z)), s.Xor(x, y)),
    "held logic": Tuple(
        s.Nand(x, y, evaluate=False), s.Nor(x, y, evaluate=False), Xnor(x, y, evaluate=False),
        s.Equivalent(x, y), s.Implies(x, y), s.Not(x), s.ITE(x > 0, y > 0, s.true), s.Contains(x, S.Reals),
    ),
    "set names": Tuple(
        S.Reals, S.Integers, S.EmptySet, S.UniversalSet, S.Naturals, S.Naturals0, S.Rationals, S.Complexes
    ),
    "sets": Tuple(
        s.Union(Interval(0, 1, True, False), FiniteSet(5, x)),
        s.Intersection(Interval(0, x), FiniteSet(y), evaluate=False),
        s.Complement(S.Reals, FiniteSet(x)),
        s.SymmetricDifference(Interval(0, x), Interval(y, 2), evaluate=False),
        s.ProductSet(Interval(0, 1), Interval(0, 2)),
        s.DisjointUnion(Interval(0, 1), Interval(0, 1)),
        s.PowerSet(FiniteSet(x)),
        s.Range(0, 10, 2),
        s.ImageSet(Lambda(k, 2 * k), S.Integers),
        s.ConditionSet(x, x**2 > 2, S.Reals),
        s.ComplexRegion(Interval(0, 1) * Interval(0, 2)),
        s.ComplexRegion(Interval(0, 1) * Interval(0, 2 * s.pi), polar=True),
    ),
    # Matrices
    "immutable matrices": Tuple(
        s.ImmutableMatrix([[1, x], [0, 2]]), s.ImmutableSparseMatrix(3, 3, {(0, 2): x, (2, 1): 5})
    ),
    "matrix expressions": Tuple(
        A * A.T + B,
        A.I,
        A**x,
        A[0, 1],
        A[0:2, 1:3],
        s.Identity(3),
        s.ZeroMatrix(2, x),
        s.OneMatrix(2, x),
        special_matrices.GenericIdentity(),
        special_matrices.GenericZeroMatrix(),
        special_matrices.MatrixUnit(3, 3, 0, 1),
        s.BlockMatrix([[A, B]]),
        s.BlockDiagMatrix(A, B),
        s.Trace(A),
        s.Determinant(A),
        me.Permanent(A),
        s.Adjoint(A),
        s.HadamardProduct(A, B),
        s.HadamardPower(A, 2),
        s.KroneckerProduct(A, B),
        me.DiagMatrix(s.MatrixSymbol("v", 3, 1)),
        s.DiagonalMatrix(A),
        s.DiagonalOf(A),
        s.DotProduct(s.Matrix([1, 2]), s.Matrix([x, 3])),
        s.FunctionMatrix(2, 2, Lambda((x, y), x + y)),
        A.applyfunc(Lambda(x, s.sin(x))),
        s.matrices.MatrixSet(2, 2, S.Reals),
    ),
    "mutable matrices": [
        M,
        s.Matrix(0, 3, []),
        s.SparseMatrix(3, 4, {(0, 0): x, (2, 3): p}),
        s.SparseMatrix([[0.0, 1]]),
        s.SparseMatrix(2, 0, {}),
    ],
    # Polynomials
    "polynomials": (
        s.Poly(3 * x**2 - x + 7, x),
        s.Poly(x**2 / 3 + 1, x),
        s.Poly(x**2 * y + y**3 - 2, y, x),
        s.Poly(0, x),
        s.Poly(x**2 + 2 * s.I, x, gaussian=True),
        s.Poly(x / 2 + s.I / 3, x, domain="QQ_I"),
        s.Poly(1.5 * x**2 + 0.1, x),
        s.Poly(s.Float("0.1", 30) * x, x),
        s.Poly(1.5 * x + 2.5 * s.I, x),
        s.Poly(x**2 + 4 * x, x, modulus=5),
        s.Poly(x**2 + 4 * x, x, modulus=5, symmetric=False),
        s.Poly(y * x**2 + z * x + 3, x),
        s.Poly(x * (y**2 + z), x, domain=ZZ.poly_ring(y, z, order=grlex)),
        s.Poly(x**2 / y + 1 / (y + 1), x),
        s.Poly(x * y * w, x, domain=ZZ[y][w]),
        s.Poly(s.sin(x) ** 2 + s.sin(x), s.sin(x)),
        s.Poly(x * s.sin(y) + 1, x),
        s.PurePoly(x**2 + 1, x),
    ),
    # Python
    "numbers apart": [None, 1, True, 1.0, Integer(1), s.Float(1), 0.0, -0.0, False, 0],
    "floats": [float("inf"), 1e-320, 1 + 2j, complex(0.0, -0.0)],
    "strings": ["", "α", x, -(10**40)],
    "shared": {"a": SHARED, "b": (SHARED, M), "c": M, "d": [1]},
    "dict": {y: 1, x: 2, "k": None, (1, x): f},
    "empty": [[], (), {}, set(), frozenset()],
    "in sets": {x, y, 1, "a", (1, 2), frozenset([x, 1])},
}
# Their numbers differ in each process.
DUMMIES = {
    "dummies": d**2 + d + s.Dummy("t"),
    "dummy with facts": s.Dummy("t", integer=True),
    "dummy as a variable": s.Integral(f(d), (d, 0, 1)),
}
t = s.Dummy("t", dummy_index=1)
FIXED_DUMMIES = {
    "dummies": t**2 + t + s.Dummy("t", dummy_index=2),
    "dummy with facts": s.Dummy("t", dummy_index=3, integer=True),
    "dummy as a variable": s.Integral(f(t), (t, 0, 1)),
}


def class_names(data):
    """The names in the class table of a file."""

    def uint():
        nonlocal at
        value = shift = 0
        while True:
            byte = data[at]
            at += 1
            value |= (byte & 127) << shift
            shift += 7
            if byte < 128:
                return value

    at = 16
    for _ in range(3):
        uint()
    names = set()
    for _ in range(uint()):
        length = uint()
        names.add(data[at : at + length].decode())
        at += length
        uint()
        uint()
    return names


def describe(value):
    """The value written out: classes, assumptions as given, and arguments in
    their order, all of which `srepr` can hide. A list, dict, set, or mutable
    matrix that occurs twice is `#1=[...]` first and `#1` after that."""
    count, numbers, shown = {}, {}, set()

    def parts(o):
        if isinstance(o, dict):
            return [part for item in o.items() for part in item]
        return list(o) if isinstance(o, (list, tuple, set, frozenset)) else []

    def look(o):
        if isinstance(o, (list, dict, set, frozenset, s.MatrixBase)):
            count[id(o)] = count.get(id(o), 0) + 1
            if count[id(o)] > 1:
                return
        for part in parts(o):
            look(part)

    def facts(o):
        given = getattr(o, "_assumptions_orig", {})
        return "".join(f", {name}={value}" for name, value in given.items())

    def several(items):
        return ", ".join(map(show, items))

    def function(o):
        # What pickling keeps: the assumptions as given, and nargs.
        import copyreg

        given = dict(copyreg.dispatch_table[type(o)](o)[1][1])
        return f"Function({o.__name__!r}" + "".join(f", {k}={v}" for k, v in given.items()) + ")"

    def show(o):
        if count.get(id(o), 0) < 2 or not isinstance(o, (list, dict, set, frozenset, s.MatrixBase)):
            return content(o)
        number = numbers.setdefault(id(o), len(numbers) + 1)
        if number in shown:
            return f"#{number}"
        shown.add(number)
        return f"#{number}={content(o)}"

    def content(o):
        kind = type(o).__name__
        if type(o) in (type(None), bool, int, float, complex, str):
            return repr(o)
        if type(o) in (list, tuple):
            return f"{kind}({several(o)})"
        if type(o) in (set, frozenset):
            return f"{kind}({', '.join(sorted(map(show, o)))})"
        if type(o) is dict:
            return "dict(" + ", ".join(f"{show(a)}: {show(b)}" for a, b in o.items()) + ")"
        if isinstance(o, (s.Integer, s.Rational)):
            return f"Integer({o.p})" if o.q == 1 else f"Rational({o.p}, {o.q})"
        if isinstance(o, s.Float):
            sign, mantissa, exponent, _ = o._mpf_
            return f"Float({-mantissa if sign else mantissa} * 2**{exponent}, precision={o._prec})"
        if isinstance(o, s.Wild):
            return f"Wild({o.name!r}{facts(o)}, exclude=({several(o.exclude)}))"
        if isinstance(o, s.WildFunction):
            return f"WildFunction({o.name!r}, nargs={o.nargs})"
        if isinstance(o, s.Dummy):
            return f"Dummy({o.name!r}, {o.dummy_index}{facts(o)})"
        if isinstance(o, s.Symbol):
            return f"Symbol({o.name!r}{facts(o)})"
        if isinstance(o, Str):
            return f"Str({o.name!r})"
        if isinstance(o, s.Poly):
            terms = ", ".join(f"{powers}: {show(c)}" for powers, c in o.terms())
            return f"{kind}({several(o.gens)}, domain={o.domain!r}, terms={{{terms}}})"
        if isinstance(o, s.MatrixBase):
            cells = (o[i, j] for i in range(o.rows) for j in range(o.cols))
            return f"{kind}({o.rows}, {o.cols}, [{several(cells)}])"
        if isinstance(o, UndefinedFunction):
            return function(o)
        if isinstance(o, AppliedUndef):
            return f"{function(o.func)}({several(o.args)})"
        return f"{kind}({several(o.args)})"

    look(value)
    return show(value)


if __name__ == "__main__":
    # The files that every later release must read. Written once for each
    # release, to crates/bela-serialization/tests/files/releases/.
    from sympy_bela import to_bytes

    for name, value in (EXAMPLES | FIXED_DUMMIES).items():
        print(name, to_bytes(value).hex(), describe(value), sep="\t")
