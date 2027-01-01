"""Values for the tests of `to_bytes` and `from_bytes`: at least one object of
every class that files can hold, many of them held or with unusual details.

Any process that imports this makes the same values, but for the dummies.
"""

import json
import re
from pathlib import Path

import sympy_bela
import sympy_bela.sympy as s
from sympy_bela.sympy import FiniteSet, Function, Integer, Interval, Lambda, S, Symbol, Tuple
from sympy_bela.sympy.core.symbol import Str
from sympy_bela.sympy.functions.combinatorial.numbers import udivisor_sigma
from sympy_bela.sympy.functions.special.bessel import marcumq
from sympy_bela.sympy.integrals.risch import NonElementaryIntegral
from sympy_bela.sympy.logic.boolalg import Xnor
from sympy_bela.sympy.matrices import expressions as me
from sympy_bela.sympy.matrices.expressions import special as special_matrices
from sympy_bela.sympy.polys.domains import GF, QQ, QQ_I, ZZ, ZZ_I, ComplexField, RealField
from sympy_bela.sympy.polys.orderings import grevlex, grlex

from file_text import LISTED, describe

ROOT = Path(__file__).resolve().parents[3]
ROWS = {}
for line in (ROOT / "crates/bela-serialization/src/catalogue.txt").read_text().splitlines():
    if row := re.fullmatch(r"(\w+) \d+ [\d.]+(?: \w+)? :(.*)", line):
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
EMPTY = []
BIG = s.Integer(2) ** 10800


def functions():
    """Each function of symbols, held, with each number of arguments."""
    for name, shapes in ROWS.items():
        cls = {
            "marcumq": marcumq, "udivisor_sigma": udivisor_sigma, "owens_t": sympy_bela.owens_t,
        }.get(name) or getattr(s, name, None)  # fmt: skip
        if not isinstance(cls, type) or not issubclass(cls, (Function, s.Max, s.Min)):
            continue
        for shape in shapes:
            if any(":" in argument for argument in shape):
                continue
            if any("*" in argument for argument in shape):
                shape = "abc"
            yield f"{name} of {len(shape)}", cls(*s.symbols("x y z a b c")[: len(shape)], evaluate=False)


def nested_subs(n):
    """Each has the variable of the next one in it."""
    e, v = f(x), s.symbols("v:9")
    for i in range(n):
        e = s.Subs(s.Derivative(f(e, v[i]), v[i]), v[i], f(v[i + 1]))
    return e


# The numbering of the roots of a polynomial is part of the format: its
# coefficients, highest first, and each root as SymPy 1.14 numbers and computes
# it. With conjugate pairs, equal real parts, and orders that are not those of
# the real parts.
ROOTS = {}
for line in (ROOT / "crates/bela-serialization/tests/files/roots.txt").read_text().splitlines():
    coefficients, _, real, imaginary = line.split("\t")
    ROOTS.setdefault(coefficients, []).append(complex(float(real), float(imaginary)))


def roots():
    for coefficients, values in ROOTS.items():
        polynomial = s.Poly(json.loads(coefficients), x).as_expr()
        yield f"roots of {coefficients}", Tuple(
            *(s.CRootOf(polynomial, i, radicals=False) for i in range(len(values)))
        )


EXAMPLES = {
    **dict(functions()),
    **dict(roots()),
    # Numbers and symbols
    "zero": S.Zero,
    "negative big": -(S(7) ** 300),
    "rational": s.Rational(-22, 7),
    "Float 50": s.Float("0.1", 50),
    "Float 0": s.Float(0),
    "Float -2.5": s.Float(-2.5),
    "false facts": Symbol("q", real=False, zero=False),
    "every fact true": Tuple(*(Symbol(f"t{i}", **{name: True}) for i, name in enumerate(sorted(LISTED)))),
    "every fact false": Tuple(*(Symbol(f"f{i}", **{name: False}) for i, name in enumerate(sorted(LISTED)))),
    "facts in another order": Tuple(Symbol("a", zero=False, real=True), Symbol("b", real=True, zero=False)),
    "explicitly commutative": Tuple(x, Symbol("x", commutative=True)),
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
    # Close to the most that a `Subs` may evaluate to: no release refuses them.
    "large Subs": Tuple(
        s.Subs((x + y + z) ** 350, x, 0),
        s.Subs(f(x) * x**4000, x, y),
        s.Subs((BIG + 1) * x + (BIG - 1) * y, x, z),
        s.Subs(f(x), x, (BIG + 1) * y + (BIG - 1) * z),
        s.Subs(s.zeta(7 * x + 1), x, y),
        s.Subs(s.besselj(127, x), x, y),
        s.Subs(f(x), x, y * s.gamma(s.Rational(15, 3) / 2)),
        s.Subs(s.sin(x + s.Float(1, precision=4096)), x, y),
        s.Subs(s.Min(*(x + y * a for a in s.symbols("a:60"))), x, y),
    ),
    "Subs of many variables": s.Subs(f(*s.symbols("v:100")), s.symbols("v:100"), [f(i) for i in range(100)]),
    "nested Subs": nested_subs(8),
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
    "repeated roots": Tuple(*(s.CRootOf(x**4 + 2 * x**2 + 1, i, radicals=False) for i in range(4))),
    # Logic and sets
    "relations": Tuple(
        s.Eq(1, 1, evaluate=False), s.Ne(x, y), x < y, x <= y, s.Gt(x, y), s.Ge(x, y)
    ),
    "logic": s.And(x > 0, s.Or(y < 1, s.Not(x > z)), s.Xor(x, y)),
    "held logic": Tuple(
        s.Nand(x, y, evaluate=False), s.Nor(x, y, evaluate=False), Xnor(x, y, evaluate=False),
        s.Equivalent(x, y), s.Implies(x, y), s.Not(x), s.ITE(x > 0, y > 0, s.true), s.Contains(x, S.Reals),
    ),
    "arguments in the standard order": Tuple(
        s.And(y, x), s.Or(y, x), s.Xor(y, x), s.Equivalent(y, x), s.Max(y, x), s.Min(y, x), FiniteSet(y, x, 2, 1),
        s.Union(Interval(3, 4), Interval(0, 1)), s.Intersection(Interval(y, 4), Interval(x, 1)),
        s.KroneckerDelta(y, x), s.Derivative(f(x, y), y, x), s.Order(x + y, (y, 0), (x, 0)), s.hyper((y, x), (w, z), x),
        s.meijerg(((y, x), (w, z)), ((y, x), (w, z)), x),
    ),
    "arguments in another order": Tuple(
        s.And(y, x, evaluate=False), s.Or(y, x, evaluate=False), s.Xor(y, x, evaluate=False),
        s.Equivalent(y, x, evaluate=False), s.KroneckerDelta(y, x, evaluate=False),
        s.Derivative(f(x, y), y, x, evaluate=False), s.Derivative(f(x), x, x, evaluate=False),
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
    "domains": (
        s.Poly(x**2 + 2 * s.I * x - 3, x, domain="ZZ_I"),
        s.Poly(x / 3 + 1, x, domain=RealField(100)),
        s.Poly(x / 3 + 1, x, domain=ComplexField(100)),
        s.Poly(x**2 + x + 1, x, modulus=2),
        s.Poly(3 * x**2 + 2 * x + 1, x, modulus=4),
        s.Poly(3 * x**2 + 2 * x + 1, x, modulus=4, symmetric=False),
    ),
    "polynomial rings": (
        s.Poly(x * (y / 2 + z**2), x, domain=QQ.poly_ring(y, z, order=grevlex)),
        s.Poly(x * (y + s.I), x, domain=ZZ_I[y]),
        s.Poly(x * y / 3 + s.I, x, domain=QQ_I[y]),
        s.Poly(x * y + 4, x, domain=GF(5)[y]),
        s.Poly(x * y + 4, x, domain=GF(5, symmetric=False)[y]),
    ),
    "fraction fields": (
        s.Poly(x * (y + z**2) / (y * z + 2), x, domain=ZZ.frac_field(y, z, order=grlex)),
        s.Poly(x / (1 - 2 * y), x, domain=QQ.frac_field(y)),
        s.Poly(x / (s.I * y + 1), x, domain=ZZ_I.frac_field(y)),
        s.Poly(x / (s.I * y / 2 + 1), x, domain=QQ_I.frac_field(y)),
        s.Poly(x * z / y, x, domain=ZZ.frac_field(y)[z]),
    ),
    # Python
    "numbers apart": [None, 1, True, 1.0, Integer(1), s.Float(1), 0.0, -0.0, False, 0],
    "floats": [float("inf"), 1e-320, 1 + 2j, complex(0.0, -0.0)],
    "strings": ["", "α", x, -(10**40)],
    "shared": {"a": SHARED, "b": (SHARED, M), "c": M, "d": [1]},
    "one empty list in two tuples": ((EMPTY,), (EMPTY, 1)),
    "two empty lists in tuples": (([],), ([],)),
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


if __name__ == "__main__":
    # The files that every later release must read. Written once for each
    # release, to crates/bela-serialization/tests/files/releases/.
    from sympy_bela import to_bytes

    for name, value in (EXAMPLES | FIXED_DUMMIES).items():
        print(name, to_bytes(value).hex(), describe(value), sep="\t")
