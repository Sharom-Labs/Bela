"""Large RSA powers and CRT decryption keep the full residue domain."""

import importlib

rsa = importlib.import_module("sympy_bela.sympy.crypto.rsa")


def test_rsa_roundtrips_and_crt_fallbacks_keep_full_residue_domain():
    p, q = (1 << 521) - 1, (1 << 127) - 1  # Known Mersenne primes.
    modulus, exponent = p * q, 65537
    private = pow(exponent, -1, (p - 1) * (q - 1))
    for message in [0, 1, -5, modulus - 1, modulus, modulus + 1, 123457]:
        encrypted = rsa.encipher_rsa(message, (modulus, exponent))
        assert encrypted == pow(message, exponent, modulus)
        assert type(encrypted) is int
        for factors in [None, [p, q], [p, p], [p, q + 2], [], [modulus, 1]]:
            decrypted = rsa.decipher_rsa(encrypted, (modulus, private), factors)
            assert decrypted == message % modulus
            assert type(decrypted) is int
