"""General monomial orders; class hashes checked by their runtime hash law."""

from _native_case_types import OB, E

BASE = OB("sympy.polys.orderings.MonomialOrder")
LEX = OB("sympy.polys.orderings.LexOrder")
GRLEX = OB("sympy.polys.orderings.GradedLexOrder")
GREVLEX = OB("sympy.polys.orderings.ReversedGradedLexOrder")
GET0 = OB("sympy.polys.orderings._ItemGetter", [0, 1])
GET1 = OB("sympy.polys.orderings._ItemGetter", [2])
PRODUCT = OB("sympy.polys.orderings.ProductOrder", (LEX, GET0), (GRLEX, GET1))
EMPTY = OB("sympy.polys.orderings.ProductOrder")
INVERSE = OB("sympy.polys.orderings.InverseOrder", GRLEX)

CASES = [
    ("MonomialOrder.__repr__", [BASE], {}),
    ("MonomialOrder.__str__", [LEX], {}),
    # The abstract method never returns a real result by definition.
    ("MonomialOrder.__call__", [BASE, (1, 2)], {}),
    ("MonomialOrder.__eq__", [LEX, LEX], {}),
    ("MonomialOrder.__eq__", [LEX, GRLEX], {}),
    ("MonomialOrder.__ne__", [LEX, GRLEX], {}),
    ("MonomialOrder.__hash__", [BASE], {}),
    ("LexOrder.__call__", [LEX, [2, 3]], {}),
    ("GradedLexOrder.__call__", [GRLEX, [2, 3]], {}),
    ("ReversedGradedLexOrder.__call__", [GREVLEX, [2, 3]], {}),
    ("ProductOrder.__init__", [EMPTY, (LEX, GET0)], {}),
    ("ProductOrder.__call__", [PRODUCT, (2, 3, 4)], {}),
    ("ProductOrder.__repr__", [PRODUCT], {}),
    ("ProductOrder.__str__", [PRODUCT], {}),
    ("ProductOrder.__eq__", [PRODUCT, PRODUCT], {}),
    ("ProductOrder.__eq__", [PRODUCT, LEX], {}),
    ("ProductOrder.__hash__", [EMPTY], {}),
    ("ProductOrder.__hash__", [PRODUCT], {}),
    ("InverseOrder.__init__", [INVERSE, LEX], {}),
    ("InverseOrder.__str__", [INVERSE], {}),
    ("InverseOrder.__call__", [INVERSE, (2, 3)], {}),
    ("InverseOrder.__eq__", [INVERSE, INVERSE], {}),
    ("InverseOrder.__eq__", [INVERSE, LEX], {}),
    ("InverseOrder.__hash__", [INVERSE], {}),
    ("monomial_key", [], {}),
    ("monomial_key", ["igrlex"], {}),
    ("monomial_key", ["bad"], {}),
    (
        "build_product_order",
        [(("lex", E("x")), ("grlex", E("y"))), [E("x"), E("y")]],
        {},
    ),
]

# General ModuleOrder inherits these same shared ProductOrder operations.
from _native_cases_data.polys.module_order23 import order

CASES.extend(
    [
        ("ProductOrder.__call__", [order(), (2, 3, 4)], {}),
        ("ProductOrder.__call__", [order(False), (2, 3, 4)], {}),
        ("ProductOrder.__call__", [order(False, INVERSE), (2, 3, 4)], {}),
        ("ProductOrder.__call__", [order(), [2, 3, 4]], {}),
        ("ProductOrder.__call__", [order(False), [2, 3, 4]], {}),
        ("ProductOrder.__call__", [order(), ()], {}),
        ("ProductOrder.__repr__", [order()], {}),
        ("ProductOrder.__str__", [order(False, INVERSE)], {}),
        ("ProductOrder.__eq__", [order(), order()], {}),
        ("ProductOrder.__eq__", [order(), order(False)], {}),
    ]
)
