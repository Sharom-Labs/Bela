"""RSA key constructors and cipher compatibility exports (native kernels)."""

import sys as _sys

import sympy_bela._sympy_bela as _r

__all__ = ["decipher_rsa", "encipher_rsa", "rsa_private_key", "rsa_public_key"]
rsa_public_key = _r._native_function("rsa_public_key", _sys.modules[__name__])
rsa_private_key = _r._native_function("rsa_private_key", _sys.modules[__name__])

# Compatibility exports; all public cipher mathematics uses the shared table.
import sys as _sys

encipher_rsa = _r._native_function("encipher_rsa", _sys.modules[__name__])
decipher_rsa = _r._native_function("decipher_rsa", _sys.modules[__name__])


def _modular_power(base, exponent, modulus):
    if (
        type(base) is int
        and type(exponent) is int
        and type(modulus) is int
        and exponent > 65535
        and modulus > 0
        and modulus.bit_length() >= 256
        and modulus & 1
    ):
        return _r.nt_pow_mod(base, exponent, modulus)
    return pow(base, exponent, modulus)
