"""Shared process methods retain receiver parameters and runtime overrides."""

import importlib
import warnings
from pathlib import Path

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_simple_rv_uses_receiver_parameters(library):
    s = import_compat(library)
    st = importlib.import_module(library + ".stats")
    b = st.BernoulliProcess("B", s.Rational(1, 3), success=2, failure=-1)
    other = st.BernoulliProcess("C", s.Rational(1, 4))
    assert b.simple_rv(other[1]).pspace.distribution.args == (s.Rational(1, 3), 2, -1)
    p = st.PoissonProcess("P", 2)
    q = st.PoissonProcess("Q", 7)
    assert p.simple_rv(q(3)).pspace.distribution.args == (6,)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_bernoulli_distribution_deprecated_default(library):
    s = import_compat(library)
    st = importlib.import_module(library + ".stats")
    b = st.BernoulliProcess("B", s.Rational(1, 3), success=2, failure=-1)
    with warnings.catch_warnings(record=True) as recorded:
        warnings.simplefilter("always")
        dist = b.distribution()
    assert dist.args == (s.Rational(1, 3),)
    # The deprecated reference result stores just p, even though reading its
    # omitted success/failure fields then raises instead of supplying defaults.
    with pytest.raises(IndexError):
        _ = dist.succ
    assert [w.category.__name__ for w in recorded] == ["SymPyDeprecationWarning"]
    assert Path(recorded[0].filename).resolve() == Path(__file__).resolve()
    assert b.distribution(1).args == (s.Rational(1, 3), 2, -1)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_poisson_split_has_fresh_dummy_labels(library):
    s = import_compat(library)
    st = importlib.import_module(library + ".stats")
    p = st.PoissonProcess("P", 3)
    first, second = p.split(1, 2)
    another, _ = p.split(1, 2)
    assert isinstance(first.args[0], s.Dummy)
    assert first.args[0].name == "l1"
    assert second.args[0].name == "l2"
    assert first.args[0] != another.args[0]
    assert first.args[1] == 1
    assert second.args[1] == 2


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_deprecated_absorbing_alias_forwards_override(library, monkeypatch):
    s = import_compat(library)
    st = importlib.import_module(library + ".stats")
    chain = st.DiscreteMarkovChain("override", [0, 1], s.eye(2))
    sentinel = object()
    monkeypatch.setattr(
        st.DiscreteMarkovChain, "absorbing_probabilities", lambda self: sentinel
    )
    with warnings.catch_warnings(record=True) as recorded:
        warnings.simplefilter("always")
        assert chain.absorbing_probabilites() is sentinel
    assert [w.category.__name__ for w in recorded] == ["SymPyDeprecationWarning"]
    assert Path(recorded[0].filename).resolve() == Path(__file__).resolve()
