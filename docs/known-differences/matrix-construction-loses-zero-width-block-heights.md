# Matrix construction loses zero-width block heights

SymPy 1.14.0 raises `ZeroDivisionError` on the following constructor, even
though both blocks are valid matrices of equal width:

```python
from sympy import Matrix
Matrix([Matrix(2, 0, []), Matrix(3, 0, [])])
```

The flattened data are empty, but the result has five rows and no columns.
Recovering the row count from the number of entries divided by the column
count cannot work when the column count is zero. sympy-Bela uses the explicit
heights of the blocks instead. This does not make ragged raw inputs such
as `Matrix([[1, 2], []])` valid; they still raise, like the pinned constructor.

Replay seed: `tests/py/fuzz/document_seeds/matrix-construction-loses-zero-width-block-heights.json`.
