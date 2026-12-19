"""Pure oracle opt-in must never reuse bela execution or swallow mismatches."""

import pytest
from reference_cache import SEEDS, ReferenceCache

from tests.py.physics.control.test_control_mimo import compare


@pytest.mark.parametrize("mode", ["cached", "live", "refresh"])
def test_native_always_executes(tmp_path, mode):
    cache = ReferenceCache(tmp_path, mode, {"hash_seed": "0"})
    counts = {"sympy_bela.sympy": 0, "sympy": 0}

    def operation(m, c, s, t, a, b):
        counts[m.__name__] += 1
        return s + 1

    compare(operation, reference=cache, case="pure")
    compare(operation, reference=cache, case="pure")
    assert counts["sympy_bela.sympy"] == 2
    # A stored answer is computed once per fresh-state seed.
    fill = len(SEEDS)
    assert counts["sympy"] == {"cached": fill, "refresh": 2 * fill, "live": 2}[mode]

    def wrong_native(m, c, s, t, a, b):
        return s + (2 if m.__name__ == "sympy_bela.sympy" else 1)

    with pytest.raises(AssertionError):
        compare(wrong_native, reference=cache, case="pure")


def test_default_stateful_comparison_stays_live():
    counts = {"sympy_bela.sympy": 0, "sympy": 0}

    def operation(m, c, s, t, a, b):
        counts[m.__name__] += 1
        return s + 1

    compare(operation)
    compare(operation)
    assert counts == {"sympy_bela.sympy": 2, "sympy": 2}
