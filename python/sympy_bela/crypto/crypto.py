"""SymPy's ``sympy.crypto.crypto``: classical ciphers and public-key
cryptosystems. The functions are the shared operation table's (their
alphabet handling and kernels are native); the RSA key constructors, which
raise a Python warning, are in ``rsa``."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.utilities.iterables import multiset, uniq
from sympy_bela.utilities.misc import as_int, filldedent, translate

from .alphabet import NonInvertibleCipherWarning, bifid5, bifid6, bifid10
from .morse import char_morse, morse_char
from .rsa import rsa_private_key, rsa_public_key

_module = sys.modules[__name__]
AZ = _r._native_function("AZ", _module)
padded_key = _r._native_function("padded_key", _module)
check_and_join = _r._native_function("check_and_join", _module)
cycle_list = _r._native_function("cycle_list", _module)
encipher_shift = _r._native_function("encipher_shift", _module)
decipher_shift = _r._native_function("decipher_shift", _module)
encipher_rot13 = _r._native_function("encipher_rot13", _module)
decipher_rot13 = _r._native_function("decipher_rot13", _module)
encipher_affine = _r._native_function("encipher_affine", _module)
decipher_affine = _r._native_function("decipher_affine", _module)
encipher_atbash = _r._native_function("encipher_atbash", _module)
decipher_atbash = _r._native_function("decipher_atbash", _module)
encipher_substitution = _r._native_function("encipher_substitution", _module)
encipher_vigenere = _r._native_function("encipher_vigenere", _module)
decipher_vigenere = _r._native_function("decipher_vigenere", _module)
encipher_railfence = _r._native_function("encipher_railfence", _module)
decipher_railfence = _r._native_function("decipher_railfence", _module)
encode_morse = _r._native_function("encode_morse", _module)
decode_morse = _r._native_function("decode_morse", _module)
encipher_hill = _r._native_function("encipher_hill", _module)
decipher_hill = _r._native_function("decipher_hill", _module)
encipher_bifid = _r._native_function("encipher_bifid", _module)
decipher_bifid = _r._native_function("decipher_bifid", _module)
bifid_square = _r._native_function("bifid_square", _module)
encipher_bifid5 = _r._native_function("encipher_bifid5", _module)
decipher_bifid5 = _r._native_function("decipher_bifid5", _module)
bifid5_square = _r._native_function("bifid5_square", _module)
encipher_bifid6 = _r._native_function("encipher_bifid6", _module)
decipher_bifid6 = _r._native_function("decipher_bifid6", _module)
bifid6_square = _r._native_function("bifid6_square", _module)
lfsr_sequence = _r._native_function("lfsr_sequence", _module)
lfsr_autocorrelation = _r._native_function("lfsr_autocorrelation", _module)
lfsr_connection_polynomial = _r._native_function("lfsr_connection_polynomial", _module)
elgamal_private_key = _r._native_function("elgamal_private_key", _module)
elgamal_public_key = _r._native_function("elgamal_public_key", _module)
encipher_elgamal = _r._native_function("encipher_elgamal", _module)
decipher_elgamal = _r._native_function("decipher_elgamal", _module)
dh_private_key = _r._native_function("dh_private_key", _module)
dh_public_key = _r._native_function("dh_public_key", _module)
dh_shared_key = _r._native_function("dh_shared_key", _module)
gm_private_key = _r._native_function("gm_private_key", _module)
gm_public_key = _r._native_function("gm_public_key", _module)
encipher_gm = _r._native_function("encipher_gm", _module)
decipher_gm = _r._native_function("decipher_gm", _module)
bg_private_key = _r._native_function("bg_private_key", _module)
bg_public_key = _r._native_function("bg_public_key", _module)
encipher_bg = _r._native_function("encipher_bg", _module)
decipher_bg = _r._native_function("decipher_bg", _module)
encipher_rsa = _r._native_function("encipher_rsa", _module)
decipher_rsa = _r._native_function("decipher_rsa", _module)
kid_rsa_public_key = _r._native_function("kid_rsa_public_key", _module)
kid_rsa_private_key = _r._native_function("kid_rsa_private_key", _module)
encipher_kid_rsa = _r._native_function("encipher_kid_rsa", _module)
decipher_kid_rsa = _r._native_function("decipher_kid_rsa", _module)
del _module

__all__ = [
    "AZ",
    "NonInvertibleCipherWarning",
    "as_int",
    "bg_private_key",
    "bg_public_key",
    "bifid5",
    "bifid5_square",
    "bifid6",
    "bifid6_square",
    "bifid10",
    "bifid_square",
    "char_morse",
    "check_and_join",
    "cycle_list",
    "decipher_affine",
    "decipher_atbash",
    "decipher_bg",
    "decipher_bifid",
    "decipher_bifid5",
    "decipher_bifid6",
    "decipher_elgamal",
    "decipher_gm",
    "decipher_hill",
    "decipher_kid_rsa",
    "decipher_railfence",
    "decipher_rot13",
    "decipher_rsa",
    "decipher_shift",
    "decipher_vigenere",
    "decode_morse",
    "dh_private_key",
    "dh_public_key",
    "dh_shared_key",
    "elgamal_private_key",
    "elgamal_public_key",
    "encipher_affine",
    "encipher_atbash",
    "encipher_bg",
    "encipher_bifid",
    "encipher_bifid5",
    "encipher_bifid6",
    "encipher_elgamal",
    "encipher_gm",
    "encipher_hill",
    "encipher_kid_rsa",
    "encipher_railfence",
    "encipher_rot13",
    "encipher_rsa",
    "encipher_shift",
    "encipher_substitution",
    "encipher_vigenere",
    "encode_morse",
    "filldedent",
    "gm_private_key",
    "gm_public_key",
    "kid_rsa_private_key",
    "kid_rsa_public_key",
    "lfsr_autocorrelation",
    "lfsr_connection_polynomial",
    "lfsr_sequence",
    "morse_char",
    "multiset",
    "padded_key",
    "rsa_private_key",
    "rsa_public_key",
    "translate",
    "uniq",
]
