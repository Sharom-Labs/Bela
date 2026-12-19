"""Exact exception payloads reviewed for SymPy master PR #28562."""

MISSING_CDIR = "Expr._eval_nseries() missing 1 required positional argument: 'cdir'"

ACCUMBOUNDS_NSERIES = (
    "\nThe _eval_nseries method should be added to <class\n"
    "'sympy.calculus.accumulationbounds.AccumulationBounds'> to give terms\n"
    "up to O(x**n) at x=0 from the positive direction so it is available\n"
    "when nseries calls it."
)
