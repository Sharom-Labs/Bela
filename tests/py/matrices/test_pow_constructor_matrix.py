"""`Pow(M, e)` of a matrix base is `Pow.__new__`, not `M**e`: past the
exponent rules (`zoo`/`nan` give `nan`, `0` gives `1`, `1` the base, `-1`
of an empty explicit matrix `zoo`) it is `M._eval_power(e)`, an
unevaluated `MatPow` (explicit matrices included) or the special classes'
own (`Identity`, `ZeroMatrix`, `OneMatrix`, `PermutationMatrix`). `sqrt`,
`cbrt` and `root` build it. The committed SymPy answer for
`Pow(ImmutableMatrix([[4]]), S.Half)` is `[[2]]`."""

import warnings

import pytest
import sympy_bela.sympy as sympy_bela
from module_namespace import public

BASES = [
    "ImmutableMatrix([[4]])",
    "ImmutableSparseMatrix([[4]])",
    "Matrix([[4]])",
    "ImmutableMatrix([[1, 2], [3, 4]])",
    "ImmutableMatrix(0, 0, [])",
    "ImmutableMatrix(2, 3, [1, 2, 3, 4, 5, 6])",
    "MatrixSymbol('A', 2, 2)",
    "MatrixSymbol('A', 2, 2).T",
    "MatrixSymbol('B', 2, 3)",
    "Identity(2)",
    "ZeroMatrix(2, 2)",
    "OneMatrix(2, 2)",
    "OneMatrix(1, 1)",
    "PermutationMatrix(Permutation([1, 0, 2]))",
]
EXPONENTS = [
    "S.Half",
    "2",
    "-1",
    "0",
    "1",
    "-2",
    "oo",
    "-oo",
    "zoo",
    "nan",
    "n",
    "1/(x + 1)",
]
FORMS = (
    [f"Pow({b}, {e})" for b in BASES for e in EXPONENTS]
    + [f"{f}({b})" for b in BASES for f in ("sqrt", "cbrt")]
    + [f"root({b}, 3)" for b in BASES]
    + [f"root({b}, 2, 1)" for b in BASES[:3]]
    + [f"Pow({b}, S.Half, evaluate=False)" for b in BASES[:3]]
)


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), n=M.Symbol("n"))
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", FORMS)
def test_same_as_sympy(src, stored_sympy_reference):
    def refresh():
        import sympy

        return run(sympy, src)

    expected = stored_sympy_reference(
        "sympy.srepr(eval(source, sympy exports with x=Symbol('x'), n=Symbol('n')))",
        {"source": src},
        refresh,
    )
    if src in ("Pow(ZeroMatrix(2, 2), n)", "Pow(ZeroMatrix(2, 2), 1/(x + 1))"):
        # The power is the identity for the exponent 0, so it stays a power.
        assert expected == "ZeroMatrix(Integer(2), Integer(2))"
        power = run(sympy_bela, src)
        assert power.startswith("MatPow(ZeroMatrix(Integer(2), Integer(2)), ")
        return
    assert run(sympy_bela, src) == expected
