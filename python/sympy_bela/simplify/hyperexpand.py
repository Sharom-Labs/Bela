"""SymPy's ``sympy.simplify.hyperexpand``: ``hyperexpand`` and the classes
of its algorithm (``Hyper_Function``, ``G_Function``, ``Formula``, the
formula collections and the operators). The algorithm is in Rust
(``sympy_bela._sympy_bela.simplify.hyperexpand``); these classes hold its data."""

from collections import defaultdict

import sympy_bela._sympy_bela as _native
import sympy_bela._sympy_bela.simplify.hyperexpand as _h

# Binding-only aliases; the shared table owns traversal and record assembly.
for _ca1_name in (
    "_x", "_mod1", "hf_gamma", "hf_suitable", "shift_a", "shift_b",
    "unshift_a", "unshift_b", "meijer_shift", "meijer_unshift",
    "reduce_order_op", "meijer_minus", "meijer_plus", "reduce_order",
    "reduce_order_meijer", "formula_basis", "find_instantiations",
    "formula_collection", "lookup_origin", "meijer_collection",
    "meijer_instantiate", "build_hypergeometric_formula", "try_lerchphi",
    "make_simp", "derivative_step", "closed_form",
):
    setattr(_h, _ca1_name, _native._native_function("slim_ca1_hx_" + _ca1_name, _h))
del _ca1_name
from sympy_bela.core import Tuple, expand, sympify
from sympy_bela.core.function import Function
from sympy_bela.functions.special.hyper import hyper, meijerg
from sympy_bela.matrices import Matrix
from sympy_bela.polys.polytools import Poly

__all__ = [
    "Formula",
    "FormulaCollection",
    "G_Function",
    "Hyper_Function",
    "MeijerFormula",
    "MeijerFormulaCollection",
    "MeijerShiftA",
    "MeijerShiftB",
    "MeijerShiftC",
    "MeijerShiftD",
    "MeijerUnShiftA",
    "MeijerUnShiftB",
    "MeijerUnShiftC",
    "MeijerUnShiftD",
    "MultOperator",
    "Operator",
    "ReduceOrder",
    "ShiftA",
    "ShiftB",
    "UnShiftA",
    "UnShiftB",
    "apply_operators",
    "build_hypergeometric_formula",
    "devise_plan",
    "devise_plan_meijer",
    "hyperexpand",
    "hyperexpand_special",
    "make_derivative_operator",
    "make_simp",
    "reduce_order",
    "reduce_order_meijer",
    "try_lerchphi",
    "try_polynomial",
    "try_shifted_sum",
]


def _operator_variable():
    # Rust pairs this dummy with the formula table. Do not construct
    # that table for a caller that only imports the dialect.
    global _x
    try:
        return _x
    except NameError:
        _x = _h._x()
        return _x


def __getattr__(name):
    if name == "_x":
        return _operator_variable()
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}", name=name)


def __dir__():
    return sorted({*globals(), "_x"})


def _mod1(x):
    return _h._mod1(sympify(x))


def debug(*args):
    pass


class Hyper_Function(Function):
    """A generalized hypergeometric function."""

    def __new__(cls, ap, bq):
        return Function.__new__(
            cls, Tuple(*[expand(a) for a in ap]), Tuple(*[expand(b) for b in bq])
        )

    @property
    def ap(self):
        return self.args[0]

    @property
    def bq(self):
        return self.args[1]

    @property
    def sizes(self):
        return (len(self.ap), len(self.bq))

    @property
    def gamma(self):
        """Number of upper parameters that are negative integers."""
        return _h.hf_gamma(self.ap, self.bq)

    def __call__(self, arg):
        return hyper(self.ap, self.bq, arg)

    def _is_suitable_origin(self):
        """Decide if ``self`` is a suitable origin."""
        return _h.hf_suitable(self.ap, self.bq)


class G_Function(Function):
    """A Meijer G-function."""

    def __new__(cls, an, ap, bm, bq):
        return Function.__new__(
            cls, *[Tuple(*[expand(x) for x in w]) for w in (an, ap, bm, bq)]
        )

    @property
    def an(self):
        return self.args[0]

    @property
    def ap(self):
        return self.args[1]

    @property
    def bm(self):
        return self.args[2]

    @property
    def bq(self):
        return self.args[3]

    def __call__(self, z):
        return meijerg(self.an, self.ap, self.bm, self.bq, z)

    @property
    def signature(self):
        return (len(self.an), len(self.ap), len(self.bm), len(self.bq))


_native._native_install(Hyper_Function, "Hyper_Function")
_native._native_install(G_Function, "G_Function")


def _formula(func, z, bcm):
    B, C, M = bcm
    return Formula(func, z, None, [], Matrix(B), Matrix([C]), Matrix(M))


class Formula:
    """A hypergeometric formula: ``func(z) = C*B`` with ``z*d/dz B = M*B``
    (``closed_form``, ``symbols``, ``B``, ``C``, ``M``)."""

    def _compute_basis(self, closed_form):
        B, C, M = _h.formula_basis(self.func.ap, self.func.bq, self.z, closed_form)
        self.B = Matrix(B)
        self.C = Matrix([C])
        self.M = Matrix(M)

    def __init__(self, func, z, res, symbols, B=None, C=None, M=None):
        z = sympify(z)
        res = sympify(res)
        symbols = [x for x in sympify(symbols) if func.has(x)]

        self.z = z
        self.symbols = symbols
        self.B = B
        self.C = C
        self.M = M
        self.func = func

        if res is not None:
            self._compute_basis(res)

    @property
    def closed_form(self):
        return _h.closed_form(list(self.C), list(self.B))

    def find_instantiations(self, func):
        """Find substitutions of the free symbols that match ``func``."""
        found = _h.find_instantiations(
            self.func.ap, self.func.bq, self.symbols, func.ap, func.bq
        )
        return [dict(r) for r in found]


class FormulaCollection:
    """A collection of formulae to use as origins."""

    def __init__(self):
        self.symbolic_formulae = {}
        self.concrete_formulae = {}
        self.formulae = []
        for ap, bq, z, symbols, B, C, M in _h.formula_collection():
            self.formulae.append(
                Formula(
                    Hyper_Function(ap, bq),
                    z,
                    None,
                    symbols,
                    Matrix(B),
                    Matrix([C]),
                    Matrix(M),
                )
            )
        for f in self.formulae:
            sizes = f.func.sizes
            if len(f.symbols) > 0:
                self.symbolic_formulae.setdefault(sizes, []).append(f)
            else:
                inv = f.func.build_invariants()
                self.concrete_formulae.setdefault(sizes, {})[inv] = f

    def lookup_origin(self, func):
        """Given the suitable target ``func``, try to find an origin in our
        knowledge base."""
        found = _h.lookup_origin(func.ap, func.bq)
        if found is None:
            return None
        ap, bq, z, bcm = found
        return _formula(Hyper_Function(ap, bq), z, bcm)


class MeijerFormula:
    """A Meijer G-function formula (``z``, ``symbols``, ``func``, ``B``,
    ``C``, ``M``)."""

    def __init__(self, an, ap, bm, bq, z, symbols, B, C, M, matcher):
        self.func = G_Function(an, ap, bm, bq)
        self.z = z
        self.symbols = symbols
        self._matcher = matcher
        self.B = B
        self.C = C
        self.M = M

    @property
    def closed_form(self):
        return _h.closed_form(list(self.C), list(self.B))

    def try_instantiate(self, func):
        """Try to instantiate the current formula to (almost) match func."""
        if func.signature != self.func.signature:
            return None
        if isinstance(self._matcher, int):
            found = _h.meijer_instantiate(self._matcher, *func.args)
            if found is None:
                return None
            (an, ap, bm, bq), (B, C, M) = found
            return MeijerFormula(
                an, ap, bm, bq, self.z, [], Matrix(B), Matrix([C]), Matrix(M), None
            )
        res = self._matcher(func)
        if res is not None:
            subs, newfunc = res
            return MeijerFormula(
                newfunc.an,
                newfunc.ap,
                newfunc.bm,
                newfunc.bq,
                self.z,
                [],
                self.B.subs(subs),
                self.C.subs(subs),
                self.M.subs(subs),
                None,
            )


class MeijerFormulaCollection:
    """This class holds a collection of meijer g formulae."""

    def __init__(self):
        formulae = defaultdict(list)
        for g, z, symbols, (B, C, M), matcher in _h.meijer_collection():
            formula = MeijerFormula(
                *g, z, symbols, Matrix(B), Matrix([C]), Matrix(M), matcher
            )
            formulae[formula.func.signature].append(formula)
        self.formulae = dict(formulae)

    def lookup_origin(self, func):
        """Try to find a formula that matches func."""
        if func.signature not in self.formulae:
            return None
        for formula in self.formulae[func.signature]:
            res = formula.try_instantiate(func)
            if res is not None:
                return res


class Operator:
    """Base class of the differential operators ``hyperexpand`` applies:
    ``_poly`` is a polynomial in ``z*d/dz`` (acting to the right of its
    coefficients)."""

    def __str__(self):
        label = getattr(self, "_label", None)
        return object.__str__(self) if label is None else label


_native._native_install(Operator, "Operator")


def _operator(found):
    """An operator from Rust: ``(class name, coefficients, str)``."""
    kind, coeffs, label = found
    obj = object.__new__(globals()[kind])
    obj._poly = Poly.from_list(coeffs, _operator_variable())
    obj._label = label
    return obj


def _set(obj, found):
    _, coeffs, obj._label = found
    obj._poly = Poly.from_list(coeffs, _operator_variable())


class MultOperator(Operator):
    """Simply multiply by a "constant"."""

    def __init__(self, p):
        self._poly = Poly(p, _operator_variable())


class ShiftA(Operator):
    """Increment an upper index."""

    def __init__(self, ai):
        _set(self, _h.shift_a(sympify(ai)))


class ShiftB(Operator):
    """Decrement a lower index."""

    def __init__(self, bi):
        _set(self, _h.shift_b(sympify(bi)))


class UnShiftA(Operator):
    """Decrement an upper index."""

    def __init__(self, ap, bq, i, z):
        ap, bq, z = sympify(list(ap)), sympify(list(bq)), sympify(z)
        self._ap, self._bq, self._i = ap, bq, i
        _set(self, _h.unshift_a(ap, bq, int(i), z))


class UnShiftB(Operator):
    """Increment a lower index."""

    def __init__(self, ap, bq, i, z):
        ap, bq, z = sympify(list(ap)), sympify(list(bq)), sympify(z)
        self._ap, self._bq, self._i = ap, bq, i
        _set(self, _h.unshift_b(ap, bq, int(i), z))


class _MeijerShift(Operator):
    _kind = ""

    def __init__(self, bi):
        _set(self, _h.meijer_shift(self._kind, sympify(bi)))


class MeijerShiftA(_MeijerShift):
    """Increment an upper b index."""

    _kind = "A"


class MeijerShiftB(_MeijerShift):
    """Decrement an upper a index."""

    _kind = "B"


class MeijerShiftC(_MeijerShift):
    """Increment a lower b index."""

    _kind = "C"


class MeijerShiftD(_MeijerShift):
    """Decrement a lower a index."""

    _kind = "D"


class _MeijerUnShift(Operator):
    _kind = ""

    def __init__(self, an, ap, bm, bq, i, z):
        an, ap, bm, bq = (sympify(list(w)) for w in (an, ap, bm, bq))
        self._an, self._ap, self._bm, self._bq, self._i = an, ap, bm, bq, i
        _set(self, _h.meijer_unshift(self._kind, an, ap, bm, bq, int(i), sympify(z)))


class MeijerUnShiftA(_MeijerUnShift):
    """Decrement an upper b index."""

    _kind = "A"


class MeijerUnShiftB(_MeijerUnShift):
    """Increment an upper a index."""

    _kind = "B"


class MeijerUnShiftC(_MeijerUnShift):
    """Decrement a lower b index."""

    _kind = "C"


class MeijerUnShiftD(_MeijerUnShift):
    """Increment a lower a index."""

    _kind = "D"


class ReduceOrder(Operator):
    """Reduce Order by cancelling an upper and a lower index."""

    def __new__(cls, ai, bj):
        """For convenience if reduction is not possible, return None."""
        found = _h.reduce_order_op(sympify(ai), sympify(bj))
        return None if found is None else _operator(found)

    @classmethod
    def meijer_minus(cls, b, a):
        found = _h.meijer_minus(sympify(b), sympify(a))
        return None if found is None else _operator(found)

    @classmethod
    def meijer_plus(cls, a, b):
        found = _h.meijer_plus(sympify(a), sympify(b))
        return None if found is None else _operator(found)


def reduce_order(func):
    """Given the hypergeometric function ``func``, find a sequence of
    operators to reduce order as much as possible: ``(newfunc,
    [operators])``."""
    nap, nbq, ops = _h.reduce_order(func.ap, func.bq)
    return Hyper_Function(Tuple(*nap), Tuple(*nbq)), [_operator(o) for o in ops]


def reduce_order_meijer(func):
    """Given the Meijer G function parameters, ``func``, find a sequence of
    operators that reduces order as much as possible: ``(newfunc,
    [operators])``."""
    g, ops = _h.reduce_order_meijer(*func.args)
    return G_Function(*g), [_operator(o) for o in ops]


def make_derivative_operator(M, z):
    """Create a derivative operator, to be passed to Operator.apply."""

    def doit(C):
        return Matrix([_h.derivative_step(list(C), M.tolist(), z)])

    return doit


def apply_operators(obj, ops, op):
    """Apply the list of operators ``ops`` to object ``obj``, substituting
    ``op`` for the generator."""
    res = obj
    for o in reversed(ops):
        res = o.apply(res, op)
    return res


def try_lerchphi(func):
    """Try to find an expression for Hyper_Function ``func`` in terms of
    Lerch Transcendents."""
    found = _h.try_lerchphi(func.ap, func.bq)
    return None if found is None else _formula(func, *found)


def build_hypergeometric_formula(func):
    """Create a formula object representing the hypergeometric function
    ``func``."""
    return _formula(func, *_h.build_hypergeometric_formula(func.ap, func.bq))


def make_simp(z):
    """Create a function that simplifies rational functions in ``z``."""

    def simp(expr):
        return _h.make_simp(z, sympify(expr))

    return simp


import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.simplify.hyperexpand import hyperexpand

hyperexpand_special = _r._native_function("hyperexpand_special", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
devise_plan = _r._native_function("devise_plan", _sys.modules[__name__])
devise_plan_meijer = _r._native_function("devise_plan_meijer", _sys.modules[__name__])
try_polynomial = _r._native_function("try_polynomial", _sys.modules[__name__])
try_shifted_sum = _r._native_function("try_shifted_sum", _sys.modules[__name__])
