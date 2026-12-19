"""SymPy's ``sympy.functions.special.hyper``: the generalized
hypergeometric function ``hyper``, the Meijer G-function ``meijerg`` and
the Appell function ``appellf1``. Construction (the ordered, unpolarified
``TupleArg`` parameters, SymPy's checks), ``eval``, ``fdiff``, the chain
rule and the properties are in Rust (``bela_special``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.concrete.summations import Sum
from sympy_bela.core import Dummy, Mul, S, Tuple, sympify
from sympy_bela.core.function import DefinedFunction
from sympy_bela.functions.combinatorial.factorials import RisingFactorial, factorial
from sympy_bela.functions.elementary.complexes import unpolarify  # noqa: F401 - live source binding
from sympy_bela.functions.elementary.piecewise import Piecewise
from sympy_bela.functions.special._glue import _SpecialFunction

__all__ = ["appellf1", "hyper", "meijerg"]


def _evaluate(kwargs):
    evaluate = kwargs.pop("evaluate", None)
    return _r._get_evaluate() if evaluate is None else bool(evaluate)


class TupleArg(Tuple):
    """The ``Tuple`` holding the parameters of ``hyper`` and ``meijerg``."""

    __slots__ = ()

    def __new__(cls, *args, **kwargs):
        return _r.make_tuple_arg([sympify(a) for a in args])

    def as_leading_term(self, *x, logx=None, cdir=0):
        return TupleArg(
            *[f.as_leading_term(*x, logx=logx, cdir=cdir) for f in self.args]
        )

    def limit(self, x, xlim, dir="+"):
        from sympy_bela.series.limits import limit

        return TupleArg(*[limit(f, x, xlim, dir) for f in self.args])


class TupleParametersBase(_SpecialFunction):
    """Base class of the functions with ``Tuple`` parameters."""

    __slots__ = ()
    is_commutative = True


class hyper(TupleParametersBase):
    """The generalized hypergeometric function ``pFq(ap; bq; z)``."""

    __slots__ = ()

    def __new__(cls, ap, bq, z, **kwargs):
        ap = [sympify(a) for a in ap]
        bq = [sympify(b) for b in bq]
        return _r.hyper_new(ap, bq, sympify(z), _evaluate(kwargs))

    def _eval_rewrite_as_Sum(self, ap, bq, z, **kwargs):
        n = Dummy("n", integer=True)
        coeff = Mul(*[RisingFactorial(a, n) for a in ap]) / Mul(
            *[RisingFactorial(b, n) for b in bq]
        )
        series = Sum(coeff * z**n / factorial(n), (n, 0, S.Infinity))
        return Piecewise((series, self.convergence_statement), (self, True))

    @property
    def argument(self):
        return self.args[2]

    @property
    def ap(self):
        return Tuple(*self.args[0])

    @property
    def bq(self):
        return Tuple(*self.args[1])

    @property
    def _diffargs(self):
        return self.ap + self.bq

    @property
    def eta(self):
        return _r.hyper_property(self, "eta")

    @property
    def radius_of_convergence(self):
        return _r.hyper_property(self, "radius_of_convergence")

    @property
    def convergence_statement(self):
        return _r.hyper_property(self, "convergence_statement")


class meijerg(TupleParametersBase):
    """The Meijer G-function."""

    __slots__ = ()

    def __new__(cls, *args, **kwargs):
        if len(args) == 5:
            args = [(args[0], args[1]), (args[2], args[3]), args[4]]
        if len(args) != 3:
            raise TypeError("args must be either as, as', bs, bs', z or as, bs, z")

        def tr(p):
            if len(p) != 2:
                raise TypeError("wrong argument")
            return [sympify(x) for x in p[0]], [sympify(x) for x in p[1]]

        (an, ap), (bm, bq) = tr(args[0]), tr(args[1])
        return _r.meijerg_new(an, ap, bm, bq, sympify(args[2]), _evaluate(kwargs))

    @property
    def argument(self):
        return self.args[2]

    @property
    def an(self):
        return Tuple(*self.args[0][0])

    @property
    def ap(self):
        return Tuple(*(self.args[0][0] + self.args[0][1]))

    @property
    def aother(self):
        return Tuple(*self.args[0][1])

    @property
    def bm(self):
        return Tuple(*self.args[1][0])

    @property
    def bq(self):
        return Tuple(*(self.args[1][0] + self.args[1][1]))

    @property
    def bother(self):
        return Tuple(*self.args[1][1])

    @property
    def _diffargs(self):
        return self.ap + self.bq

    @property
    def nu(self):
        return _r.hyper_property(self, "nu")

    @property
    def delta(self):
        return _r.hyper_property(self, "delta")

    @property
    def is_number(self):
        return not self.free_symbols


class appellf1(_SpecialFunction):
    """The Appell hypergeometric function of two variables ``F1``."""

    __slots__ = ()


class HyperRep(DefinedFunction):
    """Base class of the "hyper representation functions" of
    ``hyperexpand``: an analytic continuation of a hypergeometric function
    to all polar numbers, given by the class methods ``_expr_small``,
    ``_expr_small_minus``, ``_expr_big`` and ``_expr_big_minus`` (the
    rewrites ``nonrep`` and ``nonrepsmall`` are in Rust)."""

    # SymPy's class is a DefinedFunction; bela evaluates it by its eval.
    _bela_python_eval = True

    @classmethod
    def _expr_small(cls, x):
        """An expression for F(x) which holds for |x| < 1."""
        raise NotImplementedError

    @classmethod
    def _expr_small_minus(cls, x):
        """An expression for F(-x) which holds for |x| < 1."""
        raise NotImplementedError

    @classmethod
    def _expr_big(cls, x, n):
        """An expression for F(exp_polar(2*I*pi*n)*x), |x| > 1."""
        raise NotImplementedError

    @classmethod
    def _expr_big_minus(cls, x, n):
        """An expression for F(exp_polar(2*I*pi*n + pi*I)*x), |x| > 1."""
        raise NotImplementedError

    def _eval_rewrite_as_nonrep(self, *args, **kwargs):
        return _r._hyperrep_rewrite(self, True)

    def _eval_rewrite_as_nonrepsmall(self, *args, **kwargs):
        return _r._hyperrep_rewrite(self, False)


_r._native_install(HyperRep, "HyperRep")


class _BuiltinRep(HyperRep):
    """A ``HyperRep`` of ``hyperexpand``'s formulas, its expressions in
    Rust by the name ``_rep``."""

    _rep = ""

    @classmethod
    def _expr_small(cls, *args):
        return _r._hyperrep_expr(cls._rep, args, False)

    @classmethod
    def _expr_small_minus(cls, *args):
        return _r._hyperrep_expr(cls._rep, args, True)

    @classmethod
    def _expr_big(cls, *args):
        return _r._hyperrep_expr(cls._rep, args[:-1], False, args[-1])

    @classmethod
    def _expr_big_minus(cls, *args):
        return _r._hyperrep_expr(cls._rep, args[:-1], True, args[-1])


class HyperRep_power1(_BuiltinRep):
    """Return a representative for hyper([-a], [], z) == (1 - z)**a."""

    _rep = "power1"


class HyperRep_power2(_BuiltinRep):
    """Return a representative for hyper([a, a - 1/2], [2*a], z)."""

    _rep = "power2"


class HyperRep_log1(_BuiltinRep):
    """Represent -z*hyper([1, 1], [2], z) == log(1 - z)."""

    _rep = "log1"


class HyperRep_atanh(_BuiltinRep):
    """Represent hyper([1/2, 1], [3/2], z) == atanh(sqrt(z))/sqrt(z)."""

    _rep = "atanh"


class HyperRep_asin1(_BuiltinRep):
    """Represent hyper([1/2, 1/2], [3/2], z) == asin(sqrt(z))/sqrt(z)."""

    _rep = "asin1"


class HyperRep_asin2(_BuiltinRep):
    """Represent hyper([1, 1], [3/2], z) == asin(sqrt(z))/sqrt(z)/sqrt(1-z)."""

    _rep = "asin2"


class HyperRep_sqrts1(_BuiltinRep):
    """Return a representative for hyper([-a, 1/2 - a], [1/2], z)."""

    _rep = "sqrts1"


class HyperRep_sqrts2(_BuiltinRep):
    """Return a representative for
    sqrt(z)/2*[(1-sqrt(z))**2a - (1 + sqrt(z))**2a]
    == -2*z/(2*a+1) d/dz hyper([-a - 1/2, -a], [1/2], z)"""

    _rep = "sqrts2"


class HyperRep_log2(_BuiltinRep):
    """Represent log(1/2 + sqrt(1 - z)/2) == -z/4*hyper([3/2, 1, 1], [2, 2], z)"""

    _rep = "log2"


class HyperRep_cosasin(_BuiltinRep):
    """Represent hyper([a, -a], [1/2], z) == cos(2*a*asin(sqrt(z)))."""

    _rep = "cosasin"


class HyperRep_sinasin(_BuiltinRep):
    """Represent 2*a*z*hyper([1 - a, 1 + a], [3/2], z)
    == sqrt(z)/sqrt(1-z)*sin(2*a*asin(sqrt(z)))"""

    _rep = "sinasin"


# The representatives are the functions hyperexpand's formulas (in Rust)
# are made of.
for _cls in (
    HyperRep_power1,
    HyperRep_power2,
    HyperRep_log1,
    HyperRep_atanh,
    HyperRep_asin1,
    HyperRep_asin2,
    HyperRep_sqrts1,
    HyperRep_sqrts2,
    HyperRep_log2,
    HyperRep_cosasin,
    HyperRep_sinasin,
):
    _cls._head = _r._hyperrep_head(_cls._rep)
    _r._register_function(_cls._head, _cls)
del _cls

_r._register_more({c.__name__: c for c in (TupleArg, hyper, meijerg, appellf1)})
