"""Values from mpmath for the functions of `rule_based/doubles`.

Run with mpmath 1.3: python special_values.py > ../tests/data/special_values.txt
Each line: name, the parameters, the arguments, and the value, as real and
imaginary parts.
"""

import random
from functools import partial

from mpmath import (
    appellf1,
    asin,
    beta,
    ellipe,
    ellipf,
    ellippi,
    factorial,
    hyp2f1,
    hyper,
    log,
    mp,
    mpc,
    mpf,
    polylog,
    quad,
    workdps,
)

mp.dps = 34
rng = random.Random(20)

PLAIN = [0.21, 0.5, 1 / 3, 1.25, 1.0, 2.0, 2.7, 4.6]
NEGATIVE = [-0.24, -0.5, -0.9, -1.0, -2.0, -1.6, -5.857]
NEARLY = [n + d for n in (-1, 0, 1, 2, 3) for d in (1e-3, -1e-3, 1e-7, -1e-7)]
COMPLEX = [0.4 + 0.3j, -0.3 - 1.1j, 1.7 + 2j]
NEAR_ONE = [1 - 1e-2, 1 - 1e-4, 1 - 1e-7, 1 + 1e-3j, 1 - 1e-3 + 1e-4j, 1.001 + 1e-3j]
FAR = [-0.6, 0.3, 0.7, 0.95, -1.0, -3.4, -41.0, -2600.0]
PAST = [1.5 + 0.2j, 1.5 - 0.2j, 7 + 1e-2j, 40 - 3j, -9 + 5j, 0.5 + 0.9j, 2 + 1e-4j]


def pick(*lists):
    return mpc(rng.choice(rng.choice(lists)))


def double(z):
    """The number that will be read back."""
    return mpc(float(z.real), float(z.imag))


def show(name, given, value):
    parts = [name]
    for z in [*given, value]:
        z = mpc(z)
        parts += [repr(float(z.real)), repr(float(z.imag))]
    print(*parts)


def by_quadrature(a, b1, b2, c, x, y):
    """Euler's integral, which the series of mpmath must agree with."""
    # Split where the integrand is almost singular.
    beside = [(1 / mpc(z)).real for z in (x, y) if z != 0]
    places = sorted(
        {
            mpf(0),
            mpf(1) / 4,
            mpf(1) / 2,
            mpf(3) / 4,
            mpf(1),
            *(t for t in beside if 0 < t < 1),
        }
    )

    def g(t):
        return (1 - x * t) ** -b1 * (1 - y * t) ** -b2

    def slope(t):
        return g(t) * (b1 * x / (1 - x * t) + b2 * y / (1 - y * t))

    with workdps(70):
        s = c - a
        if a.real > 0:
            return quad(
                lambda t: t ** (a - 1) * (1 - t) ** (s - 1) * g(t), places
            ) / beta(a, s)
        # t + (1 - t) = 1 splits it, and the part with 1 - t goes by parts.
        first = quad(lambda t: t**a * (1 - t) ** (s - 1) * g(t), places)
        second = quad(
            lambda t: t**a * (s * (1 - t) ** (s - 1) * g(t) - (1 - t) ** s * slope(t)),
            places,
        )
        return (first + second / a) / beta(a, s)


done = 0
while done < 400:
    a, b, c = (
        pick(PLAIN, NEGATIVE, NEARLY, COMPLEX),
        pick(PLAIN, NEGATIVE, NEARLY),
        pick(PLAIN, NEARLY),
    )
    if done % 2:
        c = double(b + rng.choice([1, 1, 0.5, 2.3]))
    z = pick(NEAR_ONE, FAR, PAST)
    if abs(c) < 1e-9 or (c.imag == 0 and c.real <= 0 and c.real == int(c.real)):
        continue
    show("2F1", [a, b, c, z], hyp2f1(a, b, c, z))
    done += 1

done = 0
while done < 200:
    a, b1, b2 = (
        pick(PLAIN, COMPLEX),
        pick(PLAIN, NEGATIVE, NEARLY),
        pick(PLAIN, NEGATIVE, NEARLY),
    )
    c = double(a + rng.choice([1, 1, 0.5, 2.3]))
    x, y = pick(FAR, PAST, NEAR_ONE), pick(FAR, PAST)
    value = by_quadrature(a, b1, b2, c, x, y)
    if max(abs(x), abs(y)) < 0.8:
        assert abs(value - appellf1(a, b1, b2, c, x, y)) < 1e-15 * abs(value)
    show("F1", [a, b1, b2, c, x, y], value)
    done += 1

# Far below zero, where the integral has to be continued by several terms.
for _ in range(100):
    a = pick([-1.6, -2.3, -5.857, -1.0, -3.0, -8.4], COMPLEX) - rng.choice([0, 1, 2])
    a, b1, b2 = double(a), pick(PLAIN, NEGATIVE, NEARLY), pick(PLAIN, NEGATIVE, NEARLY)
    c = double(a + rng.choice([1, 0.5, 2.3]))
    x, y = pick([0.3, -0.6, 0.7, 0.4 + 0.5j]), pick([-0.7, 0.2, 0.6 - 0.3j])
    if c.imag == 0 and c.real <= 0 and c.real == int(c.real):
        continue
    show("F1", [a, b1, b2, c, x, y], appellf1(a, b1, b2, c, x, y))

ANGLES = [
    0.3,
    -1.2,
    1.5,
    1.5707,
    0.4 + 0.8j,
    -1.1 + 2j,
    1.4 - 0.6j,
    0.7j,
    -3j,
    2.2,
    -4.0,
    9.5,
    2.9 + 0.4j,
]
MODULI = [0.3, 0.97, -0.6, -35.0, 1.4, 6.0, 0.5 + 0.5j, -2 - 3j, 12 + 1j, 1.01 - 0.02j]
for _ in range(240):
    phi, m = pick(ANGLES), pick(MODULI)
    show("EF", [phi, m], ellipf(phi, m))
    show("EE", [phi, m], ellipe(phi, m))
with workdps(20):
    for _ in range(200):
        n, phi, m = pick(MODULI), pick(ANGLES), pick(MODULI)
        show("EP", [n, phi, m], ellippi(n, phi, m))
for _ in range(80):
    show(
        "LI",
        [order := mpc(rng.randint(2, 6)), z := pick(FAR, PAST, NEAR_ONE)],
        polylog(order, z),
    )

# On the cuts, where mpmath takes the values from below.
CUT = [1.2, 1.7, 3.0, 8.5, 120.0]
for _ in range(60):
    b = pick(PLAIN, NEGATIVE)
    a, c, z = (
        pick(PLAIN, NEGATIVE, COMPLEX),
        double(b + rng.choice([1, 0.5, 2.3])),
        pick(CUT),
    )
    if not (c.imag == 0 and c.real <= 0 and c.real == int(c.real)):
        show("2F1", [a, b, c, z], hyp2f1(a, b, c, z))


def euler(t, a, b1, b2, c, x, y):
    """The integrand of Euler's integral for F1."""
    return (
        t ** (a - 1) * (1 - t) ** (c - a - 1) * (1 - x * t) ** -b1 * (1 - y * t) ** -b2
    )


for _ in range(40):
    a, b1, b2 = (
        pick([0.5, 1 / 3, 1.25, 2.7]),
        pick([0.4, -0.5, -1.6, 0.8]),
        pick([0.3, -0.7, -2.0]),
    )
    c = double(a + rng.choice([1, 0.5, 2.3]))
    x, y = pick(CUT), pick([-3.4, 0.3, 0.7], CUT)
    y = y if y != x else y + 1
    # The singular points stay above the way.
    way = [0, 0.3 - 0.21j, 0.7 - 0.21j, 1]
    with workdps(50):
        show(
            "F1",
            [a, b1, b2, c, x, y],
            quad(partial(euler, a=a, b1=b1, b2=b2, c=c, x=x, y=y), way)
            / beta(a, c - a),
        )
for _ in range(60):
    phi, m = pick([0.9, 1.3, 1.5]), pick([1.9, 3.0, 40.0])
    show("EF", [phi, m], ellipf(phi, m))
    show("EE", [phi, m], ellipe(phi, m))
    s, m, n = (
        rng.choice([1.034, 1.7, 6.0]),
        pick([-3.0, 0.2, 0.9, 1.9]),
        pick([-2.0, 0.3, 0.85, 2.5]),
    )
    n = n if n != m else n + 0.01
    # The limit from inside the strip abs(re(phi)) < pi/2: on its edge the
    # value of mpmath depends on how pi/2 is rounded.
    with workdps(60):
        phi = asin(mpc(s, "-1e-40"))
        show("ES", [s, m], ellipf(phi, m))
        show("EN", [n, s, m], ellippi(n, phi, m))
    show("EP", [n, 1.4, m], ellippi(n, 1.4, m))
for _ in range(20):
    show("LI", [order := mpc(rng.randint(2, 6)), z := pick(CUT)], polylog(order, z))


def repeated(a, s, j, z):
    """`hyper` with `s` over `s + 1`, `j` times, by the integral along the cut
    from below, continued in `s` by the series."""
    with workdps(50):
        a, s, z = mpc(a), mpc(s), mpc(z)
        terms = max(0, int(-s.real) + 2)
        head, rest, g = mpc(0), [], mpc(1)
        for k in range(terms):
            head += g * (s / (s + k)) ** j
            rest.append(g)
            g *= (a + k) / (k + 1) * z

        # The terms after those, for small t.
        further = []
        for k in range(terms, terms + 24):
            further.append(g)
            g *= (a + k) / (k + 1) * z

        def f(t):
            if abs(z * t) < 1e-3:
                part = sum(g * t ** (terms + k) for k, g in enumerate(further))
            else:
                part = (1 - z * t) ** -a - sum(g * t**k for k, g in enumerate(rest))
            return t ** (s - 1) * (-log(t)) ** (j - 1) * part

        beside = (1 / z).real if z.imag != 0 else 0
        way = [0, 0.01, 0.1, 0.3, 0.7, 0.9, 0.99, 1]
        if z.imag == 0 and z.real > 1:
            way = [0, 0.1 - 0.05j, 0.3 - 0.21j, 0.7 - 0.21j, 0.9 - 0.05j, 1]
        elif 0 < beside < 1:
            way = sorted([*way, beside])
        return head + s**j / factorial(j - 1) * quad(f, way)


rng = random.Random(21)
for _ in range(500):
    a, s = pick(PLAIN, NEGATIVE, COMPLEX), pick(PLAIN, NEGATIVE, NEARLY, COMPLEX)
    z, j = pick(FAR, PAST, NEAR_ONE, CUT), rng.choice([2, 2, 3])
    lower = double(s + 1)
    if abs(s) < 1e-9 or (s.imag == 0 and s.real <= 0 and s.real == int(s.real)):
        continue
    value = repeated(a, s, j, z)
    if abs(z) < 0.8:
        assert abs(value - hyper([a] + [s] * j, [s + 1] * j, z)) < 1e-15 * abs(value)
    show(f"{j + 1}F{j}", [a, *[s] * j, *[lower] * j, z], value)
