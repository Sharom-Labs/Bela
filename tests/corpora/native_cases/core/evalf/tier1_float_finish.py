"""Float epsilon comparison: scalar types, symbolic results and conversion errors."""

from _native_case_types import E, T

CASES = []
for other in [
    1.0,
    1,
    E("Integer(1)"),
    E("Rational(1,3)"),
    E("Float('1.000000000000001')"),
    E("x"),
    E("I"),
    E("oo"),
    E("nan"),
    True,
    None,
    "1",
    [],
]:
    CASES.append(("Float.epsilon_eq", [E("Float('1.0')"), other], {}))
for epsilon in [
    "0",
    "-1",
    "1e-15",
    "1e-100",
    "1.00000000000000000000000000001",
    " .2 ",
    "1_000.0",
    "1 000.0",
    "1/10",
    "bad",
    "1__0",
    "nan",
    "inf",
    "-inf",
    None,
    True,
    False,
    1,
    0.1,
    E("Rational(1,3)"),
    E("pi"),
    E("sqrt(2)"),
    E("I"),
    E("oo"),
    E("nan"),
    E("x"),
    (0, 1, 0),
    (0, 1, 0, 1),
    [],
    {},
]:
    CASES.append(
        ("Float.epsilon_eq", [E("Float('1.0')"), E("Float('1.1')"), epsilon], {})
    )
for other, epsilon in [
    (E("Float('1.00000000000000000001',30)"), "1e-19"),
    (E("Float('1.00000000000000000001',30)"), "1e-21"),
    (1, "0"),
    (E("1+I"), "2"),
]:
    CASES.append(
        ("Float.epsilon_eq", [E("Float('1.0',30)"), other], {"epsilon": epsilon})
    )
CASES.extend(
    [
        ("Float.epsilon_eq", [], {}),
        ("Float.epsilon_eq", [E("Float(1)")], {}),
        ("Float.epsilon_eq", [E("Float(1)"), 1], {"wrong": 1}),
    ]
)
CASES = [
    (
        op,
        [T(a) if type(a) is str else a for a in args],
        {k: T(v) if type(v) is str else v for k, v in kwargs.items()},
    )
    for op, args, kwargs in CASES
]
CASES.append(
    (
        "Float.epsilon_eq",
        [E("Float('1.0')"), E("Float('1.1')"), E("Float('0.2',40)")],
        {},
    )
)

# Typed numeric results from another public operation remain valid inputs.
from _native_case_types import ST, K

for index in (0, 1):
    root = ST("ComplexRootOf.__new__", K("ComplexRootOf"), E("x**3-x-1"), E("x"), index)
    epsilon = ST("ComplexRootOf.eval_approx", root, 15, True)
    CASES.append(
        ("Float.epsilon_eq", [E("Float('1.0')"), E("Float('1.1')"), epsilon], {})
    )
