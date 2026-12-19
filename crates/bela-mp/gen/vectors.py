# /// script
# requires-python = ">=3.12"
# dependencies = ["mpmath==1.3.0"]
# ///
"""Generate golden test vectors for bela-mp from mpmath's libmp.

Each line is `op prec rnd arg... => result`, where an mpf is written
`sign,man,exp,bc`, an integer as `i:n` and a string as `s:text`. A result
of `err:Name` means mpmath raised that exception.

    uv run crates/bela-mp/gen/vectors.py > crates/bela-mp/tests/data/vectors.txt

"""

import random
import sys

import mpmath.libmp as L

assert L.BACKEND == "python", "vectors must come from the pure-Python backend"

RNDS = ["n", "f", "c", "u", "d"]
PRECS = [1, 2, 5, 10, 24, 53, 64, 100, 113, 200, 333, 600, 1000]


def enc(x):
    if isinstance(x, tuple) and len(x) == 4:
        s, m, e, b = x
        return f"{s},{int(m)},{e},{b}"
    if isinstance(x, tuple):
        return "(" + ";".join(enc(v) for v in x) + ")"
    if isinstance(x, str):
        return "s:" + x
    return f"i:{int(x)}"


def rand_mpf(rng, special=0.05):
    r = rng.random()
    if r < special:
        return rng.choice([L.fzero, L.finf, L.fninf, L.fnan, L.fone, L.fnone])
    bits = rng.choice([1, 2, 3, 8, 24, 53, 54, 64, 100, 200, 400])
    man = rng.getrandbits(bits) | 1
    exp = (
        rng.randint(-bits - 60, 60) if rng.random() < 0.8 else rng.randint(-3000, 3000)
    )
    sign = rng.randint(0, 1)
    return L.from_man_exp(-man if sign else man, exp)


def unit_mpf(rng):
    """A number in (-1, 1), for functions with that domain."""
    bits = rng.choice([1, 8, 53, 100])
    man = rng.getrandbits(bits) | 1
    exp = -bits - rng.randint(0, 20)
    sign = rng.randint(0, 1)
    return L.from_man_exp(-man if sign else man, exp)


def call_psi(f, m, z, prec, rnd):
    """``mpf_psi``/``mpc_psi``; left of the origin, where bela-mp uses the
    reflection formula, the correctly rounded value instead: mpmath's
    recurrence loses digits there to cancellation (``psi(12, -99.5)`` is
    -3.99e-17, mpmath gives 7.1e-10) and the distance to a nearby pole."""
    re = z[0] if len(z) == 2 else z
    # mpmath's sign bit is re[0].
    if m == 0 or not re[0]:
        return call(f, m, z, prec, rnd)
    try:
        exact = f(m, z, 2500, "n")
    except ZeroDivisionError:  # a pole
        return call(f, m, z, prec, rnd)
    parts = [L.mpf_pos(x, prec, rnd) for x in (exact if len(z) == 2 else [exact])]
    return enc(tuple(parts) if len(z) == 2 else parts[0])


def call(f, *args):
    try:
        return enc(f(*args))
    except Exception as e:  # noqa: BLE001 - record mpmath's exception
        return "err:" + type(e).__name__


UNARY = {
    "sqrt": L.mpf_sqrt,
    "exp": L.mpf_exp,
    "log": L.mpf_log,
    "sin": L.mpf_sin,
    "cos": L.mpf_cos,
    "tan": L.mpf_tan,
    "atan": L.mpf_atan,
    "asin": L.mpf_asin,
    "acos": L.mpf_acos,
    "sinh": L.mpf_sinh,
    "cosh": L.mpf_cosh,
    "tanh": L.mpf_tanh,
    "asinh": L.mpf_asinh,
    "acosh": L.mpf_acosh,
    "atanh": L.mpf_atanh,
    "cbrt": L.mpf_cbrt,
    "cos_pi": L.mpf_cos_pi,
    "sin_pi": L.mpf_sin_pi,
    "pos": L.mpf_pos,
    "floor": lambda x, p, r: L.mpf_floor(x, p, r),
    "nint": lambda x, p, r: L.mpf_nint(x, p, r),
}

BINARY = {
    "add": L.mpf_add,
    "sub": L.mpf_sub,
    "mul": L.mpf_mul,
    "div": L.mpf_div,
    "mod": L.mpf_mod,
    "atan2": L.mpf_atan2,
    "pow": L.mpf_pow,
    "hypot": L.mpf_hypot,
    "log_hypot": L.mpf_log_hypot,
}


def main():
    rng = random.Random(int(sys.argv[1]) if len(sys.argv) > 1 else 1)
    out = []
    for _ in range(4000):
        prec, rnd = rng.choice(PRECS), rng.choice(RNDS)
        name = rng.choice(list(BINARY))
        a, b = rand_mpf(rng), rand_mpf(rng)
        if name == "pow" and b[2] + b[3] > 20:
            b = unit_mpf(rng)
        if name in ("pow", "log_hypot", "hypot", "atan2") and prec > 333:
            prec = 200
        out.append(
            f"{name} {prec} {rnd} {enc(a)} {enc(b)} => {call(BINARY[name], a, b, prec, rnd)}"
        )
    for _ in range(6000):
        prec, rnd = rng.choice(PRECS), rng.choice(RNDS)
        name = rng.choice(list(UNARY))
        a = (
            unit_mpf(rng)
            if name in ("asin", "acos", "atanh") and rng.random() < 0.7
            else rand_mpf(rng)
        )
        if name not in ("pos", "floor", "nint", "sqrt") and abs(a[2] + a[3]) > 200:
            a = unit_mpf(rng)
        # Exponents are 64-bit in bela-mp: keep exp(x) representable.
        if name in ("exp", "sinh", "cosh", "tanh") and a[2] + a[3] > 50:
            a = unit_mpf(rng)
        out.append(f"{name} {prec} {rnd} {enc(a)} => {call(UNARY[name], a, prec, rnd)}")
    for _ in range(1500):
        prec, rnd = rng.choice(PRECS), rng.choice(RNDS)
        a = rand_mpf(rng)
        n = rng.choice([-7, -3, -2, -1, 0, 1, 2, 3, 5, 17, 100, 1001])
        out.append(
            f"pow_int {prec} {rnd} {enc(a)} i:{n} => {call(L.mpf_pow_int, a, n, prec, rnd)}"
        )
    for _ in range(800):
        prec, rnd = rng.choice(PRECS[:9]), rng.choice(RNDS)
        a = rand_mpf(rng)
        n = rng.choice([2, 3, 4, 5, 7, 25, -2, -3])
        out.append(
            f"nthroot {prec} {rnd} {enc(a)} i:{n} => {call(L.mpf_nthroot, a, n, prec, rnd)}"
        )
    for prec in [1, 2, 10, 53, 64, 100, 200, 1000, 3000]:
        for rnd in RNDS:
            for name, f in [
                ("pi", L.mpf_pi),
                ("e", L.mpf_e),
                ("ln2", L.mpf_ln2),
                ("ln10", L.mpf_ln10),
            ]:
                out.append(f"{name} {prec} {rnd} => {call(f, prec, rnd)}")
    for _ in range(2000):
        a = rand_mpf(rng)
        dps = rng.choice([1, 3, 6, 15, 17, 20, 30, 50])
        out.append(f"to_str {dps} n {enc(a)} => {call(L.to_str, a, dps)}")
    for _ in range(1000):
        prec, rnd = rng.choice(PRECS), rng.choice(RNDS)
        digits = "".join(rng.choice("0123456789") for _ in range(rng.randint(1, 25)))
        lit = (
            rng.choice(["", "-"])
            + digits[:1]
            + "."
            + digits[1:]
            + rng.choice(["", f"e{rng.randint(-30, 30)}", f"e{rng.randint(-500, 500)}"])
        )
        out.append(
            f"from_str {prec} {rnd} s:{lit} => {call(L.from_str, lit, prec, rnd)}"
        )
    for _ in range(1000):
        x = rng.choice(
            [
                rng.uniform(-10, 10),
                rng.uniform(-1e300, 1e300),
                rng.random() * 1e-310,
                float(rng.getrandbits(60)),
            ]
        )
        prec, rnd = rng.choice(PRECS), rng.choice(RNDS)
        out.append(
            f"from_float {prec} {rnd} s:{x!r} => {call(L.from_float, x, prec, rnd)}"
        )
        a = rand_mpf(rng)
        out.append(f"to_float 53 {rnd} {enc(a)} => s:{L.to_float(a, rnd=rnd)!r}")
    cu = {
        "c_sqrt": L.mpc_sqrt,
        "c_exp": L.mpc_exp,
        "c_log": L.mpc_log,
        "c_cos": L.mpc_cos,
        "c_sin": L.mpc_sin,
        "c_tan": L.mpc_tan,
        "c_cosh": L.mpc_cosh,
        "c_sinh": L.mpc_sinh,
        "c_tanh": L.mpc_tanh,
        "c_atan": L.mpc_atan,
        "c_asin": L.mpc_asin,
        "c_acos": L.mpc_acos,
        "c_asinh": L.mpc_asinh,
        "c_acosh": L.mpc_acosh,
        "c_atanh": L.mpc_atanh,
        "c_abs": L.mpc_abs,
        "c_arg": L.mpc_arg,
        "c_cos_pi": L.mpc_cos_pi,
        "c_sin_pi": L.mpc_sin_pi,
        "c_cbrt": L.mpc_cbrt,
        "c_reciprocal": L.mpc_reciprocal,
        "c_square": L.mpc_square,
    }
    cb = {
        "c_add": L.mpc_add,
        "c_sub": L.mpc_sub,
        "c_mul": L.mpc_mul,
        "c_div": L.mpc_div,
        "c_pow": L.mpc_pow,
    }

    def rand_mpc():
        a = rand_mpf(rng, 0.02)
        b = rand_mpf(rng, 0.02)
        if rng.random() < 0.1:
            b = L.fzero
        if rng.random() < 0.1:
            a = L.fzero
        # keep magnitudes moderate for exponential-type functions
        if abs(a[2] + a[3]) > 40:
            a = unit_mpf(rng)
        if abs(b[2] + b[3]) > 40:
            b = unit_mpf(rng)
        return (a, b)

    for _ in range(5000):
        prec, rnd = rng.choice(PRECS[:11]), rng.choice(RNDS)
        name = rng.choice(list(cu))
        z = rand_mpc()
        out.append(f"{name} {prec} {rnd} {enc(z)} => {call(cu[name], z, prec, rnd)}")
    for _ in range(3000):
        prec, rnd = rng.choice(PRECS[:11]), rng.choice(RNDS)
        name = rng.choice(list(cb))
        z, w = rand_mpc(), rand_mpc()
        if name == "c_pow":
            w = (unit_mpf(rng), rng.choice([L.fzero, unit_mpf(rng)]))
        out.append(
            f"{name} {prec} {rnd} {enc(z)} {enc(w)} => {call(cb[name], z, w, prec, rnd)}"
        )
    for _ in range(1500):
        prec, rnd = rng.choice(PRECS[:11]), rng.choice(RNDS)
        z = rand_mpc()
        n = rng.choice([-3, -2, -1, 0, 1, 2, 3, 5, 17])
        out.append(
            f"c_pow_int {prec} {rnd} {enc(z)} i:{n} => {call(L.mpc_pow_int, z, n, prec, rnd)}"
        )
        p2 = rng.choice([unit_mpf(rng), L.fhalf, L.from_int(3), L.from_man_exp(-3, -1)])
        out.append(
            f"c_pow_mpf {prec} {rnd} {enc(z)} {enc(p2)} => {call(L.mpc_pow_mpf, z, p2, prec, rnd)}"
        )
        n = rng.choice([2, 3, 4, 5, 7, 25, -2, -3])
        out.append(
            f"c_nthroot {prec} {rnd} {enc(z)} i:{n} => {call(L.mpc_nthroot, z, n, prec, rnd)}"
        )
    for prec in [1, 2, 10, 53, 64, 100, 200, 1000, 3000]:
        for rnd in RNDS:
            for name, f in [
                ("euler", L.mpf_euler),
                ("catalan", L.mpf_catalan),
                ("phi", L.mpf_phi),
            ]:
                out.append(f"{name} {prec} {rnd} => {call(f, prec, rnd)}")
    gamma_section(rng, out)
    zeta_section(rng, out)
    text = "\n".join(out)
    if "--out" in sys.argv:  # a shell `>` would re-encode (PowerShell) or add CRLF
        with open(
            sys.argv[sys.argv.index("--out") + 1], "w", encoding="utf-8", newline="\n"
        ) as f:
            f.write(text + "\n")
    else:
        print(text)


GPRECS = [53] * 6 + [100] * 4 + [200] * 4 + [10, 24, 64, 113, 333, 600, 1000]


def gamma_arg(rng, big=False):
    """A real argument exercising gamma's code paths."""
    r = rng.random()
    if r < 0.12:
        return L.from_int(
            rng.choice(
                [1, 2, 3, 5, 10, 20, 99, 149, 150, 151, 200, 500, 1000, 3000, 10**5]
            )
        )
    if r < 0.18:
        return L.from_int(-rng.randint(0, 30))
    if r < 0.3:
        k = rng.choice([0, 1, 2, 3, 7, 20, 50, 99, 100, 150, 400])
        return L.from_man_exp((2 * k + 1) * rng.choice([1, -1]), -1)
    if r < 0.38:
        # near a pole or zero
        k = rng.randint(0, 20)
        eps = L.from_man_exp(
            rng.getrandbits(20) | 1, -rng.choice([25, 40, 60, 90, 200, 400])
        )
        return L.mpf_add(
            L.from_int(-k), eps if rng.random() < 0.5 else L.mpf_neg(eps), 2000
        )
    if r < 0.46:
        # near 1 and 2 (loggamma cancellation)
        c = L.from_int(rng.choice([1, 2]))
        eps = L.from_man_exp(rng.getrandbits(30) | 1, -rng.choice([35, 50, 80, 150]))
        return L.mpf_add(c, eps if rng.random() < 0.5 else L.mpf_neg(eps), 2000)
    if r < 0.52:
        # tiny
        return L.from_man_exp(
            rng.choice([1, -1]) * (rng.getrandbits(40) | 1),
            -rng.choice([50, 100, 300, 1200]),
        )
    if r < 0.62 or big:
        # large: Stirling's series
        hi = 80 if big else 20
        bits = rng.choice([8, 30, 53, 100])
        man = rng.getrandbits(bits) | 1
        e = rng.randint(7, hi) - bits
        return L.from_man_exp(man if rng.random() < 0.8 else -man, e)
    bits = rng.choice([3, 10, 53, 100, 200])
    man = rng.getrandbits(bits) | 1
    e = rng.randint(-bits - 4, 7 - bits)
    return L.from_man_exp(man if rng.random() < 0.7 else -man, e)


def gamma_carg(rng):
    r = rng.random()
    re = gamma_arg(rng)
    if abs(re[2] + re[3]) > 12:
        re = L.from_man_exp(rng.getrandbits(40) | 1, -40 + rng.randint(-3, 5))
        if rng.random() < 0.4:
            re = L.mpf_neg(re)
    if r < 0.2:
        im = L.from_man_exp(
            rng.choice([1, -1]) * (rng.getrandbits(30) | 1),
            -rng.choice([40, 70, 120, 300]),
        )
    elif r < 0.3:
        im = L.fzero if rng.random() < 0.5 else L.from_int(rng.randint(1, 3))
        re = rng.choice([re, L.fzero])
    elif r < 0.4:
        im = L.from_man_exp(
            rng.choice([1, -1]) * (rng.getrandbits(20) | 1), rng.randint(-10, 0)
        )
        im = L.mpf_add(im, L.from_int(rng.choice([-80, -30, 30, 60])), 200)
    else:
        bits = rng.choice([5, 30, 53, 100])
        im = L.from_man_exp(
            rng.choice([1, -1]) * (rng.getrandbits(bits) | 1),
            rng.randint(-bits - 3, 5 - bits),
        )
    return (re, im)


def gamma_section(rng, out):
    # Fresh caches are not needed: the Rust test replays every line in order.
    real = {
        "gamma": L.mpf_gamma,
        "rgamma": L.mpf_rgamma,
        "factorial": L.mpf_factorial,
        "loggamma": L.mpf_loggamma,
        "psi0": L.mpf_psi0,
        "harmonic": L.mpf_harmonic,
    }
    for _ in range(4500):
        prec, rnd = rng.choice(GPRECS), rng.choice(RNDS)
        name = rng.choice(list(real))
        a = gamma_arg(rng, big=(name == "loggamma" and rng.random() < 0.2))
        if name == "loggamma" and rng.random() < 0.7:
            a = L.mpf_abs(a)
        if name in ("psi0", "harmonic") and abs(a[2] + a[3]) > 40:
            a = gamma_arg(rng)
        out.append(f"{name} {prec} {rnd} {enc(a)} => {call(real[name], a, prec, rnd)}")
    for _ in range(800):
        prec, rnd = rng.choice(GPRECS[:-3]), rng.choice(RNDS)
        m = rng.choice([0, 1, 1, 2, 3, 4, 7, 12])
        a = gamma_arg(rng)
        if a[2] + a[3] > 25:
            a = L.from_man_exp(rng.getrandbits(40) | 1, -30)
        out.append(
            f"psi {prec} {rnd} i:{m} {enc(a)} => {call_psi(L.mpf_psi, m, a, prec, rnd)}"
        )
    for _ in range(400):
        prec = rng.choice(GPRECS)
        n = rng.choice(
            [
                rng.randint(0, 60),
                2 * rng.randint(0, 600),
                2 * rng.randint(0, 1500),
                3001,
                3002,
                4000,
                6000,
            ]
        )
        rnd = rng.choice(RNDS + ["none"])
        r = None if rnd == "none" else rnd
        out.append(
            f"bernoulli {prec} {rnd} i:{n} => {call(L.mpf_bernoulli, n, prec, r)}"
        )
    for n in list(range(40)) + [100, 101, 250, 400]:
        out.append(f"bernfrac 0 n i:{n} => {call(L.bernfrac, n)}")
    for _ in range(200):
        prec, rnd = rng.choice(GPRECS), rng.choice(RNDS)
        s = rng.choice(
            [0, -1, -3, -10, 1, 2, 3, 4, 5, 7, 10, 20, 31, 50, 100, 200, 400]
        )
        out.append(
            f"zeta_int {prec} {rnd} i:{s} => {call(L.mpf_zeta_int, s, prec, rnd)}"
        )
    cplx = {
        "c_gamma": L.mpc_gamma,
        "c_rgamma": L.mpc_rgamma,
        "c_factorial": L.mpc_factorial,
        "c_loggamma": L.mpc_loggamma,
        "c_psi0": L.mpc_psi0,
        "c_harmonic": L.mpc_harmonic,
    }
    for _ in range(4000):
        prec, rnd = rng.choice(GPRECS), rng.choice(RNDS)
        name = rng.choice(list(cplx))
        z = gamma_carg(rng)
        if name == "c_loggamma" and rng.random() < 0.1:
            z = (
                L.from_int(rng.randint(-(10**8), 10**8)),
                L.from_int(rng.randint(-(10**8), 10**8)),
            )
        out.append(f"{name} {prec} {rnd} {enc(z)} => {call(cplx[name], z, prec, rnd)}")
    for _ in range(600):
        prec, rnd = rng.choice(GPRECS[:-3]), rng.choice(RNDS)
        m = rng.choice([1, 1, 2, 3, 5, 9])
        z = gamma_carg(rng)
        out.append(
            f"c_psi {prec} {rnd} i:{m} {enc(z)} => {call_psi(L.mpc_psi, m, z, prec, rnd)}"
        )


def zeta_section(rng, out):
    """mpf_zeta at real arguments: Borwein's series, the reflection formula,
    integers, the pole at 1 and arguments where the first term vanishes."""
    for _ in range(700):
        prec, rnd = rng.choice(GPRECS[:-2]), rng.choice(RNDS)
        r = rng.random()
        if r < 0.15:
            s = L.from_int(rng.randint(-20, 60))
        elif r < 0.25:
            eps = L.from_man_exp(
                rng.getrandbits(20) | 1, -rng.choice([10, 30, 60, 150])
            )
            s = L.mpf_add(L.fone, eps if rng.random() < 0.5 else L.mpf_neg(eps), 2000)
        elif r < 0.32:
            s = L.from_man_exp(rng.getrandbits(30) | 1, rng.randint(-5, 40))
        elif r < 0.4:
            s = L.from_man_exp(
                rng.choice([1, -1]) * (rng.getrandbits(30) | 1), -rng.choice([40, 90])
            )
        else:
            bits = rng.choice([3, 10, 53, 100])
            man = rng.getrandbits(bits) | 1
            e = rng.randint(-bits - 3, 6 - bits)
            s = L.from_man_exp(man if rng.random() < 0.6 else -man, e)
        alt = int(rng.random() < 0.2)
        out.append(
            f"zeta {prec} {rnd} i:{alt} {enc(s)} => {call(L.mpf_zeta, s, prec, rnd, alt)}"
        )


if __name__ == "__main__":
    main()
