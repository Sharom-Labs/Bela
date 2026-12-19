"""EXRAW charpoly factors use structural ordering (#28805), unlike CC."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "matrix_class",
    [
        "Matrix",
        "ImmutableMatrix",
        "SparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize(
    "entries",
    [
        "[[x,tan(x)],[0,0]]",
        "[[x,sin(x)],[0,1]]",
        "[[x,exp(x)],[0,y]]",
        "[[x,tan(x)],[0,x]]",
        "[[x,tan(x)],[1,0]]",
        "[[0,tan(x)],[0,0]]",
        "[[p,tan(p)],[0,0]]",
        "[[n,tan(n)],[0,0]]",
        "[[r,tan(r)],[0,0]]",
        "[[x,sin(y)],[0,0]]",
        "[[x,tan(x),0],[1,0,0],[0,0,0]]",
        "[[x,tan(x),0],[0,x,0],[0,0,0]]",
    ],
)
def test_charpoly_raw_factor_comparisons(matrix_class, entries):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            p=module.Symbol("p", positive=True),
            n=module.Symbol("n", negative=True),
            r=module.Symbol("r", real=True),
            lamda=module.Symbol("lamda"),
        )
        try:
            return "ok", module.srepr(
                eval(f"{matrix_class}({entries}).charpoly(lamda).as_expr()", ns)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = run(sympy)
    adopted = {
        "[[x,tan(x)],[0,0]]": "lamda**2 - lamda*x",
        "[[x,sin(x)],[0,1]]": "lamda**2 + lamda*(-x - 1) + x",
        "[[x,exp(x)],[0,y]]": "lamda**2 + lamda*(-x - y) + x*y",
        "[[r,tan(r)],[0,0]]": "lamda**2 - lamda*r",
    }
    if entries in adopted:
        assert expected == ("err", "TypeError")  # 1.14's invalid ordering
        ns = public(sympy_bela)
        ns.update(
            lamda=sympy_bela.Symbol("lamda"),
            x=sympy_bela.Symbol("x"),
            y=sympy_bela.Symbol("y"),
            r=sympy_bela.Symbol("r", real=True),
        )
        expected = ("ok", sympy_bela.srepr(eval(adopted[entries], ns)))
    assert run(sympy_bela) == expected, (matrix_class, entries)


@pytest.mark.parametrize(
    "source",
    [
        "Matrix([[x,tan(x)],[0,0]]).to_DM().charpoly()",
        "Matrix([[x,tan(x)],[0,0]]).to_DM().charpoly_factor_blocks()",
        "Matrix([[x,tan(x)],[0,0]]).to_DM().charpoly_factor_list()",
    ],
)
def test_domain_matrix_raw_factor_comparisons(source):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy) == ("err", "TypeError")
    # #28805: sorting EXRAW factors no longer compares raw relations.
    x = sympy_bela.Symbol("x")
    expected = {
        "charpoly": ("ok", sympy_bela.srepr([sympy_bela.S.One, -x, sympy_bela.S.Zero])),
        "charpoly_factor_blocks": (
            "ok",
            sympy_bela.srepr([([sympy_bela.S.One, sympy_bela.S.Zero], 1), ([sympy_bela.S.One, -x], 1)]),
        ),
        "charpoly_factor_list": ("err", "DomainError"),
    }
    method = source.split(".")[-1][:-2]
    assert run(sympy_bela) == expected[method], source
