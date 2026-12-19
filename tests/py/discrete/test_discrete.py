"""sympy.discrete (transforms, convolutions, recurrences) against SymPy on
random and handpicked sequences."""

import json
import random
from pathlib import Path

import pytest
import sympy
import sympy.discrete.convolutions
import sympy.discrete.recurrences
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.discrete.convolutions as _bela_sympy_discrete_convolutions  # noqa: F401 - load the submodule
import sympy_bela.sympy.discrete.recurrences as _bela_sympy_discrete_recurrences  # noqa: F401 - load the submodule
from core_adoption_expectations import adopted_expected
from module_namespace import public

CONVOLUTION_ADOPTIONS = json.loads(
    Path(__file__).with_name("convolution_master_adoptions.json").read_text()
)["adoptions"]

PRIME = 3 * 2**18 + 1  # NTT-friendly

FUNCS = [
    "fft", "ifft", "fwht", "ifwht", "mobius_transform", "inverse_mobius_transform",
    "mobius_transform_sup", "ntt", "intt", "convolution", "convolution_cyclic",
    "convolution_dyadic", "convolution_subset", "convolution_ntt", "covering_product",
    "intersecting_product", "linrec", "fft_dps",
]  # fmt: skip


def gen(rng, kind):
    """A random sequence of the given kind, as source text."""
    n = rng.randint(0, 6)
    pick = {
        "int": lambda: str(rng.randint(-9, 9)),
        "rat": lambda: rng.choice(
            [
                str(rng.randint(-9, 9)),
                f"Rational({rng.randint(-9, 9)}, {rng.randint(1, 5)})",
            ]
        ),
        "sym": lambda: rng.choice(
            ["x", "y", "2*x", "x + 1", "3", "Rational(1, 2)", "x*y"]
        ),
        "num": lambda: rng.choice(["1", "sqrt(2)", "I", "Rational(2, 3)", "-4", "pi"]),
    }[kind]
    return "[" + ", ".join(pick() for _ in range(n)) + "]"


def cases():
    rng = random.Random(7)
    out = []
    for _ in range(300):
        f = rng.choice(FUNCS)
        if f in ("fft", "ifft", "fft_dps"):
            out.append(
                f"{f}({gen(rng, 'num')})"
                if f != "fft_dps"
                else f"fft({gen(rng, 'num')}, dps=10)"
            )
        elif f in ("ntt", "intt"):
            out.append(f"{f}({gen(rng, 'int')}, {PRIME})")
        elif f == "mobius_transform_sup":
            out.append(f"mobius_transform({gen(rng, 'sym')}, subset=False)")
        elif f in ("fwht", "ifwht", "mobius_transform", "inverse_mobius_transform"):
            out.append(f"{f}({gen(rng, 'sym')})")
        elif f == "convolution":
            out.append(
                f"convolution({gen(rng, rng.choice(['int', 'rat', 'sym']))}, {gen(rng, rng.choice(['int', 'rat', 'sym']))})"
            )
        elif f == "convolution_cyclic":
            out.append(
                f"convolution({gen(rng, 'rat')}, {gen(rng, 'rat')}, cycle={rng.randint(0, 4)})"
            )
        elif f == "convolution_dyadic":
            out.append(
                f"convolution({gen(rng, 'sym')}, {gen(rng, 'sym')}, dyadic=True)"
            )
        elif f == "convolution_ntt":
            out.append(
                f"convolution({gen(rng, 'int')}, {gen(rng, 'int')}, prime={PRIME})"
            )
        elif f == "convolution_subset":
            out.append(f"convolution_subset({gen(rng, 'sym')}, {gen(rng, 'sym')})")
        elif f in ("covering_product", "intersecting_product"):
            out.append(f"{f}({gen(rng, 'sym')}, {gen(rng, 'sym')})")
        else:
            coeffs = gen(rng, "sym")
            out.append(
                f"linrec({coeffs}, {gen(rng, 'sym')[:-1].split(',')[0] + ']' if coeffs != '[]' else '[]'}, {rng.randint(0, 30)})"
            )
    return out


CASES = sorted(set(cases())) + [
    "fft([1, 2, 3])",
    "ntt([1, 2, 3, 4], 17)",
    "ntt([1, 2], 7)",
    "ntt([1, 2], 10)",
    "convolution([1, 2], [3], cycle=-1)",
    "convolution([1], [2], dps=3, prime=17)",
    "linrec([1, 1], [1, 1], 20)",
    "linrec([1, 1], [1, 1, 1], 2)",
    "linrec([1], [1], -1)",
    "fft([x])",
    "fft([x, 1])",
]


def run(M, src):
    ns = public(M, "__")
    ns.update(vars(M.discrete.convolutions))
    ns.update(vars(M.discrete.recurrences))
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(r, list):
        return [v if isinstance(v, int) else M.srepr(v) for v in r]
    return M.srepr(r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    expected = adopted_expected(CONVOLUTION_ADOPTIONS, src, run(sympy, src))
    assert run(sympy_bela, src) == expected
