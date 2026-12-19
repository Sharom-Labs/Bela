"""Retain QS's 1.14 private protocol, with independent arithmetic certificates."""

import importlib

import pytest


def valuation(value, base):
    parity = int(value < 0)
    rest = abs(value)
    assert rest
    for index, factor in enumerate(base, 1):
        exponent = 0
        while rest % factor.prime == 0:
            rest //= factor.prime
            exponent += 1
        parity |= (exponent % 2) << index
    return parity, rest


@pytest.mark.parametrize("seed", [0, 1, 7])
@pytest.mark.parametrize("m", [1, 5, 50])
def test_seeded_polynomials_roots_and_all_sieve_weights_match_114(seed, m):
    def run(root):
        qs = importlib.import_module(root + ".ntheory.qs")
        n = 10009202107
        first, last, base = qs._generate_factor_base(2000, n)
        # As in the original test, seed after building the factor base:
        # SymPy may draw random nonresidues while finding modular roots.
        randint = importlib.import_module(root + ".core.random")._randint(seed)
        generator = qs._generate_polynomial(n, m, base, first, last, randint)
        observations = []
        for _ in range(8):
            g = next(generator)
            assert g.a % 2
            for factor in base:
                p = factor.prime
                assert factor.tmem_p**2 % p == n % p
                if g.a % p == 0:
                    assert factor.soln1 is None
                else:
                    assert (g.a * factor.soln1 + g.b) ** 2 % p == n % p
                    assert (g.a * factor.soln2 + g.b) ** 2 % p == n % p
            expected = []
            for x in range(-m, m):
                v = (g.a * x + g.b) ** 2 - n
                assert g.eval_v(x) == g.eval_u(x) ** 2 - n == v
                expected.append(
                    sum(
                        factor.log_p
                        for factor in base
                        if g.a % factor.prime and v % factor.prime == 0
                    )
                )
            array = qs._gen_sieve_array(m, base)
            assert array == expected + [0]
            with pytest.raises(TypeError):
                qs._gen_sieve_array(m, base, g)
            observations.append(
                (
                    int(g.a),
                    int(g.b),
                    array,
                    [(f.soln1, f.soln2, f.b_ainv) for f in base],
                )
            )
        return observations

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("seed", [0, 1, 7])
def test_smooth_and_partial_relations_are_exact_congruences_with_correct_parity(seed):
    def run(root):
        qs = importlib.import_module(root + ".ntheory.qs")
        n, m = 10009202107, 50
        first, last, base = qs._generate_factor_base(2000, n)
        # As in the original test, seed after building the factor base:
        # SymPy may draw random nonresidues while finding modular roots.
        randint = importlib.import_module(root + ".core.random")._randint(seed)
        g = next(qs._generate_polynomial(n, m, base, first, last, randint))
        partial = {}
        smooth, proper = qs._trial_division_stage(
            n, m, base, qs._gen_sieve_array(m, base), g, partial, ERROR_TERM=25 * 2**10
        )
        assert smooth or partial
        for u, v, parity in smooth:
            assert (u * u - v) % n == 0
            assert valuation(v, base) == (parity, 1)
        for residual, (u, v, parity) in partial.items():
            assert (u * u - v) % n == 0
            assert valuation(v, base) == (parity, residual)
        for factor in proper:
            assert 1 < factor < n and n % factor == 0
        return smooth, partial, proper

    assert run("sympy_bela") == run("sympy")
