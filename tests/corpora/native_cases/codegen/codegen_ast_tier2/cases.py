"""Type inference and code AST queries through both native adapters."""

from _native_case_types import ST, C, E, R, T

CASES = [
    ("Type.from_expr", [C("Type"), value], {})
    for value in (
        0,
        2,
        -3,
        True,
        False,
        0.25,
        float("inf"),
        float("nan"),
        E("Rational(1,2)"),
        E("I"),
        E("x < 1"),
        E("Symbol('x', integer=True)"),
        E("Symbol('r', real=True)"),
        E("Symbol('z', complex=True)"),
        E("x"),
        T("1"),
        None,
        [],
    )
]
CASES += [
    ("Variable.deduced", [C("Variable"), symbol], kwargs)
    for symbol, kwargs in (
        (E("Symbol('x', integer=True)"), {}),
        (E("Symbol('r', real=True)"), {}),
        (E("Symbol('z', complex=True)"), {}),
        (E("x"), {"value": 2}),
        (T("x"), {"value": 0.5}),
        (T("x"), {"value": E("I")}),
        (E("x"), {}),
        (E("Symbol('x', integer=True)"), {"value": E("Rational(3,2)")}),
        (
            E("Symbol('x', integer=True)"),
            {"value": E("Rational(3,2)"), "cast_check": False},
        ),
        (E("x"), {"value": 2, "attrs": []}),
    )
]
CASES += [
    ("CodeBlock.topological_sort", [C("CodeBlock"), []], {}),
    (
        "CodeBlock.topological_sort",
        [C("CodeBlock"), ST("CodeBlock.topological_sort", C("CodeBlock"), [])],
        {},
    ),
    ("CodeBlock.topological_sort", [C("CodeBlock"), [E("x")]], {}),
    (
        "CodeBlock.topological_sort",
        [
            C("CodeBlock"),
            R(
                "[codegen.ast.Assignment(Symbol('y'), Symbol('x') + 1), codegen.ast.Assignment(Symbol('x'), 2)]"
            ),
        ],
        {},
    ),
    (
        "CodeBlock.topological_sort",
        [
            C("CodeBlock"),
            R(
                "[codegen.ast.Assignment(Symbol('x'), Symbol('y')), codegen.ast.Assignment(Symbol('y'), Symbol('x'))]"
            ),
        ],
        {},
    ),
    (
        "Node.attr_params",
        [
            ST("Variable.deduced", C("Variable"), E("Symbol('x', real=True)")),
            T("missing"),
        ],
        {},
    ),
    (
        "Node.attr_params",
        [
            R(
                "codegen.ast.Variable(Symbol('x'), attrs=(codegen.ast.Attribute('a', (1, 2)),))"
            ),
            T("a"),
        ],
        {},
    ),
    (
        "Node.attr_params",
        [
            R(
                "codegen.ast.Variable(Symbol('x'), attrs=(codegen.ast.Attribute('a', (1, 2)),))"
            ),
            T("b"),
        ],
        {},
    ),
]


VARIABLE = ST("codegen.ast.Variable", E("x"), ST("codegen.ast.Type", T("real")), 2)
FLOAT32 = ST("codegen.ast.FloatType", T("float32"), 32, 23, 8)
COMPLEX = ST("codegen.ast.ComplexBaseType", T("complex"))
PROTOTYPE = ST(
    "codegen.ast.FunctionPrototype", ST("codegen.ast.Type", T("real")), T("f"), []
)
DEFINITION = ST(
    "codegen.ast.FunctionDefinition",
    ST("codegen.ast.Type", T("real")),
    T("f"),
    [],
    ST("codegen.ast.CodeBlock"),
)
CASES.extend(
    [
        ("Variable.as_Declaration", [VARIABLE], {}),
        ("Variable.as_Declaration", [VARIABLE], {"value": 3}),
        ("Variable.as_Declaration", [VARIABLE], {"unknown": 3}),
        ("ComplexBaseType.cast_nocheck", [COMPLEX, E("1+2*I")], {}),
        ("ComplexBaseType.cast_nocheck", [COMPLEX, 3], {}),
        ("FloatType.cast_nocheck", [FLOAT32, E("Rational(1,3)")], {}),
        ("FloatType.cast_nocheck", [FLOAT32, 0.1], {}),
        ("FloatType.cast_nocheck", [FLOAT32, T("invalid!")], {}),
        ("String.kwargs", [ST("codegen.ast.String", T("hello"))], {}),
        (
            "String.kwargs",
            [ST("codegen.ast.String", T("hello"))],
            {"apply": 1, "exclude": None},
        ),
        ("Token.kwargs", [VARIABLE], {}),
        ("Token.kwargs", [VARIABLE], {"exclude": [T("value"), T("attrs")]}),
        (
            "Token.kwargs",
            [VARIABLE],
            {
                "exclude": [T("symbol"), T("type"), T("attrs")],
                "apply": E("Lambda(x, x+1)"),
            },
        ),
        ("Token.kwargs", [VARIABLE], {"exclude": None}),
        (
            "FunctionDefinition.from_FunctionPrototype",
            [C("FunctionDefinition"), PROTOTYPE, []],
            {},
        ),
        (
            "FunctionDefinition.from_FunctionPrototype",
            [C("FunctionDefinition"), 1, []],
            {},
        ),
        (
            "FunctionPrototype.from_FunctionDefinition",
            [C("FunctionPrototype"), DEFINITION],
            {},
        ),
        ("FunctionPrototype.from_FunctionDefinition", [C("FunctionPrototype"), 1], {}),
    ]
)
