"""Gaussian domains' ground domains, and rational ground elements in
fraction fields over integer rings."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "domain, source",
    [
        (domain, source)
        for domain in ("ZZ", "ZZ_I")
        for source in ("Rational(-21,10)*x", "Rational(3,7)", "x/3+Rational(1,2)")
    ]
    + [("ZZ_I", source) for source in ("(3-2*I)/7", "x/3+I/2", "(x+I)/(2*x-3)")],
)
def test_ground_fraction_conversion(domain, source):
    def run(module):
        x = module.Symbol("x")
        field = getattr(module, domain).frac_field(x)
        ns = {"x": x, "I": module.I, "Rational": module.Rational}
        try:
            value = field.from_sympy(eval(source, ns))
            return module.srepr(field.to_sympy(value))
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
@pytest.mark.parametrize("gaussian,ground", [("ZZ_I", "ZZ"), ("QQ_I", "QQ")])
def test_gaussian_ground_domain_is_canonical(lib, gaussian, ground):
    import pickle

    domain = getattr(lib, gaussian)
    base = getattr(lib, ground)
    assert domain.dom is base
    assert type(domain).dom is base
    assert type(domain)().dom is base
    assert str(domain.dom) == repr(domain.dom) == ground
    assert domain.mod.dom == base
    for protocol in range(pickle.HIGHEST_PROTOCOL + 1):
        restored = pickle.loads(pickle.dumps(domain, protocol=protocol))
        assert restored.dom is base
