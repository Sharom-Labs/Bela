"""Seeded exact stencil and rotation guards on both installed frontends."""

import json
import subprocess
import sys
from pathlib import Path

import pytest

from just.fuzzing.hunt15_hunt.run import producer_backend
from just.fuzzing.hunt16_hunt.run import check_axis, generate, observe


def observe_nonrotation(lib):
    # Determinant one and trace minus one are not enough: this is not orthogonal.
    matrix = lib.Matrix([[0, 2, 0], [lib.Rational(1, 2), 0, 0], [0, 0, -1]])
    q = lib.Quaternion.from_rotation_matrix(matrix)
    return [str(q), lib.srepr(q)]


@pytest.fixture(scope="module", params=("native", "dialect"))
def producer(request):
    if request.param == "native":
        m, _ = producer_backend("native")
        return [observe(m, case) for case in generate()], observe_nonrotation(m)
    # Installing the SymPy alias freezes a startup dialect and installs a
    # persistent import finder. Keep both out of the parent pytest process.
    path = Path(__file__).resolve()
    child = subprocess.run(
        [
            sys.executable,
            "-c",
            "import runpy, sys; runpy.run_path(sys.argv[1], run_name='__main__')",
            str(path),
        ],
        cwd=path.parents[3],
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(child.stdout)


def case_id(case):
    if case["family"] == "rotations":
        return f"{case['model']}-{case['i']}-a{case['a']}"
    return f"{case['model']}-{case['i']}"


CASES = list(generate())


@pytest.mark.parametrize("index", range(len(CASES)), ids=list(map(case_id, CASES)))
def test_exact_certificate(producer, index):
    rows, _ = producer
    assert len(rows) == len(CASES)
    assert rows[index]["status"] == "pass", rows[index]


def test_axis_oracle_rejects_a_relative_sign_error_but_not_a_global_one():
    m, _ = producer_backend("reference")
    t = m.sqrt(2) / 2
    assert check_axis((0, t, -t, 0), (0, 1, -1, 0)) == "pass"
    assert check_axis((0, -t, t, 0), (0, 1, -1, 0)) == "pass"
    assert check_axis((0, t, t, 0), (0, 1, -1, 0)) == "wrong"


def test_half_turn_recovery_does_not_guess_for_nonrotation(producer):
    reference, _ = producer_backend("reference")
    _, nonrotation = producer
    assert nonrotation == observe_nonrotation(reference)


if __name__ == "__main__":
    m, activate = producer_backend("dialect")
    with activate():
        print(
            json.dumps(
                ([observe(m, case) for case in generate()], observe_nonrotation(m))
            )
        )
