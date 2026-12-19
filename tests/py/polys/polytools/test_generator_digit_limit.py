"""Generator sorting's implicit str() follows the host's live digit limit."""

import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

LIMITS = (0, 640, 4300, 0, 4300)


def outcomes(module, n, mode):
    previous = sys.get_int_max_str_digits()
    try:
        # Reuse the same expression and memoized generator key across changes.
        value = module.log(module.factorial(n))
        rows = []
        for limit in LIMITS:
            sys.set_int_max_str_digits(limit)
            try:
                expression = value + module.Symbol("x") if mode == "multiple" else value
                options = {"sort": "x"} if mode == "explicit_order" else {}
                result = module.cancel(expression, **options)
            except Exception as error:  # noqa: BLE001 - compare the error
                rows.append(["err", type(error).__name__, str(error)])
            else:
                # Do not count an exception from serialization as one from cancel.
                sys.set_int_max_str_digits(0)
                try:
                    rows.append(["ok", module.srepr(result)])
                finally:
                    sys.set_int_max_str_digits(limit)
        return rows
    finally:
        sys.set_int_max_str_digits(previous)


@pytest.mark.parametrize("n", [100, 1000, 2000, 3124])
@pytest.mark.parametrize("mode", ["single", "multiple", "explicit_order"])
def test_generator_digit_limit_and_cache(n, mode, stored_sympy_reference):
    expected = stored_sympy_reference(
        "cancel(log(factorial(n))) or cancel(log(factorial(n)) + x), "
        "with the selected generator mode across live digit-limit changes",
        {"n": n, "mode": mode, "limits": LIMITS},
        lambda: outcomes(sympy, n, mode),
    )
    assert outcomes(sympy_bela, n, mode) == expected
