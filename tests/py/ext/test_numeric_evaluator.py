"""The compiled numeric tape behind symbolic regression (no public entry
point yet: its numeric_function backend name awaits a decision)."""

import pytest
import sympy_bela as _extensions
import sympy_bela._engine_tools
import sympy_bela.sympy as s
from sympy_bela._numeric import compiled_function

np = pytest.importorskip("numpy")


def test_contiguous_broadcast_and_multiple_outputs():
    x, y = s.symbols("x y")
    f = compiled_function((x, y), [s.sin(x + y), (x + y) ** 2])
    a = np.arange(600.0).reshape(2, 300)
    b = np.array([[0.5], [1.5]])
    a.flags.writeable = False
    for other in (b, 2, np.arange(300.0)):
        r, q = f(a, other)
        np.testing.assert_allclose(r, np.sin(a + other), atol=2e-15)
        np.testing.assert_array_equal(q, (a + other) ** 2)
    with pytest.raises(ValueError):
        f(a[:, ::2], 1)
    with pytest.raises(TypeError):
        f(a.astype(np.float32), 1)
    with pytest.raises(ValueError):
        f(a, np.arange(5.0))


def test_complex_mixed_dtype_empty_and_scalar():
    x, y = s.symbols("x y")
    f = compiled_function((x, y), (x + s.I * y) ** 2)
    z = np.array([1 + 2j, 3 - 4j], dtype=np.complex128)
    r = np.array([2.0, 3.0])
    np.testing.assert_array_equal(f(z, r), (z + 1j * r) ** 2)
    np.testing.assert_array_equal(f(r, r), (r + 1j * r) ** 2)
    scalar_array = np.array(2.0)
    scalar_array.flags.writeable = False
    np.testing.assert_array_equal(f(z, scalar_array), (z + 2j) ** 2)
    assert f(np.empty(0), 1).shape == (0,)
    assert f(1, 2).shape == ()
    assert compiled_function((), 7)().item() == 7
    assert compiled_function((x,), [])(r) == ()


def test_native_symbolic_api_and_compat_lambdify_are_separate():
    x = s.Symbol("x")
    p = _extensions._engine_tools.compile_numeric([x], [x + 2])
    assert "void bela_eval_point" in p.emit_c()
    assert "pub fn bela_eval_point" in p.emit_rust()
    assert s.lambdify(x, x + 2, "math")(1) == 3
    assert isinstance(compiled_function(x, x + 2)(1), np.ndarray)
    with pytest.raises(ValueError):
        p._batch(2, [np.array([1.0, 2.0, 3.0])], [np.zeros(2)], False)
