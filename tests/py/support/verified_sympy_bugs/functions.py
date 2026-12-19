"""Literal function corrections with scoped domain/progress certificates."""

import json
from pathlib import Path

_factorial_gamma = json.loads(
    (
        Path(__file__).parents[2] / "fuzz/functions/data/factorial_nonfinite_gamma.json"
    ).read_text()
)
CORRECTIONS = {
    ("factorial.nonfinite-gamma", name): (tuple(row["old"]), tuple(row["expected"]))
    for name, row in _factorial_gamma["cases"].items()
}

_bessel_round = json.loads(
    (
        Path(__file__).parents[2]
        / "fuzz/functions/data/bessel_round_real_projection.json"
    ).read_text()
)
CORRECTIONS.update(
    {
        ("bessel.round-real-projection", name): (
            tuple(row["old"]),
            tuple(row["expected"]),
        )
        for name, row in _bessel_round["cases"].items()
    }
)

_tanh_real = json.loads(
    (
        Path(__file__).parents[2] / "fuzz/functions/data/tanh_real_nonzero.json"
    ).read_text()
)
CORRECTIONS.update(
    {
        ("tanh.real-nonzero", name): (
            tuple(row["source_error"]),
            tuple(row["expected"]),
        )
        for name, row in _tanh_real["cases"].items()
    }
)
