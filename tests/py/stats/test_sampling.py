"""Seeded sampling (``sample``, ``sample_iter``, the sampling queries and
the distributions' ``sample``) gives SymPy's realizations: the same SciPy
and NumPy calls with the same parameters and generators."""

import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

pytest.importorskip("scipy")

CASES = [
    # SciPy's own distributions
    "sample(Normal('X', 1, 2), size=4, seed=0)",
    "sample(Exponential('X', 3), size=3, seed=1)",
    "sample(Gamma('X', 2, 7), size=(2, 2), seed=2)",
    "sample(LogNormal('X', 1, 1), size=3, seed=3)",
    "sample(Pareto('X', 1, 2), size=3, seed=4)",
    "sample(StudentT('X', 2), size=3, seed=5)",
    "sample(Uniform('X', 1, 4), size=3, seed=6)",
    "sample(Beta('X', 2, 3), size=3, seed=7)",
    "sample(Cauchy('X', 1, 1), size=3, seed=8)",
    "sample(ChiSquared('X', 2), size=3, seed=9)",
    "sample(Normal('X', 0, 1), seed=10)",
    "type(sample(Normal('X', 0, 1), seed=10)).__name__",
    # handmade rv_continuous
    "sample(Chi('X', 1), size=3, seed=11)",
    "sample(BetaPrime('X', 1, 1), size=2, seed=12)",
    "sample(GammaInverse('X', 1, 1), size=2, seed=13)",
    "sample(Weibull('X', 1, 2), size=2, seed=14)",
    "sample(ContinuousRV(x, exp(-x), set=Interval(0, oo)), size=3, seed=15)",
    # discrete
    "sample(Geometric('X', S(1)/3), size=4, seed=16)",
    "sample(Poisson('X', 2), size=4, seed=17)",
    "sample(Logarithmic('X', S(1)/2), size=3, seed=18)",
    "sample(NegativeBinomial('X', 3, S(1)/2), size=3, seed=19)",
    "sample(Skellam('X', 1, 2), size=3, seed=20)",
    "sample(YuleSimon('X', 2), size=3, seed=21)",
    "sample(Zeta('X', 2), size=3, seed=22)",
    "sample(DiscreteRV(x, 6*S.One/(pi*x)**2, set=S.Naturals), size=3, seed=23)",
    "sample(Hermite('X', 1, 2), seed=24)",
    # finite
    "sample(Die('X', 6), size=5, seed=25)",
    "type(sample(Die('X', 6), seed=25)).__name__",
    "sample(Bernoulli('X', S(1)/3), size=5, seed=26)",
    "sample(Die('X', 6), size=5, library='numpy', seed=26)",
    "sample(Binomial('X', 5, S(1)/2), size=5, library='numpy', seed=27)",
    "sample(Hypergeometric('X', 6, 3, 2), size=5, library='numpy', seed=28)",
    "sample(Coin('C'), seed=29)",
    # NumPy
    "sample(Normal('X', 1, 2), size=4, library='numpy', seed=30)",
    "sample(Normal('X', 1, 2), library='numpy', seed=30)",
    "sample(Exponential('X', 3), size=3, library='numpy', seed=31)",
    "sample(FDistribution('X', 1, 2), size=3, library='numpy', seed=32)",
    "sample(Gumbel('X', 1, 2), size=3, library='numpy', seed=33)",
    "sample(Laplace('X', 1, 2), size=3, library='numpy', seed=34)",
    "sample(Logistic('X', 1, 2), size=3, library='numpy', seed=35)",
    "sample(Rayleigh('X', 1), size=3, library='numpy', seed=36)",
    "sample(Triangular('X', 1, 2, 3), size=3, library='numpy', seed=37)",
    "sample(Triangular('X', 1, 2, 2), size=3, library='numpy', seed=37)",
    "sample(Uniform('X', 1, 4), size=3, library='numpy', seed=38)",
    "sample(Geometric('X', S(1)/3), size=4, library='numpy', seed=39)",
    "sample(Chi('X', 1), library='numpy')",
    # expressions, conditions, iterators and the sampling queries
    "sample(Normal('X', 0, 1)**2 + 3, seed=40)",
    "sample(Normal('X', 0, 1), Normal('X', 0, 1) > 0, size=3, seed=41)",
    "sample(Normal('X', 0, 1), Normal('X', 0, 1) > 0, seed=42)",
    "sample(Die('X', 6), Die('X', 6) > 3, seed=42)",
    "list(sample_iter(Die('X', 6), Die('X', 6) > 3, numsamples=3, seed=40))",
    "list(sample_iter(Poisson('Z', 2)**3 + 4, numsamples=3, seed=43))",
    "list(sample_iter(Die('X', 6) + Die('Y', 6), numsamples=4, seed=44))",
    "sample(Die('X', 6), numsamples=2, seed=45)",
    "sampling_P(Normal('X', 0, 1) > 0, numsamples=10, seed=46)",
    "sampling_P(Normal('X', 0, 1) > 0, numsamples=10, evalf=False, seed=46)",
    "sampling_E(Normal('X', 0, 1) + Die('D', 6), numsamples=10, seed=47)",
    "sampling_E(Die('D', 6), Die('D', 6) > 2, numsamples=3, evalf=False, seed=47)",
    "sampling_density(Die('X', 6), numsamples=10, seed=48)",
    "P(Normal('X', 0, 1) > 0, numsamples=10).is_number",
    "P(Normal('X', 0, 1) > 0, Normal('X', 0, 1) < 1, numsamples=10, seed=46) <= 1",
    "E(Normal('X', 0, 1) + Die('D', 6), numsamples=10, seed=47).is_number",
    "error_type(lambda: P(Normal('X', 0, 1) > Symbol('z', integer=True), numsamples=5))",
    "density(Die('X', 6), numsamples=10, seed=48)",
    "sample(Normal('X', 0, 1), Normal('X', 0, 1) > Symbol('z'), seed=49)",
    "type(covariance(Die('X', 6), Normal('Y', 0, 1), numsamples=3)).__name__",
    "type(factorial_moment(Die('X', 6), 2, numsamples=3)).__name__",
    "type(coskewness(*[Die('X', 6)] * 3, numsamples=3)).__name__",
    "type(correlation(Die('X', 6), Die('X', 6), numsamples=3)).__name__",
    "entropy(Die('X', 6), numsamples=3, seed=1)",
    "variance(Die('X', 6), numsamples=3)",
    "covariance(Die('X', 6), Normal('Y', 0, 1), numsamples=3)",
    "factorial_moment(Die('X', 6), 2, numsamples=3)",
    "coskewness(*[Die('X', 6)] * 3, numsamples=3)",
    "coskewness(Die('X', 6), Die('Y', 6), Normal('Z', 0, 1), numsamples=4)",
    "correlation(Die('X', 6), Die('X', 6), numsamples=3)",
    "P(Normal('X', 0, 1) > 0, numsamples=10)",
    "E(Normal('X', 0, 1) + Die('D', 6), numsamples=10)",
    "sample(Normal('X', 0, 1), size=3)",
    "sample(Die('X', 6), size=4)",
    # joint and matrix distributions
    "sample(Normal('M', [3, 4], [[2, 1], [1, 2]]), size=3, seed=50)",
    "sample(Normal('M', [3, 4], [[2, 1], [1, 2]]), size=(2, 2), library='numpy', seed=51)",
    "sample(MultivariateBeta('B', [1, 2, 3]), size=2, seed=52)",
    "sample(MultivariateBeta('B', [1, 2, 3]), size=2, library='numpy', seed=53)",
    "sample(Multinomial('M', 5, [S(1)/2, S(1)/2]), size=2, seed=54)",
    "sample(Multinomial('M', 5, [S(1)/2, S(1)/2]), size=2, library='numpy', seed=55)",
    "sample(MatrixNormal('M', [[1, 2]], [1], [[1, 0], [0, 1]]), size=2, seed=56)",
    "sample(Wishart('W', 7, [[2, 1], [1, 2]]), size=2, seed=57)",
    "sample(MatrixGamma('M', 1, 2, [[1, 0], [0, 1]]), size=2)",
    "sample(MultivariateT('T', [0, 0], [[1, 0], [0, 1]], 2), size=2)",
    # libraries
    "sample(Normal('X', 0, 1), library='tensorflow')",
    "Chi('C', 1).pspace.distribution.sample(library='tensorflow')",
    "sample(Normal('X', 0, 1), library='pymc')",
]


def normalize(r):
    import numpy

    if isinstance(r, list):
        return [normalize(i) for i in r]
    if isinstance(r, dict):
        return sorted((normalize(k), v) for k, v in r.items())
    if isinstance(r, (numpy.ndarray, numpy.generic)):
        return (type(r).__name__, r.tolist())
    return repr(r) if isinstance(r, (str, float, int)) else str(r)


def error_type(f):
    """The name of the exception ``f()`` raises (its message may hold a
    random sample)."""
    try:
        f()
    except Exception as e:  # noqa: BLE001 - compare the error
        return type(e).__name__
    return None


UNSEEDED = 4321


def run(M, src):
    import numpy

    ns = public(M)
    ns.update(public(__import__(M.__name__ + ".stats", fromlist=["sample"])))
    ns.update(public(__import__(M.__name__ + ".stats.rv", fromlist=["sampling_P"])))
    ns.update(x=M.Symbol("x"), error_type=error_type)
    state = numpy.random.get_state()
    numpy.random.seed(1234)
    # An unseeded query (``seed=None``) draws from ``default_rng(None)``,
    # fresh OS entropy in both libraries: give those generators fixed
    # seeds instead (the n-th unseeded generator of a case gets
    # ``UNSEEDED + n``, so a rejection loop still sees new draws) and their
    # realizations, not just their types, can be compared.
    default_rng = numpy.random.default_rng
    unseeded = itertools.count(UNSEEDED)
    numpy.random.default_rng = lambda seed=None: default_rng(
        next(unseeded) if seed is None else seed
    )
    try:
        return repr(normalize(eval(src, ns)))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    finally:
        numpy.random.default_rng = default_rng
        numpy.random.set_state(state)


@pytest.mark.filterwarnings("ignore::DeprecationWarning")
@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected


PYMC_CASES = [
    "sample(Normal('X', 1, 2), size=(3, 4), library='pymc', seed=1)",
    "sample(Gamma('X', 2, 3), size=(4,), library='pymc')",
    "sample(NegativeBinomial('X', 3, S(1)/3), size=(4,), library='pymc')",
    "sample(Binomial('X', 3, S(1)/3), size=(4,), library='pymc')",
    "sample(GaussianInverse('X', 1, 2), size=(4,), library='pymc')",
    "sample(Chi('X', 1), library='pymc')",
    "sample(Normal('M', [3, 4], [[2, 1], [1, 2]]), size=(2,), library='pymc', seed=3)",
    "sample(Multinomial('M', 5, [S(1)/2, S(1)/2]), size=(2,), library='pymc3')",
    "sample(MultivariateBeta('B', [1, 2]), size=(2,), library='pymc')",
    "sample(MatrixNormal('M', [[1, 2]], [1], [[1, 0], [0, 1]]), size=(2,), library='pymc')",
    "sample(Wishart('W', 7, [[2, 1], [1, 2]]), size=(1,), library='pymc')",
]


class _FakePymc:
    """A stand-in ``pymc`` recording the calls made to it (PyMC itself
    isn't a dependency): a model context, variables and ``sample``, whose
    trace holds four values per draw."""

    def __init__(self):
        import types

        self.calls = []
        self.module = types.ModuleType("pymc")
        calls = self.calls

        class Model:
            def __enter__(self):
                calls.append("enter")
                return self

            def __exit__(self, *exc):
                calls.append(("exit", exc[0] and exc[0].__name__))
                return False

        def variable(name):
            def make(*args, **kwargs):
                kw = {
                    k: getattr(v, "tolist", lambda v=v: v)() for k, v in kwargs.items()
                }
                calls.append((name, args, sorted(kw.items())))
                return name

            return make

        class Trace:
            def __init__(self, draws):
                self.draws = draws

            def __getitem__(self, key):
                import numpy

                calls.append(("getitem", repr(key)))
                if isinstance(key, slice):
                    return self
                return numpy.arange(float(self.draws * 4))

        def sample(**kwargs):
            calls.append(("sample", sorted(kwargs.items())))
            return Trace(kwargs["draws"])

        self.module.Model = Model
        self.module.sample = sample
        for name in [
            "Beta",
            "Cauchy",
            "ChiSquared",
            "Exponential",
            "Gamma",
            "Lognormal",
            "Normal",
            "Wald",
            "Pareto",
            "Uniform",
            "Geometric",
            "NegativeBinomial",
            "Poisson",
            "Bernoulli",
            "Binomial",
            "MvNormal",
            "Dirichlet",
            "Multinomial",
            "MatrixNormal",
            "WishartBartlett",
        ]:
            setattr(self.module, name, variable(name))


_FAKE_PYMC = _FakePymc()


def run_pymc(M, src):
    import sys

    saved = sys.modules.get("pymc")
    sys.modules["pymc"] = _FAKE_PYMC.module
    _FAKE_PYMC.calls.clear()
    try:
        return run(M, src) + " " + repr(_FAKE_PYMC.calls)
    finally:
        if saved is None:
            del sys.modules["pymc"]
        else:
            sys.modules["pymc"] = saved


@pytest.mark.parametrize("src", PYMC_CASES)
def test_pymc_calls_same_as_sympy(src):
    assert run_pymc(sympy_bela, src) == run_pymc(sympy, src)
