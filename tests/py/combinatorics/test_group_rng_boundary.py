"""The native small-integer RNG boundary must consume SymPy's exact draws."""

import pytest
import sympy.combinatorics.named_groups as sp_groups
import sympy.combinatorics.perm_groups as sp_perm_groups
import sympy.core.random as sp_random
import sympy_bela._random as rs_random
import sympy_bela.sympy.combinatorics.named_groups as rs_groups


@pytest.mark.parametrize("seed", [0, 17, 12345])
@pytest.mark.parametrize(
    "method", ["random_stab", "minimal_blocks", "is_primitive", "random_pr"]
)
def test_group_random_draws_and_state(monkeypatch, seed, method):
    def run(groups, random):
        state = random.rng.getstate()
        assumptions_state = random._assumptions_rng.getstate()
        random.seed(seed)
        original = random.randrange
        draws = []

        def draw(n):
            value = original(n)
            draws.append((n, value))
            return value

        try:
            with monkeypatch.context() as patch:
                if random is sp_random:
                    patch.setattr(sp_perm_groups, "randrange", draw)
                    patch.setattr(
                        sp_perm_groups, "choice", lambda seq: seq[draw(len(seq))]
                    )
                else:
                    patch.setattr(random, "randrange", draw)
                group = groups.DihedralGroup(6)
                result = (
                    getattr(group, method)(1)
                    if method == "random_stab"
                    else getattr(group, method)()
                )
                if method in ("random_stab", "random_pr"):
                    result = result.array_form
                return result, draws, random.rng.getstate()
        finally:
            random.rng.setstate(state)
            random._assumptions_rng.setstate(assumptions_state)

    assert run(rs_groups, rs_random) == run(sp_groups, sp_random)


@pytest.mark.parametrize("seed", [0, 17])
def test_group_random_wide_rank(seed):
    def run(groups, random):
        state = random.rng.getstate()
        assumptions_state = random._assumptions_rng.getstate()
        try:
            random.seed(seed)
            group = groups.SymmetricGroup(30)
            assert group.order() > 2**64
            return group.random().array_form, random.rng.getstate()
        finally:
            random.rng.setstate(state)
            random._assumptions_rng.setstate(assumptions_state)

    assert run(rs_groups, rs_random) == run(sp_groups, sp_random)


def test_group_random_callback_can_query_the_same_group(monkeypatch):
    group = rs_groups.SymmetricGroup(5)

    def first_rank(n):
        assert n == group.order() == 120
        return 0

    monkeypatch.setattr(rs_random, "randrange", first_rank)
    assert group.coset_rank(group.random()) == 0


def test_group_random_callback_exception(monkeypatch):
    def fail(n):
        raise LookupError("random callback sentinel")

    monkeypatch.setattr(rs_random, "randrange", fail)
    with pytest.raises(LookupError, match="random callback sentinel"):
        rs_groups.SymmetricGroup(5).random_stab(1)
