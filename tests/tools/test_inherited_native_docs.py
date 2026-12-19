"""Inherited slot documentation is explicit and never changes the cohort."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from sympy.polys.polyclasses import DMP

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))
from just.docs import gen_docstrings


def test_inherited_object_slot_doc_has_an_explicit_source():
    assert gen_docstrings.INHERITED_MEMBERS["sympy.polys.polyclasses.DMP"] == (
        "__ne__",
    )
    assert "__ne__" not in vars(DMP)
    assert DMP.__ne__ is object.__ne__
    assert gen_docstrings.member_doc(DMP.__ne__) == "Return self!=value."


def test_gaussian_inherited_ordering_docs_are_explicit_without_new_targets():
    from sympy.polys.domains.gaussiandomains import GaussianElement

    home = "sympy.polys.domains.gaussiandomains.GaussianElement"
    assert gen_docstrings.INHERITED_MEMBERS[home] == ("__le__", "__ge__")
    for name, text in (
        ("__le__", "Return self<=value."),
        ("__ge__", "Return self>=value."),
    ):
        assert name not in vars(GaussianElement)
        assert getattr(GaussianElement, name) is getattr(object, name)
        assert gen_docstrings.member_doc(getattr(GaussianElement, name)) == text
