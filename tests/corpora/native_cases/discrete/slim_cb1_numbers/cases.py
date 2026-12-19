"""CB1 public table parity cases; generation is deferred to combine."""
from _native_case_types import E, ST

CASES = [("_holder_formula", [set(primes)], {}) for primes in ([2], [2, 3], [2, 3, 5])]
# SchurNumber is not a root sympify name: construct the actual module class.
CASES += [("SchurNumber.lower_bound", [ST("combinatorics.schur_number.SchurNumber", n)], {}) for n in (6, 7, 8)]
CASES += [("SchurNumber.lower_bound", [ST("combinatorics.schur_number.SchurNumber", E("k"))], {})]
