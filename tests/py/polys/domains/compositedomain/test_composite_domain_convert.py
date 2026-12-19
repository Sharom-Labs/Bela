"""``Domain.convert`` of a SymPy expression into ``K[gens]`` or ``K(gens)``:
a ``ValueError`` from ``from_sympy`` (an expression the ring can't rebuild,
such as an assumption-bearing ``k`` against the plain ``k`` a domain string
names) ends as ``CoercionFailed``; ``FracField.from_expr`` over ``ZZ``
retries a ground element over ``QQ``, so a Float becomes a fraction."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome


def outcome(module, source):
    ns = public(module)
    for name, kw in [
        ("x", {}),
        ("y", {}),
        ("k", {"integer": True}),
        ("p", {"positive": True}),
        ("c", {}),
    ]:
        ns[name] = module.Symbol(name, **kw)
    try:
        return (
            module.srepr(eval(source, ns).as_expr())
            + " "
            + str(eval(source, ns).domain)
        )
    except Exception as error:  # noqa: BLE001 - compare the error
        return f"ERR {type(error).__name__}"


@pytest.mark.parametrize(
    "source",
    [
        "Poly(Float('2.5')*x**2 + k*x, x, domain='RR[k]')",
        "Poly(Float('2.5')*x**2 + p*x, x, domain='RR[p]')",
        "Poly(x**2 + k*x, x, domain='QQ[k]')",
        "Poly(x**2 + k*x, x, domain='ZZ(k)')",
        "Poly(x**2 + k*x, x, domain='RR[k,y]')",
        "Poly(Float('2.5')*x**2 + c*x, x, domain='RR[c]')",
        "Poly(Float('2.5')*x**2 + c*x, x, domain='ZZ(c)')",
        "Poly(Float('2.5')*x, x, domain='ZZ(c)')",
        "Poly(Float('0.1')*x + c, x, domain='ZZ(c)')",
        "Poly(Float('2.0')*x + c, x, domain='ZZ(c)')",
        "Poly(x/3 + Float('2.5')/c, x, domain='ZZ(c)')",
        "Poly(Float('2.5')*x + c, x, domain='QQ(c)')",
        "Poly(Float('2.5')*x + c, x, domain='ZZ[c]')",
        "Poly(Float('2.5')*x**2 + k*x, x, domain=RR[k])",
        "Poly(Float('2.5')*x**2 + k*x, x, domain=ZZ.frac_field(k))",
    ],
)
def test_composite_domain_convert(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    assert outcome(sympy_bela, source) == expected
