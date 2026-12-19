"""Goldwasser–Micali decoding propagates modular residue failures."""

import pytest


from sympy_bela.sympy.crypto import decipher_gm


@pytest.mark.parametrize(
    "message, key", [([0, 0, 0], (1, -2)), ([2986, 399, 1832], (43, -2))]
)
def test_decipher_gm_does_not_mask_a_failed_residue_test(message, key):
    with pytest.raises(
        ValueError, match="base is not invertible for the given modulus"
    ):
        decipher_gm(message, key)
