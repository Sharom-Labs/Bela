"""Where mpmath 1.3 fails on a nonfinite argument.

SymPy lets these errors out of `evalf`, comparisons, and assumption queries.
bela has no number there: `evalf` gives NaN, and everything that only asks for
a number to decide something stays undecided."""

MESSAGES = {
    "",  # SymPy gives no message where mpmath has no value
    "unsupported operand type(s) for //: 'mpf' and 'int'",
    "cannot convert inf or nan to int",
    "cannot convert to mpmath number",
    "cannot access local variable 'mag' where it is not associated with a value",
    "zeta: too much cancellation",
    "laguerre() missing 1 required positional argument: 'z'",
}


def same_unless_numeric_failure(ours, theirs, *, evaluated):
    """Whether a result (its `srepr`, or its error as a tuple ending in the
    message) is SymPy's, or the right one where SymPy's numerics fail.
    `evaluated`: the operation asks for the number itself."""
    if not (isinstance(theirs, tuple) and theirs[-1] in MESSAGES):
        return ours == theirs
    if evaluated:
        return ours in ("nan", ("ok", "nan"))
    return not (isinstance(ours, tuple) and ours[0] != "ok") and "nan" != ours
