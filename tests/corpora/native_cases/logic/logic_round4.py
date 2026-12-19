"""Boolean class evaluations and class normal forms."""

from _native_case_types import C, E

CASES = [
    (
        "BooleanFunction.binary_check_and_simplify",
        [C("BooleanFunction"), E("x"), 1, False],
        {},
    ),
    ("Boolean.to_nnf", [E("x"), False], {}),
    ("BooleanTrue.as_set", [E("true")], {}),
    ("BooleanFalse.as_set", [E("false")], {}),
    ("ITE.eval", [C("ITE"), E("x"), E("y"), E("z")], {}),
    ("ITE.eval", [C("ITE"), False, E("x"), E("y")], {}),
    ("ITE.eval", [C("ITE"), E("x"), E("true"), E("false")], {}),
    ("Not.eval", [C("Not"), E("x")], {}),
    ("Implies.eval", [C("Implies"), E("x<1"), E("y<2")], {}),
    ("simplify_univariate", [E("(x>0)&(x<2)")], {}),
    ("Equivalent.to_nnf", [E("Equivalent(x,y)"), True], {}),
    ("Equivalent.to_nnf", [E("Equivalent(x,y)"), False], {}),
    ("ITE.eval", [C("ITE"), E("true"), E("x"), E("y")], {}),
    ("ITE.to_nnf", [E("ITE(x,y,z)"), True], {}),
    ("ITE.to_nnf", [E("ITE(x,y,z)"), False], {}),
    ("Implies.eval", [C("Implies"), E("x"), E("x")], {}),
    ("Implies.to_nnf", [E("Implies(x,y)"), True], {}),
    ("Implies.to_nnf", [E("Implies(x,y)"), False], {}),
    ("Nand.eval", [C("Nand"), E("x"), E("y")], {}),
    ("Nor.eval", [C("Nor"), E("x"), E("y")], {}),
    ("Not.eval", [C("Not"), E("Not(x)")], {}),
    ("Not.to_nnf", [E("Not(And(x,y))"), True], {}),
    ("Not.to_nnf", [E("Not(And(x,y))"), False], {}),
    ("Xor.to_nnf", [E("Xor(x,y,z)"), True], {}),
    ("Xor.to_nnf", [E("Xor(x,y,z)"), False], {}),
    ("Exclusive.eval", [C("Exclusive"), E("x"), E("y")], {}),
    ("Xnor.eval", [C("Xnor"), E("x"), E("y")], {}),
]
