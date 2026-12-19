"""The ntheory operations that call back into Python (round 12A): the module
random generator (`randprime`), user callables (`cycle_length`,
`pollard_rho(F=...)`, `sqrt_mod_iter(domain=...)`), `count_digits`'s
`defaultdict` and the deprecated wrappers, compared with SymPy."""

import importlib
import warnings
from collections import defaultdict

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def both(f):
    out = []
    for lib in (sp, sr):
        try:
            out.append(("ok", f(lib)))
        except Exception as e:  # noqa: BLE001 - oracle comparison
            out.append((type(e).__name__, str(e)))
    assert out[0] == out[1], out
    return out[0]


@pytest.mark.parametrize("seed", [0, 1, 42, 2**70])
def test_randprime_draws_like_sympy_under_the_same_seed(seed):
    def draws(lib):
        rnd = importlib.import_module(f"{lib.__name__}.core.random")
        rnd.seed(seed)
        return [
            lib.randprime(a, b)
            for a, b in [(1, 30), (10, 10**6), (2**64, 2**65), (100, 200)]
        ]

    both(draws)


def test_randprime_reads_python_operators():
    both(lambda lib: lib.randprime(lib.Integer(13), 14.5))
    both(lambda lib: lib.randprime(20, 10))
    both(lambda lib: lib.randprime(14, 16))


@pytest.mark.parametrize("values", [False, True])
@pytest.mark.parametrize("nmax", [None, 3, 100])
def test_cycle_length_callback_values(values, nmax):
    def run(lib):
        def f(x):
            return (x**2 + 1) % 255

        g = importlib.import_module(f"{lib.__name__}.ntheory.generate").cycle_length(
            f, 4, nmax=nmax, values=values
        )
        return list(g)

    both(run)


def test_cycle_length_error_from_callback():
    def run(lib):
        def f(x):
            raise KeyError(x)

        return list(
            importlib.import_module(f"{lib.__name__}.ntheory.generate").cycle_length(
                f, 4
            )
        )

    both(run)


def test_pollard_rho_with_a_callable():
    both(
        lambda lib: lib.pollard_rho(
            16843009, F=lambda x: (2048 * pow(x, 2, 16843009) + 32767) % 16843009
        )
    )
    both(
        lambda lib: lib.pollard_rho(
            10403, F=lambda x: (x * x + 1) % 10403, retries=2, seed=5
        )
    )
    both(lambda lib: lib.pollard_rho(19, F=lambda x: (x * x + 1) % 19, retries=1))


def test_sqrt_mod_iter_domain():
    both(
        lambda lib: [
            (type(r).__name__, r) for r in lib.sqrt_mod_iter(11, 43, lib.Integer)
        ]
    )
    both(lambda lib: list(lib.sqrt_mod_iter(4, 15, str)))
    both(lambda lib: type(lib.sqrt_mod_iter(4, 15)).__name__)


def test_count_digits_is_a_defaultdict():
    def run(lib):
        d = importlib.import_module(f"{lib.__name__}.ntheory").count_digits(1111339)
        return type(d) is defaultdict, list(d.items()), d[7]

    both(run)


@pytest.mark.parametrize(
    "module,name,args",
    [
        ("factor_", "totient", (25,)),
        ("factor_", "reduced_totient", (8,)),
        ("factor_", "divisor_sigma", (18, 2)),
        ("factor_", "udivisor_sigma", (18,)),
        ("factor_", "primenu", (30,)),
        ("factor_", "primeomega", (24,)),
        ("generate", "primepi", (100,)),
        ("residue_ntheory", "legendre_symbol", (5, 11)),
        ("residue_ntheory", "jacobi_symbol", (45, 77)),
        ("residue_ntheory", "mobius", (30,)),
        ("partitions_", "npartitions", (10,)),
    ],
)
def test_deprecated_wrappers_warn(module, name, args):
    def run(lib):
        f = getattr(importlib.import_module(f"{lib.__name__}.ntheory.{module}"), name)
        with warnings.catch_warnings(record=True) as w:
            warnings.simplefilter("always")
            r = f(*args)
        return str(r), [(type(x.message).__name__, str(x.message)) for x in w]

    both(run)
