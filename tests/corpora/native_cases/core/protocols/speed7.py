"""Sub-microsecond transport slowdowns no longer block these operations."""

from _native_case_types import C, E, K

CASES = (
    [
        (f"{owner}.approximation_interval", [E(value), C(cls)], {})
        for owner, value in [
            ("Pi", "pi"),
            ("Exp1", "E"),
            ("GoldenRatio", "GoldenRatio"),
            ("EulerGamma", "EulerGamma"),
            ("Catalan", "Catalan"),
            ("TribonacciConstant", "TribonacciConstant"),
        ]
        for cls in ["Integer", "Rational", "Float"]
    ]
    + [
        ("CommonHandler." + name, [K("CommonHandler"), E("x"), True], {})
        for name in ["AlwaysTrue", "AlwaysFalse", "AlwaysNone"]
    ]
    + [
        (name, [E(expr)], kwargs)
        for name, expr in [
            ("is_infinite", "oo"),
            ("is_extended_real", "x"),
            ("is_extended_nonnegative", "x"),
        ]
        for kwargs in [{}, {"assumptions": E("Q.positive(x)")}]
    ]
    + [
        ("MatrixExpr.canonicalize", [E("MatrixSymbol('A', 2, 2)")], {}),
        ("MatrixExpr.as_coeff_Mul", [E("MatrixSymbol('A', 2, 2)")], {}),
        ("MatrixExpr.as_coeff_Mul", [E("MatrixSymbol('A', 2, 2)")], {"rational": True}),
        ("ImmutableRepMatrix.copy", [E("ImmutableMatrix([[1,2],[3,4]])")], {}),
        ("ImmutableRepMatrix.as_immutable", [E("ImmutableMatrix([[1,2],[3,4]])")], {}),
        (
            "BlockDiagMatrix.get_diag_blocks",
            [E("BlockDiagMatrix(Identity(2), Identity(3))")],
            {},
        ),
        ("BlockDiagMatrix.get_diag_blocks", [E("BlockDiagMatrix()")], {}),
        ("AssocOp.make_args", [C("AssocOp"), E("x + y")], {}),
        ("AssocOp.make_args", [C("AssocOp"), E("x")], {}),
        ("AssocOp.make_args", [C("Add"), E("x + y")], {}),
        ("LatticeOp.make_args", [C("LatticeOp"), E("And(x,y)")], {}),
        ("LatticeOp.make_args", [C("LatticeOp"), E("x")], {}),
        ("LatticeOp.make_args", [C("And"), E("And(x,y)")], {}),
    ]
)
