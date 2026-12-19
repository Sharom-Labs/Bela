"""Second-quantization factory operations on general instances."""

from _native_case_types import ST, T

KEY = T("sympy.physics.secondquant._SymbolFactory")


def factory(label):
    return ST("_obj_construct", KEY, label)


CASES = [
    ("_SymbolFactory.__init__", [ST("_obj_new", KEY), T("x")], {}),
    ("_SymbolFactory.__init__", [ST("_obj_new", KEY), None], {}),
    ("_SymbolFactory._set_counter", [factory(T("x")), 9], {}),
    ("_SymbolFactory._set_counter", [factory(T("x")), None], {}),
    ("_SymbolFactory._next", [factory(T("x"))], {}),
    ("_SymbolFactory._next", [factory(3)], {}),
]
