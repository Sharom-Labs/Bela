"""Blum–Goldwasser decoding reports a missing CRT inverse."""

import pytest

from sympy_bela.sympy.crypto import decipher_bg


@pytest.mark.parametrize(
    "message, key",
    [(([0, 1, 0, 1], 0), (2, 2)), (([0, 3, 0, 1], 1337), (42, 10))],
)
def test_decipher_bg_reports_the_missing_crt_inverse(message, key):
    with pytest.raises(ZeroDivisionError, match=r"invert\(\) no inverse exists"):
        decipher_bg(message, key)
