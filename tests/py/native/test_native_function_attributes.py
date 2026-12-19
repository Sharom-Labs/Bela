"""Private native-function transport names must not leak in attribute errors."""

import pytest


@pytest.mark.parametrize("name", ["generators", "missing", "with'quote", "α"])
def test_missing_function_attribute(name):
    import sympy
    import sympy_bela.sympy as sympy_bela

    errors = []
    for root in [sympy, sympy_bela]:
        function = root.symbols
        with pytest.raises(AttributeError) as caught:
            getattr(function, name)
        error = caught.value
        assert error.name == name
        assert error.obj is function
        errors.append(str(error))
        marker = object()
        assert getattr(function, name, marker) is marker
    assert errors[0] == errors[1]
