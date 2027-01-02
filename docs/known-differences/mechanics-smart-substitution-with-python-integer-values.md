# Mechanics smart substitution with Python integer values

**SymPy 1.14.0, independently verified.**
`msubs(x/y, {x: 6, y: 3}, smart=True)` and the corresponding private
`_smart_subs` raise `AttributeError: 'int' object has no attribute 'evalf'`.
The recursive denominator substitution returns the dictionary's Python integer
`3`; the smart zero probe assumes every replacement has `evalf`. Python integer
values are valid substitution values. Ordinary simultaneous substitution and
the independent exact quotient `Rational(6, 3)` both give `2`; the denominator
is nonzero and the expression is defined.

**sympy-Bela fixes the defect.** Box the local integer denominator for the numeric
zero probe and exact quotient, leaving the dictionary and ordinary substitution
identity semantics intact. Both public and private witnesses pin the complete old
exception and corrected result through the verified-bug registry; generated
Python/C parity cases have exact, fail-closed reference corrections. Regression:
`tests/py/physics/mechanics/functions/test_mechanics_utilities.py::test_verified_integer_denominator_bug`.
No copied upstream assertion changes, so `TEST_EDITS` is unchanged.

The same missing-method defect occurs for a zero integer denominator. The
smart path should simplify then substitute, not fail to call a method on `0`.
`msubs(x(t)/y(t), {y(t): 0}, smart=True)` consequently returns the same formal
extended-complex result as ordinary substitution, `zoo*x(t)`. The existing
mechanics oracle now pins its entire reviewed error/warnings tuple and exact
corrected `srepr`/text tuple; the independent regression compares with ordinary
substitution and `zoo*x`. This is not a claim that division by zero is finite.

Three-backend replay seed: `tests/py/fuzz/document_seeds/mechanics-smart-substitution-with-python-integer-values.json`.
