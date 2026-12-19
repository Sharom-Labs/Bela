"""Native AGCA values and their adapters retain rings and engine data."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela import _sympy_bela


def result(function):
    try:
        return str(function())
    except _sympy_bela.NativeCallError as error:
        return error.args
    except Exception as error:  # noqa: BLE001 - compare exception class and message
        return type(error).__name__, str(error)


@pytest.mark.parametrize("order", ["grevlex", "lex", "ilex", "igrlex"])
@pytest.mark.parametrize("ground", ["QQ", "QQ<sqrt(2)>", "GF(5)"])
def test_native_constructors(order, ground):
    def run(library):
        from_domain = importlib.import_module(
            f"{library.__name__}.polys.polyoptions"
        ).Domain.preprocess
        x, y = library.symbols("x y")
        ring = from_domain(ground).old_poly_ring(x, y, order=order)
        free = ring.free_module(2)
        ideal = ring.ideal(x**2, y**2)
        quotient = ring.quotient_ring(ideal)
        qfree = quotient.free_module(2)
        # Exercise the returned native data, not only its string.
        return (
            str(free),
            str(ideal),
            str(quotient),
            str(qfree),
            str(free.convert([x, y])),
            str(ideal.reduce_element(ring.convert(x**3 + y))),
            str(qfree.convert([x**3, y])),
        )

    assert run(sympy_bela) == run(sympy)


def test_returned_modules_keep_their_native_classes():
    from sympy_bela.sympy.polys.agca.modules import (
        FreeModulePolyRing,
        FreeModuleQuotientRing,
    )

    x = sympy_bela.Symbol("x")
    ring = sympy_bela.QQ.old_poly_ring(x)
    module = ring.free_module(2)
    assert isinstance(module, FreeModulePolyRing)
    quotient = ring.quotient_ring(ring.ideal(x**2))
    qmodule = quotient.free_module(2)
    assert isinstance(qmodule, FreeModuleQuotientRing)
    assert qmodule.rank == 2
    assert qmodule.ring == quotient
    assert module.ring == ring


def test_native_module_and_ideal_sympify_errors_match_the_source():
    def run(library):
        x = library.Symbol("x")
        ring = library.QQ.old_poly_ring(x)
        objects = [ring.free_module(2), ring.ideal(x)]
        return [result(lambda v=v: library.sympify(v)) for v in objects]

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("override", ["class", "instance", "printmethod"])
def test_dense_fraction_fast_path_preserves_overrides(monkeypatch, override):
    def run(library):
        printer_type = importlib.import_module(
            f"{library.__name__}.printing.str"
        ).StrPrinter
        x = library.Symbol("x")
        fraction = library.QQ.old_poly_ring(x, order="ilex").convert(x / (1 + x))
        if override == "class":
            monkeypatch.setattr(
                printer_type, "_print_DMF", lambda self, value: "custom"
            )
            return library.sstr(fraction)
        if override == "printmethod":
            monkeypatch.setattr(
                type(fraction),
                "_sympystr",
                lambda self, printer: "custom",
                raising=False,
            )
            return library.sstr(fraction)
        printer = printer_type()
        printer._print = lambda value: "custom"
        return printer._print_DMF(fraction)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("coefficient", [False, True])
def test_dense_fraction_fast_path_keeps_data_printmethods(monkeypatch, coefficient):
    def run(library):
        x = library.Symbol("x")
        fraction = library.QQ.old_poly_ring(x, order="ilex").convert(x / (1 + x))
        cls = type(library.QQ.one) if coefficient else type(library.QQ)
        monkeypatch.setattr(
            cls, "_sympystr", lambda self, printer: "custom", raising=False
        )
        return library.sstr(fraction)

    assert run(sympy_bela) == run(sympy)
