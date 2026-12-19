"""Permutation is an Atom: its sort key is `(1, (str(self),))`."""

import pytest
import sympy
import sympy.combinatorics
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.combinatorics as _bela_sympy_combinatorics  # noqa: F401 - load the submodule

PERMS = [
    "Permutation(0, 3)",
    "Permutation(1, 3)",
    "Permutation(3)(0, 1)",
    "Permutation(0, 1, 3)",
    "Permutation(3)",
    "Permutation([2, 0, 1])",
    "Cycle(0, 2)",
]


def namespace(module):
    ns = vars(module).copy()
    ns.update(
        {
            n: getattr(module.combinatorics, n)
            for n in ("Permutation", "Cycle", "SymmetricGroup")
        }
    )
    return ns


@pytest.mark.parametrize(
    "src",
    [
        *(f"default_sort_key({p})" for p in PERMS),
        *(f"{p}.sort_key()" for p in PERMS[:-1]),
        "sstr(set([" + ", ".join(PERMS[:-1]) + "]))",
        "sorted([" + ", ".join(PERMS[:-1]) + "], key=default_sort_key)",
        "sstr(SymmetricGroup(4).conjugacy_classes())",
        "sstr(FiniteSet(Permutation(0, 3), Permutation(1, 3)))",
    ],
)
def test_permutation_sort_key(src):
    def run(module):
        try:
            return str(eval(src, namespace(module)))
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
