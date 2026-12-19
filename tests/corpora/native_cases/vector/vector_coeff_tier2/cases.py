"""Component order and ignored dependencies for additive vector coefficients."""

from _native_case_types import E
from _native_cases_data.vector.vector5.cases import XI, ZERO, D, I, V

OP = "BasisDependent.as_coeff_add"
CASES = [(OP, [value], {}) for value in (I, V, D, ZERO, XI, None)]
CASES.extend((OP, [value, E("x"), E("y")], {}) for value in (V, D, ZERO))
