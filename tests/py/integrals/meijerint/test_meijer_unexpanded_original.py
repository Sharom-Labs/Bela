"""Order reduction must not rewrite a G when its expansion gives up."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "meijerg([], [S.Half], [-S.Half,-S.Half,S.Half], [], x)",
        "meijerg([], [a], [a,b,b], [], x)",
        "meijerg([], [a,c], [a,c,b,b], [], x)",
        "meijerg([1-a,1-b,1-b], [], [], [1-a], x)",
        # Empty residue sums still need the inverse-side expansion.
        "meijerg([1], [], [], [0], x)",
        "meijerg([1,1], [], [], [0,0], x)",
        "meijerg([0,1,1], [], [], [-1,0,0], x)",
        # Reduction is still used when it actually gives a closed expansion.
        "meijerg([], [a], [a,b], [], x)",
        "meijerg([], [], [b], [], x)",
    ],
)
def test_keep_original_when_expansion_fails(source):
    def run(module):
        ns = public(module)
        ns.update(zip(("x", "a", "b", "c"), module.symbols("x a b c")))
        return module.srepr(module.hyperexpand(eval(source, ns)))

    assert run(sympy_bela) == run(sympy), source
