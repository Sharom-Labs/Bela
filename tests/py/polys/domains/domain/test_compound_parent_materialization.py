"""Definition-only domain codecs preserve lazy source-parent publication."""

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("field", [False, True])
def test_explicit_source_parent_is_not_replaced_by_materialization(backend, field):
    lib = import_compat(backend)
    parent = lib.field("x", lib.QQ)[0] if field else lib.ring("x", lib.QQ)[0]
    domain = parent.to_domain()
    assert (domain.field if field else domain.ring) is parent
