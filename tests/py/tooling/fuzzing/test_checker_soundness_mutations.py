"""Probe every mutation category in the full nightly grid."""

import sys
from pathlib import Path

import pytest
import sympy_bela.sympy as sympy_bela

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))

from just.verification.checker_mutations import FULL, audit, failures

BATCH_SIZE = 10


@pytest.mark.slow
@pytest.mark.parametrize(
    ("start", "count"),
    [
        pytest.param(
            start, min(BATCH_SIZE, FULL - start), id=f"bela-independent-{start:02}"
        )
        for start in range(0, FULL, BATCH_SIZE)
    ],
)
def test_soundness_mutation_sample(start, count):
    assert not list(failures(*audit(sympy_bela, count, start=start), count))
