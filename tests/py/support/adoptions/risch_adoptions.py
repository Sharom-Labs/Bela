"""Reviewed #30180 complete outcomes, pinned master 33ba4758383a."""

import json
from pathlib import Path

# What SymPy leaves undecided and the full parametric logarithmic derivative
# problem or the linear relations of the exponents decide. Each integral was
# checked by hand not to be elementary.
DECIDED_EXPECTATIONS = json.loads(
    (Path(__file__).parents[2] / "guards/data/risch_decided.json").read_text(
        encoding="utf-8"
    )
)

NORMALIZATION_EXPECTATIONS = {
    (
        "[Poly(1, x), Poly(t, t)]",
        "rischDE(Poly(-2*x, t), Poly(1, t), Poly(1 - 2*x - 2*x**2, t), Poly(1, t), DE)",
    ): (
        ["Poly(x + 1, t, domain='ZZ[x]')", "Poly(1, t, domain='ZZ')"],
        ["Poly(x + 1, t, domain='ZZ[x]')", "Poly(1, t, domain='ZZ[x]')"],
    ),
    (
        "[Poly(1, x), Poly(1/x, t)]",
        "bound_degree(Poly(t, t), Poly(1/x, t), Poly(t**2, t), DE)",
    ): ("ERR TypeError", "2"),
}

BOUND_INTEGRAL_EXPECTATIONS = {
    "exp(x/log(x))": (
        "ok",
        "NonElementaryIntegral(exp(Mul(Symbol('x'), Pow(log(Symbol('x')), Integer(-1)))), Tuple(Symbol('x')))",
    ),
}
