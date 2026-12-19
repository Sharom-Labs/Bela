# /// script
# requires-python = ">=3.12"
# dependencies = ["mpmath==1.3.0"]
# ///
"""Golden arbitrary-exponent arithmetic vectors from pure-Python mpmath.

uv run crates/bela-mp/gen/wide_vectors.py > crates/bela-mp/tests/data/wide.txt
"""

import mpmath.libmp as L

assert L.BACKEND == "python"


def enc(x):
    return ",".join(map(str, x))


def emit(op, prec, rnd, args, fn, *call):
    """Print one vector: `fn(*call)` evaluated now, so loop values are bound."""
    try:
        result = fn(*call)
        want = enc(result) if isinstance(result, tuple) else result
    except Exception as exc:  # noqa: BLE001 - record mpmath's exception
        want = f"err:{type(exc).__name__}"
    print(op, prec, rnd, *args, "=>", want)


for e in [
    2**63 - 1,
    2**63,
    -(2**63),
    -(2**63) - 1,
    10**40,
    -(10**40),
    10**1084,
    -(10**1084),
]:
    for prec in [5, 53, 200]:
        for rnd in "nfcud":
            a = (0, 12345, e, 14)
            b = (1, 12343, e - 3, 14)
            for op, fn in [
                ("add", L.mpf_add),
                ("sub", L.mpf_sub),
                ("mul", L.mpf_mul),
                ("div", L.mpf_div),
                ("hypot", L.mpf_hypot),
                ("mod", L.mpf_mod),
            ]:
                emit(op, prec, rnd, [enc(a), enc(b)], fn, a, b, prec, rnd)
            for op, fn in [
                ("sqrt", L.mpf_sqrt),
                ("floor", L.mpf_floor),
                ("nint", L.mpf_nint),
                ("pos", L.mpf_pos),
            ]:
                emit(op, prec, rnd, [enc(a)], fn, a, prec, rnd)
            for n in [-3, 2, 3, 2**64 + 1]:
                emit(
                    "pow_int",
                    prec,
                    rnd,
                    [enc(a), f"i:{n}"],
                    L.mpf_pow_int,
                    a,
                    n,
                    prec,
                    rnd,
                )
            emit(
                "sum",
                prec,
                rnd,
                [enc(a), enc(b), enc(L.fone)],
                L.mpf_sum,
                [a, b, L.fone],
                prec,
                rnd,
            )
            if e < 0:
                emit(
                    "to_int",
                    prec,
                    rnd,
                    [enc(a)],
                    lambda a, rnd: f"i:{L.to_int(a, rnd)}",
                    a,
                    rnd,
                )
    # Decimal rendering requires only bounded mantissas, even at 1084-digit exponents.
    for e2 in [e, e + 1]:
        a = (0, 12345, e2, 14)
        emit("to_str", 17, "n", [enc(a)], lambda a: "s:" + L.to_str(a, 17), a)
        text = "1.2345e" + str(e2)
        emit(
            "from_str",
            53,
            "n",
            ["s:" + text],
            L.from_str,
            text,
            53,
            L.round_nearest,
        )

# exp needs unbounded *output* exponents even when its input magnitude is modest.
for e in [63, 64, 100, 3600]:
    for sign in [0, 1]:
        for prec in [53] if e == 3600 else [5, 53, 200, 700]:
            for rnd in "n" if e == 3600 else "nfcud":
                a = (sign, 12345, e, 14)
                emit("exp", prec, rnd, [enc(a)], L.mpf_exp, a, prec, rnd)
                b = L.from_rational(7, 13, prec)
                if not sign:
                    emit(
                        "pow",
                        prec,
                        rnd,
                        [enc(a), enc(b)],
                        L.mpf_pow,
                        a,
                        b,
                        prec,
                        rnd,
                    )
for e in [2**63, -(2**63) - 1, 10**40, -(10**40), 10**1084, -(10**1084)]:
    for prec in [53, 200, 700]:
        for rnd in "nfcud":
            a = (0, 12345, e, 14)
            emit("log", prec, rnd, [enc(a)], L.mpf_log, a, prec, rnd)
            if e < 0:
                emit("exp", prec, rnd, [enc(a)], L.mpf_exp, a, prec, rnd)
