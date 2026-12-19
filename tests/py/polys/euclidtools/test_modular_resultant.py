"""Modular interpolation follows Source's unlucky-image semantics."""

import random

import pytest
from sympy.polys import densebasic as sb
from sympy.polys import euclidtools as se
from sympy.polys.domains import ZZ as SZ
from sympy.polys.polyerrors import HomomorphismFailed as SourceHomomorphismFailed
from sympy_bela.sympy.polys import euclidtools as ne
from sympy_bela.sympy.polys.domains import ZZ as NZ
from sympy_bela.sympy.polys.polyerrors import HomomorphismFailed as NativeHomomorphismFailed


def outcome(function, *args):
    try:
        return repr(function(*args))
    except (SourceHomomorphismFailed, NativeHomomorphismFailed) as error:
        return type(error).__name__, str(error)


@pytest.mark.parametrize("seed", range(30))
def test_modular_resultant_random_images(seed):
    randomizer = random.Random(seed)

    def polynomial():
        return sb.dmp_strip(
            [
                sb.dup_strip(
                    [
                        randomizer.randrange(-5, 6)
                        for _ in range(randomizer.randrange(1, 4))
                    ]
                )
                for _ in range(randomizer.randrange(1, 4))
            ],
            1,
        )

    f, g = polynomial(), polynomial()
    for p in (2, 3, 5, 7, 11):
        assert outcome(ne.dmp_zz_modular_resultant, f, g, p, 1, NZ) == outcome(
            se.dmp_zz_modular_resultant, f, g, p, 1, SZ
        )
