# CoordinateSymbol's Symbol cache overwrites its coordinate system

**SymPy 1.14.0, independently verified.** Construct distinct charts `A` and
`B` using the same real coordinate name `x`, then construct
`CoordinateSymbol(A, 0, real=True)` and `CoordinateSymbol(B, 0, real=True)`.
The second construction returns the first object and overwrites its
`coord_sys` attribute with `B`. The earlier symbol therefore silently changes
charts. `CoordinateSymbol._hashable_content` explicitly includes the chart
and index, but the inherited Symbol construction cache is keyed before those
attributes are assigned, using only the class, name and assumptions.

These are coordinates on different charts: their printed names may coincide,
but `(A, 0) != (B, 0)`. This directly and independently proves that reusing
and mutating one object for both is invalid. The regression pins the observed
1.14 alias corruption before checking the correct native behavior; it does
not replace a reference answer with an answer obtained from sympy-Bela.

**Bela preserves the correct identity.** The existing native core includes
the coordinate system and index in the symbol's structural key. The shared
constructor and metadata-only Python publication retain that domain, including
when a native symbol was constructed before Python published its class.
Repeated construction of the *same* keyed coordinate still uses its live
cached object. No copied upstream assertion is changed (`TEST_EDITS` is
unchanged); the independent chart controls are in
`tests/py/diffgeom/test_diffgeom.py::test_coordinate_symbol_cache_keeps_chart`.
