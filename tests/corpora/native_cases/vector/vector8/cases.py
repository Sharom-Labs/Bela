"""Vector base-class identity shapes preserve the original receiver."""

from _native_cases_data.vector.vector5.cases import ZERO, D, I, V

CASES = [("BasisDependent.as_numer_denom", [value], {}) for value in (I, V, D, None)]
CASES.extend(
    ("BasisDependent.as_coeff_Mul", [value], {"rational": None})
    for value in (I, V, D, None)
)
CASES.extend(("BasisDependentZero.normalize", [value], {}) for value in (ZERO, None))
