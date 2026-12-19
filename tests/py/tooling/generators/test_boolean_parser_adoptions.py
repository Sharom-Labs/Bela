"""Reference adoptions are exact-input, fail-closed and descriptor-pinned."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
from boolean_parser_adoptions import DATA, boolean_parser_expected


@pytest.mark.parametrize("case", DATA["cases"])
def test_adoption_requires_the_unchanged_114_result(case):
    assert (
        boolean_parser_expected(case["input"], case["options"], case["reference"])
        == case["master"]
    )
    with pytest.raises(AssertionError):
        boolean_parser_expected(case["input"], case["options"], "changed reference")


@pytest.mark.parametrize("case", DATA["cases"])
def test_adoption_does_not_cover_changed_inputs_or_options(case):
    sentinel = "unadopted result"
    assert (
        boolean_parser_expected(case["input"] + " + x", case["options"], sentinel)
        == sentinel
    )
    assert (
        boolean_parser_expected(case["input"], {"evaluate": True}, sentinel) == sentinel
    )
    assert (
        boolean_parser_expected(
            case["input"], {"evaluate": False, "strict": True}, sentinel
        )
        == sentinel
    )
