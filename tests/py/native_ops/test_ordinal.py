import pytest
from sympy_bela.sympy.utilities.misc import ordinal


@pytest.mark.parametrize(
    ("number", "suffix"),
    [(112, "th"), (121, "st")],
)
def test_ordinal_suffixes(number, suffix):
    assert ordinal(number) == f"{number}{suffix}"


def test_ordinal():
    with pytest.raises(ValueError, match="not an integer"):
        ordinal(1.5)
