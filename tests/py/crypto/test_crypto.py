"""sympy.crypto (classical ciphers, RSA, LFSRs, public-key schemes)
against SymPy on random and handpicked arguments."""

import random
import warnings

import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.crypto.crypto as _bela_sympy_crypto_crypto  # noqa: F401 - load the submodule
import pytest
import sympy
import sympy.crypto.crypto
from case_batches import case_batches, run_cases

MSGS = ["", "ABC", "hello world", "Attack at DAWN!", "abcd 1234", "ZZZ", "QED", "a"]
ALPHABETS = [None, "ABCD", "1234", "ABCDEFGHIJ", "ABA", "abcdefghijklmnopqrstuvwxyz"]
PRIMES = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 43, 47, 53, 61]


def gen_cases():
    rng = random.Random(11)
    msg = lambda: repr(rng.choice(MSGS))
    alp = lambda: repr(rng.choice(ALPHABETS))
    word = lambda: repr(
        "".join(rng.choice("ABCDXYZab 1") for _ in range(rng.randint(0, 4)))
    )
    out = []
    for _ in range(80):
        k = rng.randint(-30, 30)
        out += [
            f"encipher_shift({msg()}, {k}, {alp()})",
            f"decipher_shift({msg()}, {k}, {alp()})",
            f"encipher_affine({msg()}, ({rng.randint(-9, 30)}, {k}), {alp()})",
            f"decipher_affine({msg()}, ({rng.randint(-9, 30)}, {k}), {alp()})",
            f"encipher_vigenere({msg()}, {word()}, {alp()})",
            f"decipher_vigenere({msg()}, {word()}, {alp()})",
            f"encipher_railfence({msg()}, {rng.randint(-1, 5)})",
            f"decipher_railfence({msg()}, {rng.randint(-1, 5)})",
            f"encipher_bifid({msg()}, {word()}, {rng.choice([None, 'ABCD', 'ABCDEFGHI', 'ABC'])!r})",
            f"decipher_bifid({msg()}, {word()}, {rng.choice([None, 'ABCD', 'ABCDEFGHI'])!r})",
            f"encipher_bifid5({msg()}, {word()})",
            f"decipher_bifid5({msg()}, {word()})",
            f"encipher_bifid6({msg()}, {word()})",
            f"decipher_bifid6({msg()}, {word()})",
            f"padded_key({word()}, {alp()})",
            f"check_and_join({word()}, {alp()}, filter={rng.choice([True, None])})",
            f"cycle_list({k}, {rng.randint(1, 6)})",
        ]
        n = rng.choice([1, 2, 3])
        mat = [rng.randint(-5, 9) for _ in range(n * n)]
        out += [
            f"encipher_hill({msg()}, Matrix({n}, {n}, {mat}), {alp()})",
            f"decipher_hill({msg()}, Matrix({n}, {n}, {mat}), {alp()})",
            f"Matrix({n}, {n}, {mat}).inv_mod({rng.choice([2, 5, 6, 26, 7])})",
        ]
        ps = rng.sample(PRIMES, rng.randint(1, 3)) + [rng.choice(PRIMES)] * rng.randint(
            0, 1
        )
        e = rng.choice([1, 3, 5, 7, 17, 65537])
        kw = rng.choice(
            [
                "",
                ", totient='Carmichael'",
                ", multipower=True",
                ", totient='Carmichael', index=2",
            ]
        )
        args = ", ".join(map(str, [*ps, e]))
        out += [
            f"rsa_public_key({args}{kw})",
            f"rsa_private_key({args}{kw})",
            f"decipher_rsa({rng.randint(0, 50)}, rsa_private_key({args}{kw}) or (1, 1), {ps})",
            f"kid_rsa_public_key({rng.randint(1, 9)}, {rng.randint(1, 9)}, {rng.randint(1, 9)}, {rng.randint(1, 9)})",
            f"kid_rsa_private_key({rng.randint(1, 9)}, {rng.randint(1, 9)}, {rng.randint(1, 9)}, {rng.randint(1, 9)})",
            f"encode_morse({msg()})",
        ]
        p = rng.choice([2, 3, 5, 7])
        key = [rng.randrange(p) for _ in range(rng.randint(1, 4))]
        fill = [rng.randrange(p) for _ in range(len(key))]
        seq = f"lfsr_sequence([F({p})(i) for i in {key}], [F({p})(i) for i in {fill}], {rng.randint(0, 15)})"
        out += [
            seq,
            f"lfsr_connection_polynomial({seq})",
            f"lfsr_autocorrelation({seq}, {rng.randint(1, 6)}, {rng.randint(0, 3)})",
        ]
        s = rng.randint(0, 10**6)
        p, q = rng.sample([3, 7, 11, 19, 23, 31, 43, 47, 59, 67], 2)
        out += [
            f"elgamal_private_key({rng.randint(2, 30)}, seed={s})",
            f"encipher_elgamal({rng.randint(0, 1030)}, (1031, 14, 565), seed={s})",
            f"dh_shared_key(dh_public_key(dh_private_key({rng.randint(3, 20)}, seed={s})), {rng.randint(0, 40)})",
            f"gm_public_key({p}, {q}, seed={s})",
            f"encipher_gm({rng.randint(0, 300)}, gm_public_key({p}, {q}, seed={s}), seed={s})",
            f"encipher_bg({rng.randint(0, 300)}, bg_public_key({p}, {q}), seed={s})",
            f"decipher_bg(encipher_bg({rng.randint(0, 300)}, bg_public_key({p}, {q})), ({p}, {q}))",
        ]
    return out


CASES = sorted(set(gen_cases())) + [
    "AZ('hello world')",
    "AZ(['ab c', 'x'])",
    "bifid5_square('gold bug')",
    "bifid6_square('B0')",
    "bifid_square('abcd')",
    "bifid_square('abcde')",
    "encipher_substitution('ABC', 'BAC', 'ABC')",
    "encipher_substitution('ABC', {'A': 'xx'})",
    "decode_morse('-.-|.|-.--')",
    "decode_morse('.....----')",
    "lfsr_connection_polynomial([F(2)(0)] * 4)",
    "lfsr_connection_polynomial([F(2)(i) for i in [1, 0, 0]])",
    "lfsr_sequence(1, [1], 1)",
    "Matrix([[1, 2], [3, 5], [1, 1]]).inv_mod(5)",
    "Matrix([[1, 2], [3, 5]]).inv_mod(1)",
    "Matrix([[1, 2], [3, 5]]).inv_mod(0)",
    "Matrix([[1, 2], [3, 5]]).inv_mod(2.5)",
    "Matrix([[Rational(1, 2), 2], [3, 5]]).inv_mod(7)",
    "ImmutableMatrix([[1, 2], [3, 5]]).inv_mod(7)",
    "gm_private_key(13, 15)",
    "bg_private_key(13, 17)",
    "rsa_public_key(2, 3, 4, 7, totient='Euler')",
    "rsa_public_key(6, 35, 5)",
    "rsa_public_key(5, 3, 3, totient='x')",
    "rsa_public_key(5, 3, 3, index=1)",
    "dh_shared_key((1031, 14, 565), 2000)",
    "encipher_elgamal(-1, (1031, 14, 565))",
    "repr(FF(7)(10)), str(FF(7)(-1)), FF(7)(3) / FF(7)(2), FF(7)(3) ** -1, FF(7)",
]


def norm(M, r):
    if isinstance(r, (str, int, bool)) or r is None:
        return r
    if isinstance(r, (list, tuple)):
        return type(r).__name__, [norm(M, v) for v in r]
    if type(r).__name__.startswith(("ModularInteger", "SymmetricModularInteger")):
        return repr(r)
    if type(r).__name__ == "FiniteField":
        return str(r)
    return type(r).__name__, M.srepr(r)


def run(M, src):
    ns = dict(vars(M.crypto.crypto))
    ns.update(
        Matrix=M.Matrix,
        ImmutableMatrix=M.ImmutableMatrix,
        Rational=M.Rational,
        FF=M.FF,
        F=M.FF,
    )
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    return norm(M, r)


@pytest.mark.parametrize("batch", case_batches(CASES))
def test_same_as_sympy(batch):
    run_cases(batch, _test_same_as_sympy)


def _test_same_as_sympy(src):
    expected = run(sympy, src)
    if src == "Matrix([[1, 2], [3, 5]]).inv_mod(1)":
        # The zero ring has a single matrix of each shape; its zero matrix
        # is also its identity. See symmetric-factorizations-contaminate-compatible-zero-pivots.md.
        assert expected == "ERR IndexError: list index out of range"
        expected = norm(sympy_bela, sympy_bela.zeros(2))
    assert run(sympy_bela, src) == expected


@pytest.mark.parametrize("name", ["dh_private_key", "elgamal_private_key"])
def test_large_key_generation_preserves_seeded_output_on_repeat(name):
    def snapshots(engine):
        operation = getattr(engine.crypto.crypto, name)
        return [
            tuple((type(x).__name__, str(x), engine.srepr(x)) for x in key)
            for key in (operation(digit=100, seed=seed) for seed in (42, 87, 42))
        ]

    assert snapshots(sympy_bela) == snapshots(sympy)


@pytest.mark.parametrize("name", ["encipher_rsa", "decipher_rsa"])
def test_rsa_key_tuple_subclass_uses_live_iterator(name):
    rsa = getattr(sympy_bela.crypto.crypto, name)

    class Key(tuple):
        def __iter__(self):
            yield 55
            yield 3

    result = rsa(7, Key((77, 5)))
    assert type(result) is int
    assert result == pow(7, 3, 55)


_RSA_MODULI = [
    0,
    1,
    -1,
    17,
    -17,
    55,
    -55,
    256,
    (1 << 255) - 19,
    (1 << 256) + 1,
    -((1 << 256) + 1),
    (1 << 521) - 1,
    2**127 - 1,
]
_RSA_EXPONENTS = [-3, -1, 0, 1, 3, 5, 65535, 65536, 65537, (1 << 180) + 129]
_RSA_MESSAGES = [0, 1, -7, 5, 17, -17, 19, (1 << 270) + 13, 2**130 + 1]


@pytest.mark.parametrize("name", ["encipher_rsa", "decipher_rsa"])
def test_rsa_plain_integer_key_matches_builtin_pow(name):
    """Signed, zero and huge operands give pow()'s value or its exact error."""
    rsa = getattr(sympy_bela.crypto.crypto, name)
    for modulus in _RSA_MODULI:
        for exponent in _RSA_EXPONENTS:
            for message in _RSA_MESSAGES:
                key = (modulus, exponent)
                try:
                    expected = pow(message, exponent, modulus)
                except ValueError as error:
                    with pytest.raises(ValueError) as actual:
                        rsa(message, key)
                    assert str(actual.value) == str(error), (message, key)
                else:
                    result = rsa(message, key)
                    assert result == expected, (message, key)
                    assert type(result) is int


@pytest.mark.parametrize("rails", [2**63, 2**64 + 1])
def test_decipher_railfence_rejects_unrepresentable_rail_counts(rails):
    from sympy_bela.sympy.crypto import decipher_railfence

    with pytest.raises(OverflowError, match="too large to convert to C ssize_t"):
        decipher_railfence("hlowrdel ol", rails)


def test_railfence_does_not_allocate_unused_rails():
    from sys import maxsize

    from sympy_bela.sympy.crypto import decipher_railfence, encipher_railfence

    for function in (encipher_railfence, decipher_railfence):
        assert function("hello world", maxsize) == "hello world"
        with pytest.raises(StopIteration):
            function("hello world", -(2**80))


@pytest.mark.parametrize("sequence, shift", [([], 0), ([1, 0, 1], 2)])
def test_lfsr_autocorrelation_zero_period_is_symbolic_nan(sequence, shift):
    assert sympy_bela.crypto.crypto.lfsr_autocorrelation(sequence, 0, shift) is sympy_bela.nan
