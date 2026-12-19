"""The installed typed codec preserves the shared constructor and fallbacks."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=["sympy", "sympy_bela"])
@pytest.mark.parametrize("quotient", [False, True])
@pytest.mark.parametrize("call_style", ["positional", "keyword", "unbound", "saved"])
def test_free_module_owner_codec_matches_source(lib, quotient, call_style):
    x = lib.Symbol("module_owner_codec_x")
    ring = lib.QQ.old_poly_ring(x)
    if quotient:
        ring = ring / [x**2 + 1]
    if call_style == "keyword":
        module = ring.free_module(rank=2)
    elif call_style == "unbound":
        module = type(ring).free_module(ring, 2)
    elif call_style == "saved":
        saved = ring.free_module
        module = saved(2)
    else:
        module = ring.free_module(2)
    assert module.rank == 2
    assert module.ring == ring
    assert module == ring.free_module(2)
    assert module is not ring.free_module(2)


@pytest.mark.parametrize("quotient", [False, True])
@pytest.mark.parametrize("call_style", ["positional", "keyword", "unbound", "saved"])
def test_free_module_owner_codec_custom_index_falls_back_once(quotient, call_style):
    x = sympy_bela.Symbol("module_owner_codec_index")
    ring = sympy_bela.QQ.old_poly_ring(x)
    if quotient:
        ring = ring / [x**2 + 1]

    class Rank:
        def __index__(self):
            return 2

    rank = Rank()
    if call_style == "keyword":
        module = ring.free_module(rank=rank)
    elif call_style == "unbound":
        module = type(ring).free_module(ring, rank)
    elif call_style == "saved":
        saved = ring.free_module
        module = saved(rank)
    else:
        module = ring.free_module(rank)
    assert module.rank == 2


@pytest.mark.parametrize("rank", [-1, 2**100])
def test_free_module_owner_codec_overflow_matches_the_shared_keyword_path(rank):
    ring = sympy_bela.QQ.old_poly_ring(sympy_bela.Symbol("module_owner_codec_overflow"))
    with pytest.raises(OverflowError) as positional:
        ring.free_module(rank)
    with pytest.raises(OverflowError) as keyword:
        ring.free_module(rank=rank)
    assert str(positional.value) == str(keyword.value)
