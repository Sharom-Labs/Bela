# The NaN sort key cannot be compared with a numeric key

Pinned SymPy 1.14.0 raises `TypeError: Invalid NaN comparison` for
`nan.sort_key() < S.Zero.sort_key()`. The leading fields are identical,
so comparing the tuples attempts to order NaN itself against zero.
The same failure occurs when printing `FiniteSet(nan, Float('-0.0'))`.

Both sympy-Bela interfaces use negative infinity in the key's last field,
which makes the keys comparable without assigning NaN a numeric order.
The seed-883 replay checks the actual returned keys against this witness.

Three-backend replay seed: `tests/py/fuzz/document_seeds/nan-sort-key-set.json`.
