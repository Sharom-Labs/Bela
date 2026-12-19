"""Isolate the existing finite inexact composite-domain factor correction."""

import hashlib
import inspect
from contextlib import contextmanager

from sympy.core.cache import clear_cache
from sympy.polys import factortools


@contextmanager
def reference_inexact_factor_domain():
    original = factortools.dup_factor_list
    source = inspect.getsource(original)
    assert hashlib.sha256(source.encode()).hexdigest() == (
        "4b0ed4648f5a0d659d1bbe16b44d516b0d77ff136b5f2e9a55b752da3f949578"
    ), "review finite inexact factor correction after reference source drift"
    old = """                coeff = K0_inexact.convert(coeff, K0)
                K0 = K0_inexact

    if j:"""
    new = """                coeff = K0_inexact.convert(coeff, K0)
                K0 = K0_inexact
        elif K0_inexact and K0_inexact.is_Poly and K0_inexact.dom.is_RR:
            factors = [(dup_convert(f, K0, K0_inexact), k) for f, k in factors]
            coeff = K0_inexact.convert(coeff, K0)
            K0 = K0_inexact

    if j:"""
    assert source.count(old) == 1
    namespace = dict(original.__globals__)
    # Only restore the non-field coefficient/factor domains, as already
    # documented for Native. This is not an upstream-master parity claim.
    exec(source.replace(old, new), namespace)  # noqa: S102
    clear_cache()
    factortools.dup_factor_list = namespace["dup_factor_list"]
    try:
        yield
    finally:
        factortools.dup_factor_list = original
        clear_cache()
