"""expm1 delegates exp's partial evaluation without forcing unevaluated calls."""

from _native_case_types import C, E

# Use symbolic inputs: the existing shared exp.eval sympifies raw Python
# scalars, unlike SymPy's exp.eval. This delegation retains that dependency's
# behavior rather than modifying the functions lane's operation here.

EXPM1 = C("codegen.cfunctions.expm1")
CASES = [
    ("expm1.eval", [EXPM1, E(arg)], {})
    for arg in ("0", "1", "Rational(1,2)", "x", "I*pi", "oo", "-oo", "nan", "log(x)")
]
