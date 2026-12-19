"""Optional Fortran arguments must retain their positions and array values."""

import shutil
import subprocess

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.codegen.ast import FunctionCall, none
from sympy_bela.sympy.codegen.fnodes import lbound, reshape, shape, size, ubound
from sympy_bela.sympy.printing.codeprinter import PrintMethodNotImplementedError


@pytest.mark.parametrize(
    ("pad_given", "order_given"),
    [(False, False), (True, False), (False, True), (True, True)],
)
def test_reshape_preserves_every_optional_argument_in_legacy_call_ast(
    pad_given, order_given
):
    array, dims, pad, order = s.symbols("array dims pad order")
    call = reshape(
        array, dims, pad if pad_given else None, order if order_given else None
    )
    expected = [array, dims]
    if pad_given or order_given:
        expected.append(pad if pad_given else none)
    if order_given:
        expected.append(order)
    assert isinstance(call, FunctionCall)
    assert call.function_args == s.Tuple(*expected)
    assert call.func(*call.args) == call
    code = s.fcode(call, source_format="free")
    assert "None" not in code
    assert ("order=order" in code) == (order_given and not pad_given)


@pytest.mark.parametrize("constructor", [lbound, ubound, size])
@pytest.mark.parametrize("dim", [None, 1])
def test_kind_without_dimension_is_not_misinterpreted_as_dimension(constructor, dim):
    array = s.Symbol("array")
    call = constructor(array, dim=dim, kind=8)
    expected = (array, none if dim is None else s.S.One, s.Integer(8))
    assert call.function_args == s.Tuple(*expected)
    code = s.fcode(call, source_format="free")
    assert (
        code == f"{constructor.__name__}(array, kind=8)"
        if dim is None
        else code == f"{constructor.__name__}(array, 1, 8)"
    )


@pytest.mark.parametrize("value", [0, False])
def test_explicit_falsy_values_are_not_treated_as_missing(value):
    array, dims = s.symbols("array dims")
    assert reshape(array, dims, pad=value).function_args == s.Tuple(array, dims, value)
    assert size(array, dim=value).function_args == s.Tuple(array, value)


def test_omitted_none_token_and_substitution_keep_the_correct_optional_position():
    array, dims, order, replacement = s.symbols("array dims order replacement")
    call = reshape(array, dims, none, order)
    assert (
        s.fcode(call.subs(order, replacement), source_format="free")
        == "reshape(array, dims, order=replacement)"
    )
    assert (
        s.fcode(reshape(array, dims, none, none), source_format="free")
        == "reshape(array, dims)"
    )
    assert (
        s.fcode(
            FunctionCall("RESHAPE", (array, dims, none, order)), source_format="free"
        )
        == "RESHAPE(array, dims, order=order)"
    )


def test_strings_inside_array_arguments_stay_symbolic_and_substitutable():
    array, n = s.symbols("array n")
    call = reshape(array, ["2*n", "3"], order=[2, 1])
    assert s.fcode(call.subs(n, 1), standard=2008, source_format="free") == (
        "reshape(array, [2, 3], order=[2, 1])"
    )


def test_missing_required_and_unknown_function_arguments_are_not_silently_removed():
    array, dims, order = s.symbols("array dims order")
    for call in (
        FunctionCall("unknown", (array, none, order)),
        FunctionCall("reshape", (none, dims, array)),
    ):
        with pytest.raises(PrintMethodNotImplementedError, match="NoneToken"):
            s.fcode(call, source_format="free")


@pytest.mark.parametrize("standard", [95, 2008])
def test_compiled_intrinsic_values_and_integer_kinds(tmp_path, standard):
    compiler = shutil.which("gfortran")
    if compiler is None:
        pytest.skip("gfortran is not installed")
    array, short, dims, pad, order = s.symbols("array short dims pad order")
    cases = [
        (reshape(array, dims), [1, 2, 3, 4, 5, 6]),
        (reshape(array, dims, order=order), [1, 4, 2, 5, 3, 6]),
        (reshape(short, dims, pad=pad), [1, 2, 7, 8, 7, 8]),
        (reshape(short, dims, pad=pad, order=order), [1, 8, 2, 7, 7, 8]),
        (reshape(array, [2, 3], order=[2, 1]), [1, 4, 2, 5, 3, 6]),
        (reshape(array, s.Tuple(2, 3), order=s.Tuple(2, 1)), [1, 4, 2, 5, 3, 6]),
        (reshape([1, 2], [2, 3], pad=[7, 8]), [1, 2, 7, 8, 7, 8]),
    ]
    source = [
        "program verify",
        "implicit none",
        "integer :: array(6) = (/1,2,3,4,5,6/), short(2) = (/1,2/)",
        "integer :: dims(2) = (/2,3/), pad(2) = (/7,8/), order(2) = (/2,1/)",
    ]
    expected = []
    for expression, values in cases:
        source.append(
            "print *, " + s.fcode(expression, standard=standard, source_format="free")
        )
        expected.extend(values)
    for constructor in (lbound, ubound, size, shape) if standard >= 2003 else ():
        for dimension in (None, 1) if constructor is not shape else (None,):
            call = (
                constructor(array, kind=8)
                if dimension is None
                else constructor(array, dim=dimension, kind=8)
            )
            kind = FunctionCall("kind", (call,))
            source.append(
                "print *, " + s.fcode(kind, standard=standard, source_format="free")
            )
            expected.append(8)
    source.append("end program verify")
    path = tmp_path / "intrinsics.f90"
    binary = tmp_path / "intrinsics.exe"
    path.write_text("\n".join(source) + "\n")
    subprocess.run(
        [compiler, f"-std=f{standard}", str(path), "-o", str(binary)],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    result = subprocess.run(
        [str(binary)], check=True, capture_output=True, text=True, timeout=10
    )
    assert list(map(int, result.stdout.split())) == expected
