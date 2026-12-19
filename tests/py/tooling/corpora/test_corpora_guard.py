"""Guard: corpus problems bela answers correctly stay correct.

``tests/corpora/known_good.jsonl`` holds converted problems (FriCAS, Reduce,
Fungrim; licences in ``tests/corpora/LICENSES/``) that bela answered
correctly and quickly in a ``just cas-corpora run``. It is append-only, like the
other guard lists: add problems as they start passing, never remove or
re-sort them. Each is run through bela and judged mathematically by the
same code as the corpus runner (``just/corpora/_corpora_worker.py``).
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "just"))

GUARD = ROOT / "tests" / "corpora" / "known_good.jsonl"
PROBLEMS = [json.loads(line) for line in GUARD.read_text().splitlines() if line.strip()]


@pytest.mark.parametrize("problem", PROBLEMS, ids=[p["id"] for p in PROBLEMS])
def test_known_good_problem(problem):
    from just.corpora import _corpora_worker as W

    res = W.run("sympy_bela", problem)
    assert res["status"] != "error", res.get("error")
    verdict = W.judge(problem, res)
    assert verdict["verdict"] == "correct", (res.get("str"), verdict)


def test_guard_ids_are_unique():
    ids = [p["id"] for p in PROBLEMS]
    assert len(ids) == len(set(ids))
