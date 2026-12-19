"""Reviewed #30180 complete outcomes, pinned master 33ba4758383a."""

import json
from pathlib import Path

HEURISTIC_FAILURE_MESSAGE = (
    "parametric_log_deriv_heu() heuristic failed: the full parametric logarithmic "
    "derivative problem (using the structure theorems) is not yet implemented."
)

RANDOM_BOUND_EXPECTATIONS = json.loads(
    (
        Path(__file__).parents[2] / "guards/data/risch_bounds_master_programs.json"
    ).read_text(encoding="utf-8")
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
