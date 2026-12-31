"""Ordered list operations agree with their individual scalar calls."""

import signal
import warnings

import pytest
import sympy_bela as b
from sympy_bela import sympy as s

x, y = s.symbols("x y")
f = s.Function("f")(x)

CASES = [
    (
        "simplify",
        [s.sin(x) ** 2 + s.cos(x) ** 2, (x**2 - 1) / (x - 1)],
        (),
        {"doit": False},
    ),
    ("limit", [s.sin(x) / x, (s.exp(x) - 1) / x], (x, 0), {"dir": "-"}),
    ("summation", [x**2, 2**x], ((x, 0, 3),), {}),
    (
        "dsolve",
        [s.Derivative(f, x) - f, s.Derivative(f, (x, 2)) + f],
        (f,),
        {"simplify": False},
    ),
    ("diff", [x**3 + y, s.exp(x * y)], (x,), {"evaluate": False}),
    ("expand", [(1 + x) ** 4, (x + y) ** 3], (True,), {"multinomial": False}),
    ("factor", [x**2 - 1, x**3 + 2 * x + 3], (x,), {"deep": True}),
    ("series", [s.exp(x), s.cos(x)], (x, 0, 5), {"dir": "-"}),
]


def forms(results):
    return [(type(result), s.srepr(result)) for result in results]


@pytest.mark.parametrize("name,items,args,kwargs", CASES, ids=[c[0] for c in CASES])
def test_order_and_call_shapes(name, items, args, kwargs):
    scalar, many = getattr(s, name), getattr(b, name + "_many")
    expected = forms([scalar(item, *args, **kwargs) for item in items])
    with b.set_num_threads(2):
        assert many([]) == many(iter(())) == []
        assert forms(many(items, *args, **kwargs)) == expected
        assert forms(many((item, *args) for item in items)) == forms(
            [scalar(item, *args) for item in items]
        )
        assert (
            forms(many(items=tuple((item, *args) for item in items), **kwargs))
            == expected
        )
        assert type(many(items, *args, **kwargs)) is list
    for outer in ("x", x, type("Text", (str,), {})("x")):
        with pytest.raises(TypeError, match="wrap .* in a list"):
            many(outer, *args, **kwargs)
    text = str(items[0])
    try:
        single = scalar(text, *args, **kwargs)
    except (
        TypeError,
        ValueError,
        AttributeError,
        NotImplementedError,
    ) as exc:  # The scalar may not accept strings for every operation.
        with pytest.raises(type(exc)) as caught:
            many([text], *args, **kwargs)
        assert str(caught.value) == str(exc)
    else:
        assert forms(many([text], *args, **kwargs)) == forms([single])
    if args:
        with pytest.raises(TypeError, match="tuple entries.*shared"):
            many([(items[0], *args)], *args, **kwargs)


@pytest.mark.parametrize("name,items,args,kwargs", CASES, ids=[c[0] for c in CASES])
def test_iterator_not_advanced_past_scalar_binding_error(name, items, args, kwargs):
    scalar, many = getattr(s, name), getattr(b, name + "_many")
    advanced = []

    def requests():
        yield (items[0], *args)
        yield ()
        advanced.append(True)
        raise AssertionError("iterated past the error")

    with pytest.raises(TypeError) as expected:
        scalar(**kwargs)
    with b.set_num_threads(2), pytest.raises(TypeError) as actual:
        many(requests(), **kwargs)
    assert str(actual.value) == str(expected.value)
    assert not advanced


def test_warnings_and_exceptions_from_caller_entries_are_in_order():
    events = []
    failure = RuntimeError("conversion failed")

    class Input:
        def __init__(self, label):
            self.label = label

        def _sympy_(self):
            events.append(self.label)
            warnings.warn(self.label, UserWarning, stacklevel=2)
            if self.label == "second":
                raise failure
            return x

    inputs = [Input("first"), Input("second"), Input("third")]
    with (
        b.set_num_threads(2),
        pytest.warns(UserWarning) as records,
        pytest.raises(RuntimeError) as caught,
    ):
        b.simplify_many(inputs)
    assert caught.value is failure
    assert [str(w.message) for w in records] == events == ["first", "second"]
    events.clear()
    with b.set_num_threads(2), warnings.catch_warnings():
        warnings.simplefilter("error", UserWarning)
        with pytest.raises(UserWarning, match="first"):
            b.simplify_many(inputs)
    assert events == ["first"]


def test_dsolve_numbered_constants_restart_and_skip_existing_names():
    c1 = s.Symbol("C1")
    first = s.Derivative(f, x) - f
    second = s.Derivative(f, (x, 2)) + f - c1
    equations = [second, first, second, first]
    expected = [s.dsolve(eq, f) for eq in equations]
    with b.set_num_threads(2):
        results = b.dsolve_many(equations, f)
    assert forms(results) == forms(expected)
    assert [{str(v) for v in r.free_symbols - {x}} for r in results] == [
        {"C1", "C2", "C3"},
        {"C1"},
        {"C1", "C2", "C3"},
        {"C1"},
    ]


def test_keyboard_interrupt_stops_caller_requests_and_batch_can_be_reused():
    events = []

    class Input:
        def _sympy_(self):
            events.append("interrupted")
            signal.raise_signal(signal.SIGINT)
            return x

    previous = signal.signal(signal.SIGINT, signal.default_int_handler)
    try:
        with b.set_num_threads(2):
            with pytest.raises(KeyboardInterrupt):
                b.simplify_many([x, Input(), Input()])
            assert b.simplify_many([x, x + 1]) == [x, x + 1]
    finally:
        signal.signal(signal.SIGINT, previous)
    assert events == ["interrupted"]


def test_series_returns_lazy_iterators_without_drawing_terms():
    with b.set_num_threads(2):
        result = b.series_many([s.exp(x), s.sin(x)], x, 0, None)
    assert type(result) is list
    assert all(iter(terms) is terms for terms in result)
    assert [next(terms) for terms in result] == [1, x]
    assert [next(terms) for terms in result] == [x, -(x**3) / 6]


def test_limits_shifted_from_nonzero_centers_stay_on_the_caller():
    from sympy_bela import _parallel

    requests = [
        ((s.exp(x - center) - 1) / (x - center), x, center) for center in (2, 3)
    ]
    expected = [s.limit(*request) for request in requests]
    with b.set_num_threads(2):
        before = _parallel._par_regions_run()
        assert b.limit_many(requests) == expected
        assert _parallel._par_regions_run() == before
