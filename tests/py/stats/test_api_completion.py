"""Public stats methods compared with the installed SymPy oracle."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def compare(build):
    def run(M):
        def norm(v):
            if isinstance(v, (list, tuple)):
                return tuple(norm(a) for a in v)
            return M.srepr(v) if hasattr(v, "args") else repr(v)

        try:
            value = build(M)
        except (
            ValueError,
            TypeError,
            AttributeError,
            IndexError,
            NotImplementedError,
        ) as error:
            return type(error).__name__, str(error)
        return norm(value)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("args", ["()", "({1:S.Half,2:S.Half},)", "(1,2)", "({},1)"])
def test_handmade_variadic_constructor(args):
    def build(M):
        mod = importlib.import_module(M.__name__ + ".stats.frv_types")
        scope = {"S": M.S}
        d = mod.FiniteDistributionHandmade(*eval(args, scope))
        return d, d.args, d.func(*d.args)

    compare(build)


@pytest.mark.parametrize(
    "code", ["X", "Z", "D", "M.Symbol('a')", "M.IndexedBase('A')[0]", "V[0]"]
)
@pytest.mark.parametrize("method", ["marginalise_out", "compute_pdf"])
def test_marginal_public_methods(code, method):
    def build(M):
        st = importlib.import_module(M.__name__ + ".stats")
        mod = importlib.import_module(M.__name__ + ".stats.joint_rv")
        X = st.Normal("X", 0, 1)
        Z = st.Poisson("Z", 2)
        D = st.Die("D", 6)
        V = st.MultivariateNormal("V", [0, 0], M.eye(2))
        rv = eval(code, {"M": M, "X": X, "Z": Z, "D": D, "V": V})
        d = mod.MarginalDistribution(X, X)
        if method == "compute_pdf":
            return d.compute_pdf(rv**2, [rv])
        return d.marginalise_out(rv**2, rv)

    compare(build)


@pytest.mark.parametrize("rvs", ["[]", "[X,Z]", "[Z,X]"])
def test_marginal_compute_pdf_multiple_variables(rvs):
    def build(M):
        st = importlib.import_module(M.__name__ + ".stats")
        mod = importlib.import_module(M.__name__ + ".stats.joint_rv")
        X = st.Normal("X", 0, 1)
        Z = st.Poisson("Z", 2)
        d = mod.MarginalDistribution(X, X)
        return d.compute_pdf(X + Z, eval(rvs, {"X": X, "Z": Z}))

    compare(build)


@pytest.mark.parametrize(
    "code",
    [
        "M.Range(0,4)",
        "M.Range(0,6,2)",
        "M.FiniteSet(0,2,4)",
        "M.Union(M.Range(0,3),M.Range(5,7))",
        "M.S.EmptySet",
        "M.S.Reals",
    ],
)
def test_discrete_eval_prob(code):
    def build(M):
        st = importlib.import_module(M.__name__ + ".stats")
        Z = st.Poisson("Z", 2)
        return Z.pspace.eval_prob(eval(code, {"M": M}))

    compare(build)
