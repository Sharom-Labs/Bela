"""Single-step matrix-element assumption refinement."""

from _native_case_types import E

CASES = [
    (
        "ask_all",
        [E("Q.integer(2)"), E("Q.positive(x)")],
        {"assumptions": E("Q.positive(x)")},
    ),
    ("ask_any", [E("Q.positive(x)"), E("Q.integer(x)")], {"assumptions": True}),
    ("ask_all", [], {"assumptions": None}),
    ("ask_any", [], {"assumptions": None}),
    ("ask_full_inference", [E("x"), E("y"), E("Implies(y,x)")], {}),
    ("ask_full_inference", [E("x"), E("y"), E("Implies(y,Not(x))")], {}),
    ("ask_full_inference", [E("x"), True, True], {}),
    ("ask_full_inference", [True, True, True], {}),
    (
        "refine_matrixelement",
        [
            E("MatrixElement(MatrixSymbol('X',3,3),1,0)"),
            E("Q.symmetric(MatrixSymbol('X',3,3))"),
        ],
        {},
    ),
    (
        "refine_matrixelement",
        [
            E("MatrixElement(MatrixSymbol('X',3,3),0,1)"),
            E("Q.symmetric(MatrixSymbol('X',3,3))"),
        ],
        {},
    ),
    ("refine_matrixelement", [E("MatrixElement(MatrixSymbol('X',3,3),1,0)"), True], {}),
]
