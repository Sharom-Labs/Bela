"""GF coefficient access is structural, lazy, and domain-zero preserving."""

from types import SimpleNamespace

import pytest
from sympy.polys import galoistools as oracle
from sympy_bela.sympy.polys import galoistools as actual


@pytest.mark.parametrize("name", ["gf_LC", "gf_TC"])
def test_empty_poly_uses_domain_zero_and_iterators_are_not_consumed(name):
    module = actual
    zero = object()
    assert getattr(module, name)([], SimpleNamespace(zero=zero)) is zero
    values = iter([1, 2, 3])
    with pytest.raises(TypeError):
        getattr(module, name)(values, SimpleNamespace(zero=zero))
    assert next(values) == 1


@pytest.mark.parametrize("container", [list, tuple])
@pytest.mark.parametrize("size", [0, 1, 1024])
def test_builtin_sequences_positional_and_keyword(container, size):
    module = actual
    # Distinct edge objects catch both an index mixup and lost object identity.
    f = container(object() for _ in range(size))
    k = SimpleNamespace(zero=object())
    assert module.gf_degree(f) == module.gf_degree(f=f) == oracle.gf_degree(f)
    for name in ("gf_LC", "gf_TC"):
        expected = getattr(oracle, name)(f, k)
        fn = getattr(module, name)
        assert fn(f, k) is fn(f=f, K=k) is expected
