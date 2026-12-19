"""Private Beam helpers served by the table retain their source docs."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from sympy.physics.continuum_mechanics.beam import Beam

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))
from just.docs import gen_docstrings


def test_private_beam_helper_is_documented_without_expanding_public_inventory():
    home = "sympy.physics.continuum_mechanics.beam.Beam"
    assert gen_docstrings.INHERITED_MEMBERS[home] == (
        "_get_I",
        "_solve_for_ild_equations",
    )
    assert not gen_docstrings.shown_member("_get_I")
    assert (
        "Helper function that returns the Second moment"
        in gen_docstrings.member_doc(Beam._get_I)
    )
