# `equals` can disprove equality at an admissible point

sympy-Bela returns `False` from `Expr.equals` when it certifies that the two
expressions are defined and different at the same point. The point must
satisfy the assumptions of every symbol. For example, with an unrestricted
`x`, `sqrt(x**2).equals(Abs(x))` is `False`: at `x = I` the principal
square root is `I`, while `Abs(I)` is `1`. With `r` real,
`sqrt(r**2).equals(r)` is `False`: at `r = -1` the two sides are `1`
and `-1`. Neither point is a counterexample for a positive symbol.

SymPy 1.14 can miss these witnesses and return `None` (or the unresolved
difference with `failing_expression=True`). Its usual real samples need
not cross a sign change, and its complex sample can be inconclusive. The
same distinction applies to a closed complex number: `(-1)**E` is not
`I`, because the principal value has real part `cos(pi*E) < 0` for
`5/2 < E < 3`. A certified real or imaginary component suffices; the
complex numbers need not be orderable.

For `is_constant`, two admissible points with different defined values
prove variation. For example, `sqrt(x**2) - x` takes `0` at `x = 0` and
`2` at `x = -1`. Bela returns `False` rather than the inconclusive sample
`0` returned by SymPy for `simplify=False, failing_number=True` after
`seed(0)`.

A counterexample proves nonidentity, not that the two sides differ at every
point. Internal protocols that use an undecided comparison to decide whether
to call a user-supplied zero test (for example, matrix inverse by ADJ or LU)
retain that decision independently of the public counterexample search.
Likewise, the native comparisons of matrix entries and relational sides
retain the old protocol: an entry witness need not belong to the full
matrix's domain, and unequal sides do not disprove equivalence of predicates.
For example, `Eq(sqrt(x**2), 0)` and `Eq(Abs(x), 0)` both hold exactly at zero.
