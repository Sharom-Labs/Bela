"""`PolyElement` arithmetic whose exponents leave machine words.

SymPy's monomials are Python ints. Migrated dictionary multiplication and
power slots now retain those unbounded integers and must match SymPy exactly,
including beyond the former machine bound. Kernel-only methods still reject
unsupported wide results rather than wrapping (`x**(2**63)` squared was `1`).
SymPy's outcomes come from the reference-only cache; bela always runs live."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

LIMIT = 2**63 - 1

CASES = [
    # (source, the largest exponent of the result)
    ("x**N * x**N", lambda n: 2 * n),
    ("(x**N + 1) * (x**N - 1)", lambda n: 2 * n),
    ("(x**N * y)**3", lambda n: 3 * n),
    ("R({(N, 0): 3}) * x", lambda n: n + 1),
    ("(x**N + y).mul_monom((N, 1))", lambda n: 2 * n),
    ("(x**N + y).mul_term(((N, 1), 2))", lambda n: 2 * n),
    ("(x**N + y).inflate((3, 1))", lambda n: 3 * n),
    ("(x**N + x).cancel(x)", lambda n: n),
    ("(x**N + x).gcd(x*y)", lambda n: n),
    ("(x**N + y).degree()", lambda n: n),
]

EXPONENTS = [2**30, 2**61, 2**62 - 1, 2**62, 2**63 - 1]
# These migrated source slots operate on Python-int dictionary monomials;
# require exact answers rather than retaining the old unsupported-result rule.
UNBOUNDED_SOURCE_SLOTS = {source for source, _ in CASES[:4]}


def run(module, source, n):
    ring = module.polys.rings.ring
    R, x, y = ring("x,y", module.polys.domains.ZZ)
    try:
        return "ok", str(eval(source, {"R": R, "x": x, "y": y, "N": n}))
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__


@pytest.mark.parametrize("n", EXPONENTS)
@pytest.mark.parametrize("source,largest", CASES, ids=[c[0] for c in CASES])
def test_ring_exponent_overflow(source, largest, n, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_ring_exponent_overflow", source, n), lambda: run(sympy, source, n)
    )
    got = run(sympy_bela, source, n)
    if largest(n) <= LIMIT or source in UNBOUNDED_SOURCE_SLOTS:
        assert got == expected, (source, n)
    else:
        assert got == ("err", "NotImplementedError"), (source, n, got, expected)


@pytest.mark.parametrize("source", sorted(UNBOUNDED_SOURCE_SLOTS))
def test_migrated_source_slots_keep_arbitrary_integer_monomials(
    source, sympy_reference
):
    n = 10**30
    expected = sympy_reference.expected_value(
        ("test_ring_arbitrary_integer_slots", source, n), lambda: run(sympy, source, n)
    )
    assert expected[0] == "ok"
    assert run(sympy_bela, source, n) == expected
