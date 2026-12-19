"""Leading-coefficient lookup is structural and preserves object identity."""

import subprocess
import sys

import pytest
from sympy_bela.sympy.polys.distributedmodules import sdm_LC


@pytest.mark.parametrize("container", [list, tuple])
def test_coefficient_identity_and_unused_inputs(container):
    lookup = sdm_LC
    coefficient = object()
    # Neither monomials, other terms nor a nonempty module's domain is used.
    terms = container([(object(), coefficient), object()])
    assert lookup(terms, object()) is coefficient


def test_empty_module_zero_identity():
    lookup = sdm_LC

    class Domain:
        zero = object()

    domain = Domain()
    for terms in [[], (), ""]:
        assert lookup(terms, domain) is domain.zero


def test_errors_propagate():
    lookup = sdm_LC

    class Broken:
        def __bool__(self):
            raise ValueError("invalid module truth value")

    with pytest.raises(ValueError, match="invalid module truth"):
        lookup(Broken(), object())
    with pytest.raises(IndexError):
        lookup([()], object())
    with pytest.raises(AttributeError):
        lookup([], object())


def test_public_signature_accepts_sympy_domain_keyword():
    coefficient = object()
    assert sdm_LC(f=[(None, coefficient)], K=object()) is coefficient


def test_lookup_never_converts_cyclic_unused_terms():
    # The old conversion aborts at stack overflow, so isolate the reproducer.
    script = """
from sympy_bela.sympy.polys.distributedmodules import sdm_LC as lookup
coefficient = object()
terms = [(None, coefficient)]
terms.append(terms)
assert lookup(f=terms, K=object()) is coefficient
assert lookup(terms, object()) is coefficient
"""
    result = subprocess.run(
        [sys.executable, "-c", script],
        check=False,
        capture_output=True,
        timeout=30,
    )
    assert result.returncode == 0, result.stderr.decode(errors="replace")[-2000:]
