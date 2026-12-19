"""Tensor printer strings and errors, through both public entrypoints."""

from _native_case_types import E, M, T

CASES = [
    (name, [E(expression)], settings)
    for name in ("torch_code", "tensorflow_code")
    for expression in (
        "x",
        "sin(x)+cos(y)",
        "exp(x)/2",
        "sqrt(x)",
        "x > y",
        "Piecewise((x,x>0),(0,True))",
    )
    for settings in ({},)
]
CASES += [
    ("torch_code", [M([[1, 2], [3, 4]])], {}),
    ("torch_code", [M([[1, 2]])], {"requires_grad": True, "dtype": T("torch.float32")}),
    ("torch_code", [E("x+1")], {"assign_to": T("out")}),
    ("torch_code", [E("x")], {"fully_qualified_modules": False}),
    ("torch_code", [E("x")], {"unknown": True}),
    ("tensorflow_code", [E("sin(x)")], {"fully_qualified_modules": False}),
    ("tensorflow_code", [E("x")], {"unknown": True}),
    ("tensorflow_code", [M([[1, 2]])], {}),
    ("tensorflow_code", [E("x > 0")], {"tensorflow_version": T("1.0")}),
    ("tensorflow_code", [E("sin(x)")], {"tensorflow_version": None}),
    ("tensorflow_code", [E("sin(x)")], {"human": False}),
    ("tensorflow_code", [E("Integral(x,x)")], {"human": False, "strict": None}),
    ("torch_code", [M([[1, 2]])], {"dtype": None, "requires_grad": [1]}),
    ("torch_code", [M([[1]])], {"dtype": 7}),
    ("tensorflow_code", [E("x+y**2")], {"order": None}),
    ("tensorflow_code", [E("x+y**2")], {"order": T("grevlex")}),
    ("tensorflow_code", [E("sin(x)")], {"human": None, "strict": None}),
]
