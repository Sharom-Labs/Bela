"""The reference runner must not consume a static method's first datum."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
from types import SimpleNamespace

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.fixture(scope="module")
def generator():
    root = Path(__file__).resolve().parents[4]
    sys.path.insert(0, str(root / "just"))
    try:
        spec = importlib.util.spec_from_file_location(
            "_static_case_generator9", root / "just/capi/gen_capi_native_tests.py"
        )
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        yield module
    finally:
        sys.path.remove(str(root / "just"))


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_static_method_keeps_its_first_argument(generator, lib):
    var = SimpleNamespace(
        var=lib.Symbol("x"), upper=(2, 0), upper_from_neg=False, upper_from_eq=False
    )
    assert generator.call(lib, "Boundary.from_upper", [var], {}) == (
        "('Boundary(x <= 2)', 1)"
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_explicit_class_fixture_marker_still_works(generator, lib):
    marker = generator.C("core.expr.ExprBuilder")
    assert (
        generator.call(lib, "ExprBuilder._build_args", [marker, [1, 2]], {}) == "[1, 2]"
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_render_label_raw_text_fixture(generator, lib):
    raw = generator.T
    assert generator.call(
        lib, "render_label", [raw("q0"), {raw("q0"): raw("0")}], {}
    ) == ("$\\left|q0\\right\\rangle=\\left|0\\right\\rangle$")


def test_constructed_array_visitor_has_native_parity(generator):
    from just.native import native_parity

    differences, count, skipped = native_parity.compare_cases(
        {"_ConvertArrayToIndexed.do_convert"}
    )
    assert count == 7 and skipped == 0
    assert differences == []


def test_c_bytes_fixture_is_not_its_string_repr(generator):
    assert (
        generator.c_value(b"\x00\x80\xff")
        == "BYTES_(3, (const uint8_t[]){0, 128, 255})"
    )
    assert generator.c_value(b"") == "BYTES_(0, NULL)"


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_unbound_operation_does_not_call_duck_receivers_own_method(generator, lib):
    receiver = {generator.T("a"): True}
    assert generator.call(lib, "FactKB.__str__", [receiver], {}) == "{\n\ta: True}"


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_unbound_operation_keeps_its_body_error(generator, lib):
    assert generator.call(lib, "FactKB.__str__", [None], {}) == (
        "AttributeError",
        "'NoneType' object has no attribute 'items'",
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_shared_function_fixture_uses_registered_home(generator, lib):
    fixture = generator.ST("get_rank", generator.M("((1, 2), (3, 4))"))
    assert generator.sympy_arg(lib, fixture) == 2


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_unbound_number_symbol_contract_ignores_receiver(generator, lib):
    assert generator.call(lib, "NumberSymbol.approximation", [None, {}], {}) == "None"


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_plain_unbound_body_accepts_keyword_only_case_arguments(generator, lib):
    assert (
        generator.call(lib, "PathwayBase.to_loads", [], {"self": [], "force": {}})
        == "None"
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_plain_unbound_body_reports_missing_arguments_without_a_receiver(
    generator, lib
):
    assert generator.call(lib, "PathwayBase.to_loads", [], {}) == (
        "TypeError",
        "PathwayBase.to_loads() missing 2 required positional arguments: 'self' and 'force'",
    )


@pytest.mark.parametrize("sign", ["", "+", "-"])
def test_signed_float_constructor_uses_typed_expression_codec(generator, sign):
    source = sign + "Float('1.2')"
    value = sympy.sympify(source)
    assert generator.c_value(generator.E(source)) == f"EF_({float(value)!r})"
