"""Codegen derivatives on genuine builtin function nodes."""

from _native_case_types import ST, E

CASES = []
for module, name, args in [
    ("cfunctions", "expm1", [E("x")]),
    ("cfunctions", "log1p", [E("x")]),
    ("cfunctions", "log2", [E("x")]),
    ("cfunctions", "log10", [E("x")]),
    ("cfunctions", "Sqrt", [E("x")]),
    ("cfunctions", "Cbrt", [E("x")]),
    ("numpy_nodes", "logaddexp", [E("x"), E("y")]),
    ("numpy_nodes", "logaddexp2", [E("x"), E("y")]),
    ("scipy_nodes", "cosm1", [E("x")]),
    ("scipy_nodes", "powm1", [E("x"), E("y")]),
]:
    receiver = ST(f"codegen.{module}.{name}", *args)
    CASES += [
        (f"{name}.fdiff", [receiver], {}),
        (f"{name}.fdiff", [receiver, 0], {}),
        (f"{name}.fdiff", [receiver, 1.0], {}),
        (f"{name}.fdiff", [receiver, E("Float(1)")], {}),
    ]
    if len(args) == 2:
        CASES.append((f"{name}.fdiff", [receiver], {"argindex": 2}))
