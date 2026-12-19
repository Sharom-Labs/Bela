"""SymPy's ``sympy.solvers.diophantine.diophantine``: Diophantine equations.

The classification, the solvers and the number-theoretic helpers are Rust
(``bela_solvers::diophantine``); this module binds them to SymPy's
names, classes and return shapes.
"""

import sys as _native_sys
from collections import defaultdict

import sympy_bela._sympy_bela as _native_r
import sympy_bela._sympy_bela as _r

_sv1_integer = _r._native_function("slim_sv1_diophantine_integer")
_sv1_tuple = _r._native_function("slim_sv1_diophantine_tuple")
_sv1_set = _r._native_function("slim_sv1_diophantine_set")
_sv1_dn = _r._native_function("slim_sv1_diophantine_dn")
_sv1_is_quad = _r._native_function("slim_sv1_diophantine_is_quad")
from sympy_bela.core import Integer, S, Tuple, ordered, symbols, sympify
from sympy_bela.core.sympify import _sympify
from sympy_bela.utilities.iterables import iterable
from sympy_bela.utilities.misc import as_int

__all__ = ["classify_diop", "diophantine"]


# the default parameters (SymPy's argument defaults)
_T = symbols("t", integer=True)
_M = symbols("m", integer=True)


def _is_sequence(i):
    return hasattr(i, "__getitem__") and iterable(i)


def _ints(t):
    return tuple(Integer(i) for i in t)


def _coeffs(pairs, as_dict=True):
    d = {k: Integer(v) for k, v in pairs}
    if as_dict:
        return d
    dd = defaultdict(int)
    dd.update(d)
    return dd


def _tuple(t):
    """A solution tuple as SymPy returns it: a ``Tuple``, or a plain tuple
    with ``None``."""
    if t is None:
        return None
    return tuple(t) if any(i is None for i in t) else Tuple(*t)


class DiophantineSolutionSet(set):
    """A set of solutions of a Diophantine equation in ``symbols``, with
    the free ``parameters`` they use."""

    def __init__(self, symbols_seq, parameters):
        super().__init__()
        if not _is_sequence(symbols_seq):
            raise ValueError("Symbols must be given as a sequence.")
        if not _is_sequence(parameters):
            raise ValueError("Parameters must be given as a sequence.")
        self.symbols = tuple(symbols_seq)
        self.parameters = tuple(parameters)

    def add(self, solution):
        if len(solution) != len(self.symbols):
            raise ValueError(
                f"Solution should have a length of {len(self.symbols)}, not {len(solution)}"
            )
        super().add(Tuple(*_r._diop_canonical([sympify(i) for i in solution])))

    def update(self, *solutions):
        for solution in solutions:
            self.add(solution)

    def dict_iterator(self):
        for solution in ordered(self):
            yield dict(zip(self.symbols, solution))

    def subs(self, *args, **kwargs):
        result = DiophantineSolutionSet(self.symbols, self.parameters)
        for solution in self:
            result.add(solution.subs(*args, **kwargs))
        return result

    def __call__(self, *args):
        if len(args) > len(self.parameters):
            raise ValueError(
                f"Evaluation should have at most {len(self.parameters)} values, not {len(args)}"
            )
        rep = {p: v for p, v in zip(self.parameters, args) if v is not None}
        return self.subs(rep)


def _solution_set(syms, params, sols):
    result = DiophantineSolutionSet(syms, params)
    for s in sols:
        set.add(result, Tuple(*s))
    return result


class DiophantineEquationType:
    """An equation of a Diophantine type: its expanded form, free symbols,
    coefficients and degree."""

    name = None

    def __init__(self, equation, free_symbols=None):
        info = _r._diop_eq_info(_sympify(equation), free_symbols)
        self.equation, fs, coeff, degree = info[:4]
        self.homogeneous, self.homogeneous_order, self.dimension = info[4:]
        self.free_symbols = list(fs) if free_symbols is None else free_symbols
        self.coeff = _coeffs(coeff, as_dict=False)
        self.total_degree = S.NegativeInfinity if degree is None else degree
        self._parameters = None

    def matches(self):
        if self.name is None:
            return False
        return _r._diop_matches(self.name, self.equation, self.free_symbols)

    @property
    def n_parameters(self):
        return len(
            _r._diop_default_parameters(self.name, self.equation, self.free_symbols)
        )

    @property
    def parameters(self):
        if self._parameters is None:
            self._parameters = tuple(
                _r._diop_default_parameters(self.name, self.equation, self.free_symbols)
            )
        return self._parameters

    def solve(self, parameters=None, limit=None):
        if self.name is None:
            raise NotImplementedError("No solver has been written for None.")
        syms, params, sols = _r._diop_type_solve(
            self.name, self.equation, self.free_symbols, parameters, limit
        )
        self._parameters = parameters
        return _solution_set(syms, params, sols)


def _diop_class(cls_name, name):
    return type(
        cls_name, (DiophantineEquationType,), {"name": name, "__module__": __name__}
    )


Univariate = _diop_class("Univariate", "univariate")
Linear = _diop_class("Linear", "linear")
BinaryQuadratic = _diop_class("BinaryQuadratic", "binary_quadratic")
InhomogeneousTernaryQuadratic = _diop_class(
    "InhomogeneousTernaryQuadratic", "inhomogeneous_ternary_quadratic"
)
HomogeneousTernaryQuadraticNormal = _diop_class(
    "HomogeneousTernaryQuadraticNormal", "homogeneous_ternary_quadratic_normal"
)
HomogeneousTernaryQuadratic = _diop_class(
    "HomogeneousTernaryQuadratic", "homogeneous_ternary_quadratic"
)
InhomogeneousGeneralQuadratic = _diop_class(
    "InhomogeneousGeneralQuadratic", "inhomogeneous_general_quadratic"
)
HomogeneousGeneralQuadratic = _diop_class(
    "HomogeneousGeneralQuadratic", "homogeneous_general_quadratic"
)
GeneralSumOfSquares = _diop_class("GeneralSumOfSquares", "general_sum_of_squares")
GeneralPythagorean = _diop_class("GeneralPythagorean", "general_pythagorean")
CubicThue = _diop_class("CubicThue", "cubic_thue")
GeneralSumOfEvenPowers = _diop_class(
    "GeneralSumOfEvenPowers", "general_sum_of_even_powers"
)

all_diop_classes = [
    Linear,
    Univariate,
    BinaryQuadratic,
    InhomogeneousTernaryQuadratic,
    HomogeneousTernaryQuadraticNormal,
    HomogeneousTernaryQuadratic,
    InhomogeneousGeneralQuadratic,
    HomogeneousGeneralQuadratic,
    GeneralSumOfSquares,
    GeneralPythagorean,
    CubicThue,
    GeneralSumOfEvenPowers,
]

diop_known = {diop_class.name for diop_class in all_diop_classes}


def _remove_gcd(*x):
    return tuple(_r._diop_remove_gcd(list(x)))


def _rational_pq(a, b):
    return _sv1_integer("rational_pq", as_int(a), as_int(b))


def _nint_or_floor(p, q):
    return _sv1_integer("nint_or_floor", p, q)


def _odd(i):
    return i % 2 != 0


def _even(i):
    return i % 2 == 0


def merge_solution(var, var_t, solution):
    """The solution of a factor in the variables of the whole equation."""
    r = _r._diop_merge_solution(list(var), list(var_t), list(solution))
    return () if r is None else tuple(r)


def diop_linear(eq, param=_T):
    """A parametric solution of the linear Diophantine equation ``eq``."""
    return _tuple(_sv1_tuple("linear", _sympify(eq), param))


def base_solution_linear(c, a, b, t=None):
    """``(x, y)`` with ``a*x + b*y == c`` (in the parameter ``t``)."""
    return _r._diop_base_solution_linear(as_int(c), as_int(a), as_int(b), t)


def diop_univariate(eq):
    """The integer solutions of the univariate equation ``eq``."""
    r = _sv1_set("univariate", _sympify(eq))
    if r is not None:
        return {(int(i[0]),) for i in r}


def divisible(a, b):
    """Whether ``b`` divides ``a`` (``not a % b``)."""
    try:
        a, b = as_int(a), as_int(b)
    except ValueError:
        return not a % b
    return _sv1_integer("divisible", a, b)


def diop_quadratic(eq, param=_T):
    """The solutions of the binary quadratic Diophantine equation ``eq``."""
    r = _sv1_set("quadratic", _sympify(eq), param)
    if r is not None:
        return {Tuple(*i) for i in r}


def is_solution_quad(var, coeff, u, v):
    """Whether ``(u, v)`` solves the binary quadratic with coefficients
    ``coeff``."""
    pairs = [(sympify(k), as_int(c)) for k, c in coeff.items()]
    return _sv1_is_quad(list(var), pairs, sympify(u), sympify(v))


def diop_DN(D, N, t=_T):
    """The fundamental solutions of ``x**2 - D*y**2 = N``."""
    return [tuple(s) for s in _sv1_dn(as_int(D), as_int(N), t, False)]


def diop_bf_DN(D, N, t=_T):
    """The fundamental solutions of ``x**2 - D*y**2 = N`` by brute force."""
    return [tuple(s) for s in _sv1_dn(as_int(D), as_int(N), t, True)]


def cornacchia(a, b, m):
    """The solutions of ``a*x**2 + b*y**2 = m`` with ``x >= y``."""
    return _sv1_integer("cornacchia", as_int(a), as_int(b), as_int(m))


def PQa(P_0, Q_0, D):
    """The continued fraction quantities of ``(P_0 + sqrt(D))/Q_0``."""
    return _r._PQa(as_int(P_0), as_int(Q_0), as_int(D))


def equivalent(u, v, r, s, D, N):
    """Whether ``(u, v)`` and ``(r, s)`` are in the same class of
    solutions of ``x**2 - D*y**2 = N``."""
    return _sv1_integer("equivalent", u, v, r, s, D, N)


def length(P, Q, D):
    """The length of the continued fraction of ``(P + sqrt(D))/Q``."""
    return _sv1_integer("length", as_int(P), as_int(Q), as_int(D))


def transformation_to_DN(eq):
    """The matrices ``A``, ``B`` taking ``eq`` to a Pell equation."""
    r = _r._diop_transformation_to_dn(_sympify(eq))
    if r is not None:
        from sympy_bela.matrices import Matrix

        return Matrix(2, 2, r[0]), Matrix(2, 1, r[1])


def find_DN(eq):
    """``(D, N)`` of the Pell equation the binary quadratic ``eq``
    transforms into."""
    return _r._diop_find_dn(_sympify(eq))


def check_param(x, y, a, params):
    """The integer solutions in ``params`` of ``x``, ``y`` with ``a``
    dividing their denominators."""
    syms, ps, sols = _r._diop_check_param(sympify(x), sympify(y), as_int(a), params)
    return _solution_set(syms, ps, sols)


def diop_ternary_quadratic(eq, parameterize=False):
    """A solution of the homogeneous ternary quadratic ``eq``."""
    op = "ternary_param" if parameterize else "ternary"
    r = _sv1_tuple(op, _sympify(eq))
    return None if r is None else tuple(r)


def transformation_to_normal(eq):
    """The matrix removing the cross terms of the ternary quadratic
    ``eq``."""
    r = _r._diop_transformation_to_normal(_sympify(eq))
    if r is not None:
        from sympy_bela.matrices import Matrix

        return Matrix(3, 3, r)


def parametrize_ternary_quadratic(eq):
    """The parametric solution of the ternary quadratic ``eq``."""
    r = _sv1_tuple("parametrize", _sympify(eq))
    return None if r is None else tuple(r)


def diop_ternary_quadratic_normal(eq, parameterize=False):
    """A solution of ``a*x**2 + b*y**2 + c*z**2 = 0``."""
    op = "normal_param" if parameterize else "normal"
    r = _sv1_tuple(op, _sympify(eq))
    return None if r is None else tuple(r)


def _diop_ternary_quadratic_normal(var, coeff):
    pairs = [(sympify(k), as_int(c)) for k, c in coeff.items()]
    return {Tuple(*s) for s in _r._diop_ternary_normal(list(var), pairs)}


def sqf_normal(a, b, c, steps=False):
    """The square-free normal form of ``a*x**2 + b*y**2 + c*z**2``."""
    sq, sqf, abc = _sv1_integer("sqf_normal", as_int(a), as_int(b), as_int(c))
    if steps:
        return _ints(sq), _ints(sqf), _ints(abc)
    return _ints(abc)


def square_factor(a):
    """The largest ``b`` with ``b**2`` dividing ``a``."""
    if isinstance(a, dict):
        return Integer(
            _r._diop_square_factor_of([(int(p), int(e)) for p, e in a.items()])
        )
    return Integer(_sv1_integer("square_factor", as_int(a)))


def reconstruct(A, B, z):
    """``z`` times the primes dividing ``gcd(A, B)``."""
    return _sv1_integer("reconstruct", as_int(A), as_int(B), as_int(z))


def ldescent(A, B):
    """``(w, x, y)`` with ``w**2 = A*x**2 + B*y**2``, or None."""
    return _sv1_integer("ldescent", as_int(A), as_int(B))


def descent(A, B):
    """``(x, y, z)`` with ``x**2 = A*y**2 + B*z**2`` by Lagrange's descent."""
    return _sv1_integer("descent", as_int(A), as_int(B))


def gaussian_reduce(w, a, b):
    """A small ``(x, z)`` with ``x = w*z (mod b)``."""
    return _sv1_integer("gaussian_reduce", as_int(w), as_int(a), as_int(b))


def holzer(x, y, z, a, b, c):
    """A Holzer-reduced solution of ``a*x**2 + b*y**2 = c*z**2``."""
    return _sv1_integer("holzer", *(as_int(i) for i in (x, y, z, a, b, c)))


def diop_general_pythagorean(eq, param=_M):
    """The parametric solution of a general Pythagorean equation."""
    r = _sv1_tuple("pythagorean", _sympify(eq), param)
    return None if r is None else Tuple(*r)


def diop_general_sum_of_squares(eq, limit=1):
    """Up to ``limit`` solutions of ``x_1**2 + ... + x_n**2 = k``."""
    r = _sv1_set("squares", _sympify(eq), None, limit)
    if r is not None:
        return {Tuple(*s) for s in r}


def diop_general_sum_of_even_powers(eq, limit=1):
    """Up to ``limit`` solutions of ``x_1**e + ... + x_n**e = k``."""
    r = _sv1_set("even_powers", _sympify(eq), None, limit)
    if r is not None:
        return {Tuple(*s) for s in r}


def partition(n, k=None, zeros=False):
    """The partitions of ``n`` (into ``k`` parts, padded with zeros with
    ``zeros``)."""
    if k is None:
        yield from _sv1_integer("partition", as_int(n))
    else:
        yield from _sv1_integer("partition", as_int(n), as_int(k), int(bool(zeros)))


def prime_as_sum_of_two_squares(p):
    """``(a, b)`` with ``a**2 + b**2 == p`` for a prime ``p = 1 (mod 4)``."""
    return _sv1_integer("prime_as_sum_of_two_squares", as_int(p))


def sum_of_three_squares(n):
    """Sorted ``(a, b, c)`` with ``a**2 + b**2 + c**2 == n``, or None."""
    return _sv1_integer("sum_of_three_squares", as_int(n))


def sum_of_four_squares(n):
    """Sorted ``(a, b, c, d)`` with ``a**2 + b**2 + c**2 + d**2 == n``."""
    return _sv1_integer("sum_of_four_squares", as_int(n))


def power_representation(n, p, k, zeros=False):
    """The ``k``-tuples of nonnegative integers whose ``p``-th powers sum
    to ``n``."""
    n, p, k = (as_int(i) for i in (n, p, k))
    for t in _r._PowerRepresentation(n, p, k, bool(zeros)):
        yield tuple(t)


sum_of_powers = power_representation


def sum_of_squares(n, k, zeros=False):
    """The ``k``-tuples of nonnegative integers whose squares sum to
    ``n``."""
    yield from power_representation(n, 2, k, zeros)


def _can_do_sum_of_squares(n, k):
    return _sv1_integer("can_do_sum_of_squares", n, k)


diophantine = _native_r._native_function("diophantine", _native_sys.modules[__name__])
diop_solve = _native_r._native_function("diop_solve", _native_sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

classify_diop = _r._native_function("classify_diop", _sys.modules[__name__])
