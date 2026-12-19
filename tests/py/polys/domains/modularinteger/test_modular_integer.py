"""GF elements: unary plus, int/bool/str/hash match SymPy, incl. a 90-bit modulus;
GF arithmetic with integral float operands."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("domain", ["GF(7)", "GF(618970019642690137449562111)"])
def test_actual_protocols_match_live_sympy(domain):
    answers = []
    for lib in (sympy, sympy_bela):
        # Construct directly: the pre-existing bela option-string parser is
        # limited to machine-size GF moduli, unlike GF's actual constructor.
        field = lib.GF(int(domain[3:-1]))
        results = []
        for n in (0, -2, 12345678901234567890123456789):
            value = field(n)
            assert +value is value
            results.append((int(value), bool(value), str(value), hash(value)))
        answers.append(results)
    assert answers[0] == answers[1]


@pytest.mark.parametrize("op", ["add", "sub", "mul"])
@pytest.mark.parametrize("number", [2.0, -1.0, 6.0, "1267650600228229401496703205377"])
@pytest.mark.parametrize("reverse", [False, True])
def test_modular_integral_float_source_conversion(op, number, reverse):
    def run(module):
        k = importlib.import_module(module.__name__ + ".polys.domains").GF(5)
        value = module.Float(number, 100) if isinstance(number, str) else number
        a, b = (value, k.one) if reverse else (k.one, value)
        return str(getattr(k, op)(a, b))

    assert run(sympy_bela) == run(sympy)
