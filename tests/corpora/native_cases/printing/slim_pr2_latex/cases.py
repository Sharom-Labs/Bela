"""PR2 public LaTeX function cases; callback/helper ops have dedicated tests."""
from _native_case_types import T

CASES = [
    ("slim_pr2.latex.translate", [T(name)], {})
    for name in ("", "alpha", "Alpha", "xhat", "foo", "lamda")
]
