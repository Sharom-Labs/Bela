"""Python module code and the printer's required imports."""

from _native_case_types import E, T

# The existing PythonCodePrinter has non-SymPy input errors for None content
# and non-string standards; test unchanged delegation separately.

CASES = [
    ("render_as_module", [E(expr)], {})
    for expr in (
        "x+1",
        "sin(x)+cos(x)",
        "sqrt(x)",
        "pi",
        "E",
        "gamma(x)",
        "I",
        "Rational(1,2)",
    )
]
CASES += [
    ("render_as_module", [[E("x"), E("sin(x)")]], {}),
    ("render_as_module", [T("x+1")], {}),
    ("render_as_module", [E("sin(x)"), None], {}),
    ("render_as_module", [E("x"), T("python2")], {}),
]
