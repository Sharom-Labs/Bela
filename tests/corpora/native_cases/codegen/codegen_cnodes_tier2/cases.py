"""C sizeof/alignof wrap strings but retain symbolic and AST arguments."""

from _native_case_types import ST, E, T

# Raw None retains the AST factory's pre-existing NoneToken representation;
# cover that delegation separately, not as a claimed SymPy correction.

CASES = [
    (name, [arg], {})
    for name in ("sizeof", "alignof")
    for arg in (
        T("int"),
        T("unsigned long"),
        T(""),
        E("x"),
        E("x+y"),
        ST("codegen.ast.Type", T("double")),
        E("3"),
        0,
        True,
    )
]
