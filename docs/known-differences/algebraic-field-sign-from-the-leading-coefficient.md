# The sign of an algebraic number is taken from a coefficient

In SymPy 1.14.0 `QQ.algebraic_field(sqrt(2))` takes the sign of an element from the
leading coefficient of its representation, so `is_negative` is `True` for
`2 - sqrt(2)`.

sympy-Bela returns the sign of the number in a real field.
