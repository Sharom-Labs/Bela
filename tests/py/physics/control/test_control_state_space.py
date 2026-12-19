"""State-space forms, protocols and matrix algorithms against the oracle."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from tests.py.physics.control.test_control_mimo import compare


def system(m, c, s):
    return c.StateSpace(
        m.Matrix([[0, 1], [-2, -3]]),
        m.Matrix([0, 1]),
        m.Matrix([[1, s]]),
        m.Matrix([2]),
    )


@pytest.mark.parametrize(
    "op",
    [
        lambda m, c, s, h: c.StateSpace(),
        lambda m, c, s, h: (
            h.args,
            h.A,
            h.B,
            h.C,
            h.D,
            h.shape,
            h.is_SISO,
            h.is_StateSpace_object,
            h.num_states,
        ),
        lambda m, c, s, h: h.func(*h.args),
        lambda m, c, s, h: h.doit(),
        lambda m, c, s, h: h.simplify(),
        lambda m, c, s, h: h.subs(s, 2),
        lambda m, c, s, h: h.xreplace({s: 2}),
        lambda m, c, s, h: h.evalf(8),
        lambda m, c, s, h: h + h,
        lambda m, c, s, h: h * h,
        lambda m, c, s, h: h - h,
        lambda m, c, s, h: -h,
        lambda m, c, s, h: h.append(h),
        lambda m, c, s, h: h.observability_matrix(),
        lambda m, c, s, h: h.controllability_matrix(),
        lambda m, c, s, h: h.observable_subspace(),
        lambda m, c, s, h: h.controllable_subspace(),
        lambda m, c, s, h: (h.is_observable(), h.is_controllable()),
        lambda m, c, s, h: h.rewrite(c.TransferFunction),
        lambda m, c, s, h: c.StateSpace(m.zeros(2)),
        lambda m, c, s, h: c.StateSpace(m.zeros(2), m.zeros(2, 2), m.zeros(3, 2)),
        lambda m, c, s, h: c.StateSpace(m.zeros(0)),
        lambda m, c, s, h: c.StateSpace(m.zeros(0)).append(h),
        lambda m, c, s, h: c.StateSpace(m.zeros(0)).observability_matrix(),
        lambda m, c, s, h: c.StateSpace(m.zeros(0)).is_controllable(),
        lambda m, c, s, h: c.StateSpace(m.zeros(0)).rewrite(c.TransferFunction),
        lambda m, c, s, h: c.StateSpace([[1]]),
        lambda m, c, s, h: c.StateSpace(m.Matrix([[1, 2]])),
        lambda m, c, s, h: c.StateSpace(m.eye(2), m.ones(1, 1)),
        lambda m, c, s, h: c.StateSpace(m.eye(2), m.ones(2, 1), m.ones(1, 1)),
        lambda m, c, s, h: c.StateSpace(
            m.eye(2), m.ones(2, 1), m.ones(1, 2), m.ones(2, 1)
        ),
        lambda m, c, s, h: c.StateSpace(
            m.eye(2), m.ones(2, 1), m.ones(1, 2), m.ones(1, 2)
        ),
        lambda m, c, s, h: c.StateSpace(m.SparseMatrix([[1]])),
        lambda m, c, s, h: h + c.StateSpace(m.ones(1, 1), m.ones(1, 2)),
        lambda m, c, s, h: h * c.StateSpace(m.ones(1, 1), m.ones(1, 2), m.ones(2, 1)),
        lambda m, c, s, h: h.dsolve(),
        lambda m, c, s, h: h.dsolve(initial_conditions=m.Matrix([1, 2])),
        lambda m, c, s, h: h.dsolve(input_vector=m.Matrix([3])),
        lambda m, c, s, h: h.dsolve(var=1),
        lambda m, c, s, h: h.dsolve(initial_conditions=m.Matrix([1])),
        lambda m, c, s, h: h.dsolve(input_vector=m.Matrix([1, 2])),
    ],
)
def test_operations(op):
    compare(lambda m, c, s, t, a, b: op(m, c, s, system(m, c, s)))


@pytest.mark.parametrize(
    "scalar",
    [
        "int",
        "float",
        "complex",
        "symbol",
        "boolean",
        "integer",
        "rational",
        "expr",
        "list",
    ],
)
@pytest.mark.parametrize("op", ["add", "radd", "sub", "rsub", "mul", "rmul"])
def test_scalar_dispatch(scalar, op):
    def operation(m, c, s, t, a, b):
        h = system(m, c, s)
        v = {
            "int": 2,
            "float": 1.5,
            "complex": complex(1, 2),
            "symbol": s,
            "boolean": True,
            "integer": m.S(2),
            "rational": m.S.Half,
            "expr": s + 1,
            "list": [1],
        }[scalar]
        return getattr(h, "__" + op + "__")(v)

    compare(operation)


@pytest.mark.parametrize("name", ["str", "repr", "srepr", "latex", "ascii", "unicode"])
def test_printing(name):
    def operation(m, c, s, t, a, b):
        h = system(m, c, s)
        if name == "str":
            return str(h)
        if name == "repr":
            return repr(h)
        if name in ("ascii", "unicode"):
            return m.pretty(h, use_unicode=name == "unicode", wrap_line=False)
        return getattr(m, name)(h)

    compare(operation)


@pytest.mark.parametrize(
    "coeffs",
    [
        (1, [1, 2]),
        ([1, 2], [1, 3, 2]),
        ([3, 4], [2, 3, 1]),
        ([0], [1, 2]),
        ([1], [1]),
        ([1, 2, 3], [1, 2]),
    ],
)
def test_companion_conversion(coeffs):
    def operation(m, c, s, t, a, b):
        n, d = coeffs
        n = [n] if isinstance(n, int) else n
        return c.TransferFunction.from_coeff_lists(n, d, s).rewrite(c.StateSpace)

    compare(operation)


@pytest.mark.parametrize("entry", ["step", "sin", "exp"])
def test_forced_dsolve(entry, sympy_reference):
    def operation(m, c, s, t, a, b):
        time = m.Symbol("time")
        h = c.StateSpace(
            m.Matrix([[-1, 1], [-4, -4]]), m.Matrix([0, 4]), m.Matrix([[0, 1]])
        )
        value = {
            "step": 10 * m.Heaviside(time),
            "sin": m.sin(time),
            "exp": m.exp(-time),
        }[entry]
        result = h.dsolve(var=time, input_vector=m.Matrix([value]))
        return result.simplify().expand()

    compare(operation, reference=sympy_reference, case=("forced-dsolve", entry))


@pytest.mark.parametrize("trig", ["sin", "cos"])
def test_manual_flag_across_integral_terms(trig, stored_sympy_reference):
    def integrand(m):
        t = m.Symbol("t")
        f = (
            m.exp(5 * t / 2)
            * m.Heaviside(t)
            * (-7 * m.sin(m.sqrt(7) * t / 2) + 3 * m.sqrt(7) * m.cos(m.sqrt(7) * t / 2))
        )
        if trig == "cos":
            f += m.exp(t) * m.Heaviside(t) * m.cos(t)
        return f

    def result(m):
        return m.srepr(m.integrate(integrand(m), m.Symbol("t")))

    reference = stored_sympy_reference(
        "integrate exp(5*t/2)*Heaviside(t)*(-7*sin(sqrt(7)*t/2) + 3*sqrt(7)*cos(sqrt(7)*t/2)), "
        "optionally plus exp(t)*Heaviside(t)*cos(t)",
        {"extra_cosine_term": trig == "cos"},
        lambda: result(sympy),
    )
    # The same terms: bela keeps the common factor Heaviside(t) outside.
    actual = sympy_bela.integrate(integrand(sympy_bela), sympy_bela.Symbol("t"))
    assert sympy_bela.srepr(actual.expand()) == sympy.srepr(
        eval(reference, vars(sympy).copy()).expand()
    )


@pytest.mark.parametrize(
    "kind", ["zero", "one", "integer", "rational", "float", "symbol"]
)
@pytest.mark.parametrize("value", [False, True])
@pytest.mark.parametrize("op", ["__add__", "__radd__", "__mul__", "__rmul__"])
def test_integer_boolean_fast_path(kind, value, op):
    def operation(m, c, s, t, a, b):
        e = {
            "zero": m.S.Zero,
            "one": m.S.One,
            "integer": m.Integer(7),
            "rational": m.S.Half,
            "float": m.Float(1.5),
            "symbol": s,
        }[kind]
        return getattr(e, op)(value)

    compare(operation)


@pytest.mark.parametrize("count", [1, 2, 3, 4])
def test_state_cascade_all_components(count):
    c = importlib.import_module("sympy_bela.sympy.physics.control.lti")
    m = sympy_bela
    ss = c.StateSpace(
        m.Matrix([[-1]]), m.Matrix([[1]]), m.Matrix([[1]]), m.Matrix([[0]])
    )
    result = c.Series(*([ss] * count)).doit()
    expected = ss
    for _ in range(count - 1):
        expected = ss * expected
    assert result == expected
    assert result.A.rows == count
    tf = result.rewrite(c.TransferFunction)[0][0]
    s = tf.var
    assert m.cancel(tf.to_expr() - 1 / (s + 1) ** count) == 0


def dsolve_system(lib):
    cls = importlib.import_module(f"{lib.__name__}.physics.control.lti").StateSpace
    return cls(lib.Matrix([[-2, 0], [1, -1]]), lib.Matrix([1, 0]), lib.Matrix([[2, 1]]))


@pytest.mark.parametrize("mode", ["default", "initial", "constant", "time_input"])
def test_dsolve_response(mode):
    answers = []
    for lib in (sympy, sympy_bela):
        ss = dsolve_system(lib)
        time = lib.Symbol("t")
        kwargs = {
            "default": {},
            "initial": {"initial_conditions": lib.Matrix([1, 2])},
            "constant": {
                "input_vector": lib.Matrix([5]),
                "initial_conditions": lib.Matrix([0, 0]),
            },
            "time_input": {"input_vector": lib.Matrix([time])},
        }[mode]
        answer = ss.dsolve(**kwargs)
        answers.append(str(answer.applyfunc(lib.simplify)))
        if mode == "default":
            assert answer == lib.zeros(1, 1)
        if mode == "constant":
            expected = lib.Matrix(
                [
                    lib.Rational(15, 2)
                    - 5 * lib.exp(-time)
                    - lib.Rational(5, 2) * lib.exp(-2 * time)
                ]
            )
            assert answer.applyfunc(lib.simplify) == expected
    assert answers[0] == answers[1]


@pytest.mark.parametrize("kind", ["variable", "initial", "input"])
def test_dsolve_validation(kind):
    answers = []
    for lib in (sympy, sympy_bela):
        kwargs = {
            "variable": {"var": "t"},
            "initial": {"initial_conditions": lib.Matrix([1])},
            "input": {"input_vector": lib.Matrix([1, 2])},
        }[kind]
        with pytest.raises(Exception) as error:
            dsolve_system(lib).dsolve(**kwargs)
        answers.append((type(error.value).__name__, str(error.value)))
    assert answers[0] == answers[1]


def test_dsolve_default_time_variable():
    ss = dsolve_system(sympy_bela)
    default = inspect.signature(ss.dsolve).parameters["var"].default
    assert default == sympy_bela.Symbol("t")
    assert ss.dsolve() == sympy_bela.zeros(1, 1)


@pytest.mark.parametrize("bad", ["negative", "fractional"])
def test_append_invalid_live_data_matches_source(bad):
    def evaluate(package):
        cls = importlib.import_module(package + ".physics.control.lti").StateSpace

        class Derived(cls):
            @property
            def num_states(self):
                return -2 if bad == "negative" else 0.5

        left, right = Derived(), cls()
        try:
            left.append(right)
        except (
            ValueError,
            importlib.import_module(package + ".matrices.exceptions").ShapeError,
        ) as error:
            return type(error).__name__, str(error)
        raise AssertionError("invalid data unexpectedly accepted")

    assert evaluate("sympy_bela") == evaluate("sympy")
