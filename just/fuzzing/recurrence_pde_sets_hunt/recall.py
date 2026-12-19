"""Recall the concave polygon enclosure defect on two independently built artifacts."""

# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0", "sympy_bela"]
# ///
import os
import subprocess
import sys
from pathlib import Path

from run import backend


def probe():
    s = backend("sympy_bela")
    polygon = s.Polygon((0, 0), (4, 0), (4, 4), (3, 4), (3, 1), (1, 1), (1, 4), (0, 4))
    segment = s.Segment((s.Rational(1, 2), 3), (s.Rational(7, 2), 3))
    assert polygon.encloses_point(segment.p1) and polygon.encloses_point(segment.p2)
    assert not polygon.encloses_point(s.Point(2, 3))
    got = polygon.encloses(segment)
    print(f"notch-crossing segment enclosed: {got}")
    return int(got)


if __name__ == "__main__":
    if sys.argv[1] == "--probe":
        sys.exit(probe())
    for path, expected in zip(sys.argv[1:], (1, 0), strict=True):
        proc = subprocess.run(
            [sys.executable, str(Path(__file__).resolve()), "--probe"],
            env=os.environ | {"BELA_HUNT_EXTENSION": path},
            timeout=15,
            check=False,
        )
        assert proc.returncode == expected, (path, proc.returncode)
