"""The TensorFlow and PyTorch code printers against SymPy's: the same
code (and imports), or the same exception."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _cases(M):
    x, y, z = M.symbols("x y z")
    n = M.Symbol("n", integer=True)
    A = M.MatrixSymbol("A", 3, 3)
    B = M.MatrixSymbol("B", 3, 3)
    C = M.MatrixSymbol("C", 2, 3)
    D = M.MatrixSymbol("D", n, n)
    E = M.MatrixSymbol("E", 1, 3)
    F = M.MatrixSymbol("F", 1, 3)
    G = M.MatrixSymbol("G", 1, 3)
    return {
        "abs": M.Abs(x),
        "sign": M.sign(x),
        "ceiling": M.ceiling(x),
        "floor": M.floor(x),
        "log": M.log(x),
        "exp": M.exp(x),
        "trig": M.sin(x) + M.cos(y) * M.tan(z),
        "trig-sum": M.sin(x) + M.cos(y),
        "inverse-trig": M.asin(x) + M.acos(y) + M.atan(z),
        "atan2": M.atan2(y, x),
        "hyperbolic": M.sinh(x) * M.cosh(y) - M.tanh(z),
        "inverse-hyperbolic": M.asinh(x) + M.acosh(y) + M.atanh(z),
        "re": M.re(x),
        "im": M.im(x),
        "arg": M.arg(x),
        "erf": M.erf(x),
        "loggamma": M.loggamma(x),
        "gamma": M.gamma(x),
        "polygamma0": M.polygamma(0, x),
        "polygamma1": M.polygamma(1, x),
        "heaviside": M.Heaviside(x),
        "heaviside-h0": M.Heaviside(x, 1),
        "conjugate": M.conjugate(x),
        "I": M.I * x + 2,
        "besselj": M.besselj(x, y),
        "zeta": M.zeta(x),
        "undefined": M.Function("f")(x),
        "eq": M.Eq(x, y),
        "ne": M.Ne(x, y),
        "gt": M.Gt(x, y),
        "lt": M.Lt(x, y),
        "ge": M.Ge(x, y),
        "le": M.Le(x, y),
        "and": M.And(x > 1, y < 2),
        "and3": M.And(x > 1, y < 2, z > 0),
        "or": M.Or(x > 1, y < 2),
        "not": M.Not(x > 1),
        "max": M.Max(x, y, 2),
        "min": M.Min(x, y),
        "pow": x**4,
        "pow-symbolic": x**y,
        "sqrt": M.sqrt(x),
        "inv-sqrt": 1 / M.sqrt(x),
        "recip": 1 / x,
        "pow-rational": x ** M.Rational(3, 2),
        "add-mul": 2 * x * y - 3 * z + 1,
        "rational": M.Rational(1, 3) * x,
        "float": M.Float(2.5) * x,
        "pi": M.pi * x,
        "E": M.E,
        "oo": M.oo,
        "nan": M.nan,
        "piecewise1": M.Piecewise((x, x > 0)),
        "piecewise2": M.Piecewise((x, x > 0), (y, True)),
        "piecewise3": M.Piecewise((x, x > 0), (y, y > 0), (z, True)),
        "piecewise-nested": M.Piecewise((M.sin(x), x < 1), (x**2, y > 2)),
        "derivative": M.Derivative(M.sin(x), x),
        "derivative2": M.Derivative(M.sin(x), (x, 2)),
        "derivative-mixed": M.Derivative(x * y**2, x, y),
        "derivative-mixed2": M.Derivative(x * y**2, (x, 2), y, x),
        "derivative-symbolic": M.Derivative(M.sin(x), (x, n)),
        "matrix-constant": M.eye(3),
        "matrix-variable": M.Matrix([[x, M.sin(y)], [M.exp(z), -1]]),
        "immutable-matrix": M.ImmutableMatrix([[1, 2], [3, 4]]),
        "matrix-row": M.Matrix([[1, x]]),
        "matsym": A,
        "matadd": A + B,
        "matadd3": A + B + 2 * A,
        "matmul": A * B,
        "matmul4": A * B * A * B,
        "matmul-scalar": 2 * A * B,
        "matmul-symbolic-scalar": x * A * B,
        "matmul-add-scalar": (x + 1) * A,
        "matpow": A**3,
        "matpow-symbolic": A**n,
        "hadamard": M.HadamardProduct(A, B),
        "trace": M.Trace(A),
        "det": M.Determinant(A),
        "inverse": M.Inverse(A),
        "transpose": A.T,
        "transpose-rect": C.T,
        "transpose-symbolic": D.T,
        "identity": M.Identity(3),
        "identity-symbolic": M.Identity(n),
        "zero-matrix": M.ZeroMatrix(2, 3),
        "one-matrix": M.OneMatrix(2, 3),
        "matrix-element": E[0, 0],
        "matrix-element-scaled": 3 * E[0, 0],
        "matrix-element-sub": G[0, 0].subs(G, E - F),
        "mod": M.Mod(x, y),
        "sum": M.Sum(x, (x, 1, n)),
        "kronecker": M.KroneckerDelta(x, y),
    }


def _modules(M):
    tf = import_module(M.__name__ + ".printing.tensorflow")
    pt = import_module(M.__name__ + ".printing.pytorch")
    return tf, pt


def _printers(M):
    tf, pt = _modules(M)
    return {
        "tensorflow": lambda e: tf.tensorflow_code(e),
        "tensorflow-1.13": lambda e: tf.tensorflow_code(e, tensorflow_version="1.13"),
        "tensorflow-0.9": lambda e: tf.tensorflow_code(e, tensorflow_version="0.9"),
        "tensorflow-rc": lambda e: tf.tensorflow_code(e, tensorflow_version="2.0rc1"),
        "tensorflow-short": lambda e: tf.TensorflowPrinter(
            {"fully_qualified_modules": False}
        ).doprint(e),
        "tensorflow-lax": lambda e: tf.TensorflowPrinter({"strict": False}).doprint(e),
        "torch": lambda e: pt.torch_code(e),
        "torch-grad": lambda e: pt.torch_code(
            e, requires_grad=True, dtype="torch.float32"
        ),
        "torch-short": lambda e: pt.TorchPrinter(
            {"fully_qualified_modules": False}
        ).doprint(e),
        "torch-lax": lambda e: pt.TorchPrinter({"strict": False}).doprint(e),
    }


def _run(M, printer, case, errors=None):
    try:
        return _printers(M)[printer](_cases(M)[case])
    except Exception as ex:  # noqa: BLE001 - compared with SymPy's
        if errors is not None:
            errors.append(ex)
        return type(ex).__name__


def _sympy_expected(reference, case, compute):
    """SymPy's result of ``compute(errors)``, cached unless it raised
    (an exception name, which the reference cache must not keep)."""
    errors = []
    return reference.expected_value(
        case, lambda: compute(errors), lambda _: bool(errors)
    )


@pytest.mark.parametrize("case", sorted(_cases(sympy)))
@pytest.mark.parametrize("printer", sorted(_printers(sympy)))
def test_same_code(printer, case, sympy_reference):
    key = ("code", printer, case)
    got = sympy_reference.measure("sympy_bela", key, lambda: _run(sympy_bela, printer, case))
    assert got == _sympy_expected(
        sympy_reference, key, lambda errors: _run(sympy, printer, case, errors)
    )


def _imports(M, cls_name, case, errors=None):
    tf, pt = _modules(M)
    cls = getattr(tf, cls_name, None) or getattr(pt, cls_name)
    p = cls()
    try:
        out = p.doprint(_cases(M)[case])
    except Exception as ex:  # noqa: BLE001 - compared with SymPy's
        if errors is not None:
            errors.append(ex)
        out = type(ex).__name__
    return out, {k: sorted(v) for k, v in p.module_imports.items()}


@pytest.mark.parametrize(
    "case", ["trig", "matmul4", "transpose", "piecewise3", "derivative"]
)
@pytest.mark.parametrize("cls", ["TensorflowPrinter", "TorchPrinter"])
def test_module_imports(cls, case, sympy_reference):
    key = ("imports", cls, case)
    got = sympy_reference.measure("sympy_bela", key, lambda: _imports(sympy_bela, cls, case))
    assert got == _sympy_expected(
        sympy_reference, key, lambda errors: _imports(sympy, cls, case, errors)
    )


@pytest.mark.parametrize("cls", ["TensorflowPrinter", "TorchPrinter"])
def test_class_attributes(cls):
    def attrs(M):
        tf, pt = _modules(M)
        c = getattr(tf, cls, None) or getattr(pt, cls)
        p = c()
        names = ["printmethod", "language", "_module", "_einsum", "_add", "_transpose"]
        out = {n: getattr(c, n) for n in names}
        out["settings"] = dict(p._settings)
        for n in ["tensorflow_version", "torch_version", "requires_grad", "dtype"]:
            out[n] = getattr(p, n, "missing")
        return out

    assert attrs(sympy_bela) == attrs(sympy)


@pytest.mark.parametrize("cls", ["TensorflowPrinter", "TorchPrinter"])
@pytest.mark.parametrize("target", ["add", "pow", "piecewise", "matrix"])
def test_assign_to(cls, target):
    # Not the products and functions: `ArrayPrinter._print_Assignment`
    # converts those to array expressions, which bela doesn't have.
    def run(M):
        x, y = M.symbols("x y")
        tf, pt = _modules(M)
        p = getattr(tf, cls, None) or getattr(pt, cls)
        expr, to = x + 1, y
        if target == "pow":
            expr = x**2
        if target == "piecewise":
            expr = M.Piecewise((x, x > 0), (1, True))
        if target == "matrix":
            expr, to = M.Matrix([[x, 1]]), M.MatrixSymbol("A", 1, 2)
        try:
            return p().doprint(expr, assign_to=to)
        except Exception as ex:  # noqa: BLE001 - compared with SymPy's
            return type(ex).__name__

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "name,method",
    [("torch_code", "_torchcode"), ("tensorflow_code", "_tensorflowcode")],
)
def test_foreign_printmethod_is_preserved(name, method):
    home = "pytorch" if name == "torch_code" else "tensorflow"
    custom = type(
        "Custom", (sympy_bela.AtomicExpr,), {method: lambda self, printer: "custom tensor"}
    )
    operation = getattr(import_module("sympy_bela.sympy.printing." + home), name)
    assert operation(custom()) == "custom tensor"


@pytest.mark.parametrize("name", ["torch_code", "tensorflow_code"])
def test_unknown_keyword_is_not_silently_ignored(name):
    home = "pytorch" if name == "torch_code" else "tensorflow"
    errors = []
    for lib in (sympy, sympy_bela):
        operation = getattr(import_module(lib.__name__ + ".printing." + home), name)
        with pytest.raises(TypeError) as caught:
            operation(lib.Symbol("x"), unknown=True)
        errors.append(str(caught.value))
    assert errors[0] == errors[1]
