"""The ``sympy_bela.ntheory`` submodules against SymPy's ``sympy.ntheory``."""

import importlib
import json
import warnings

import pytest
import sympy
from module_namespace import public

SUBMODULES = [
    "generate",
    "primetest",
    "factor_",
    "residue_ntheory",
    "modular",
    "continued_fraction",
    "digits",
    "egyptian_fraction",
    "multinomial",
    "partitions_",
    "bbp_pi",
    "ecm",
    "qs",
]

CASES = [
    # generate
    "composite(25023)",
    "compositepi(10**6)",
    "primorial(10)",
    "primorial(30, nth=False)",
    "prime(10**6)",
    "_primepi(10**9)",
    "list(cycle_length(lambda i: (i**2 + 1) % 51, 4))",
    "list(sieve.primerange(5, 30))",
    "list(sieve.totientrange(1, 20))",
    "list(sieve.mobiusrange(1, 20))",
    "nextprime(10**40)",
    "prevprime(10**40)",
    "randprime(20, 22)",
    # primetest
    "mr(2047, [2])",
    "is_lucas_prp(323)",
    "is_strong_lucas_prp(5459)",
    "is_extra_strong_lucas_prp(989)",
    "_lucas_extrastrong_params(479)",
    "proth_test(193)",
    "proth_test(7)",
    "is_euler_pseudoprime(15, 6)",
    "is_fermat_pseudoprime(341, 2)",
    "is_euler_jacobi_pseudoprime(561, 2)",
    "is_square(60**3)",
    "is_mersenne_prime(2**127 - 1)",
    "isprime(2**607 - 1)",
    "isprime(318665857834031151167461)",
    # factor_
    "factorint(12345, limit=3)",
    "factorint(2**64 + 1, use_trial=False)",
    "factorint(42, visual=True)",
    "factorint({4: 2, 12: 3})",
    "factorrat(Rational(-25, 126), multiple=True)",
    "perfect_power(-3**60, big=False)",
    "perfect_power(2**24 * 3**6, big=False)",
    "perfect_power(Rational(2**9, 3**12))",
    "_perfect_power(5**4 * 101**6)",
    "pollard_rho(2**64 + 1, seed=1)",
    "pollard_pm1(21477639576571, B=2000)",
    "list(divisors(3*5*7, generator=True))",
    "antidivisors(12345)",
    "udivisors(1000)",
    "antidivisor_count(180)",
    "core(35**13, 10)",
    "smoothness_p(10431, m=1)",
    "multiplicity_in_factorial(36, 1000)",
    "is_perfect(8128)",
    "is_abundant(945)",
    "is_deficient(36)",
    "is_amicable(220, 284)",
    "dra(23456789, 10)",
    "drm(234161, 10)",
    "mersenne_prime_exponent(25)",
    "_divisor_sigma(23450, 3)",
    # residue_ntheory
    "n_order(101, 119)",
    "primitive_root(40487**2)",
    "primitive_root(82, False)",
    "is_primitive_root(3, 8)",
    "is_quad_residue(13122380800, 13604889600)",
    "quadratic_residues(13)",
    "sqrt_mod(1020, 104729)",
    "sqrt_mod(9, 3**5, True)",
    "list(sqrt_mod_iter(81, 3**5))",
    "list(sqrt_mod_iter(9, 2**3 * 3**4))",
    "is_nthpow_residue(36010, 8, 87382)",
    "nthroot_mod(36010, 8, 87382, True)",
    "nthroot_mod(1801, 11, 2663)",
    "discrete_log(265390227570863, 184500076053622, 2)",
    "_discrete_log_index_calculus(983, 948, 2, 491)",
    "quadratic_congruence(400, 85, 125, 1600)",
    "polynomial_congruence(6*x**5 + 10*x**4 + 5*x**3 + x**2 + x + 1, 972000)",
    "binomial_mod(10**18, 10**12, (10**5 + 3)**2)",
    # modular
    "crt([656, 350], [811, 133], symmetric=True)",
    "crt1([2, 3, 5])",
    "solve_congruence((2, 3), (3, 5), (2, 7))",
    # continued_fraction
    "continued_fraction_periodic(3796, 1387, 0)",
    "continued_fraction_periodic(1, -1, 10, 1)",
    "continued_fraction(sqrt(2) + 1)",
    "continued_fraction_reduce([1, 5, 9])",
    "list(continued_fraction_convergents([1, 6, 1, 8]))",
    # the rest
    "count_digits(55, 2)",
    "is_palindromic(0o121, 8)",
    "digits(-35, 10, 4)",
    "egyptian_fraction(Rational(18, 23), 'Takenouchi')",
    "egyptian_fraction(Rational(5, 121), 'Golomb')",
    "multinomial_coefficients(3, 3)",
    "list(multinomial_coefficients_iterator(7, 2))[:5]",
    "binomial_coefficients(5)",
    "_partition(2000)",
    "_partition(100000) % 10**10",
    "pi_hex_digits(1000, 20)",
    "ecm(46167045131415113)",
    "qs(10009202107, 100, 10000)",
    "qs_factor(1009 * 100003, 2000, 10000)",
    "SievePolynomial(10, 80, 10009202107).eval_v(10)",
    (
        "[(f.prime, f.tmem_p, f.log_p, f.soln1, f.b_ainv)"
        " for f in _generate_factor_base(2000, 10009202107)[2][:20]]"
    ),
    "_generate_factor_base(2000, 10009202107)[:2]",
    "_check_smoothness(9645, _generate_factor_base(2000, 10009202107)[2])",
]


def _namespace(root):
    ns = public(root, "__")
    for sub in SUBMODULES:
        mod = importlib.import_module(f"{root.__name__}.ntheory.{sub}")
        for k in dir(mod):
            if not k.startswith("__") and k not in ns:
                ns[k] = getattr(mod, k)
    ns["x"] = root.Symbol("x")
    return ns


_SYMPY_NS = _namespace(sympy)
_BELA_NS = None


def run(ns, src):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            r = eval(src, dict(ns))
        except Exception as e:  # noqa: BLE001 - compare the error
            return ("error", type(e).__name__)
    return (type(r).__name__, repr(r))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    global _BELA_NS
    if _BELA_NS is None:
        import sympy_bela.sympy as sympy_bela

        _BELA_NS = _namespace(sympy_bela)

    def reference():
        result = run(_SYMPY_NS, src)
        # Preserve exception-name comparisons, but never persist error outcomes.
        prefix = "ERR " if result[0] == "error" else ""
        return prefix + json.dumps(result)

    case = [src]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(_BELA_NS, src))
    encoded = sympy_reference.expected(case, reference)
    assert got == tuple(json.loads(encoded.removeprefix("ERR ")))


def test_factorint_verbose(capsys):
    import sympy_bela.sympy as sympy_bela

    n = sympy.nextprime(2**16) * sympy.nextprime(2**17) * sympy.nextprime(1901)
    sympy_bela.factorint(n, verbose=True)
    ours = capsys.readouterr().out
    sympy.factorint(n, verbose=True)
    assert ours == capsys.readouterr().out


def test_factor_cache_records_factorint():
    import sympy_bela.sympy as sympy_bela

    sympy_bela.factor_cache.cache_clear()
    n = 10000019 * 20000003
    sympy_bela.factorint(n)
    assert n in sympy_bela.factor_cache
    sympy_bela.factor_cache.cache_clear()


@pytest.mark.parametrize(
    "n, bounds",
    [
        (0, {"B2": -1}),
        (7060005655815754299976961394452808, {"B1": 100000, "B2": -1}),
        (104729, {"B1": 2**64 + 1}),
    ],
)
def test_ecm_checks_oddness_before_machine_word_bounds(n, bounds):
    from sympy_bela.sympy.ntheory import ecm

    with pytest.raises(ValueError, match="both bounds must be even"):
        ecm(n, **bounds)


@pytest.mark.parametrize(
    ("n", "factors"),
    [
        (7, {7}),
        (12, {2, 3}),
        (199982, {2, 99991}),
        (1, set()),
        (-1, set()),
        (-6, {2, 3}),
        (-5, {5}),
        (-(2**31), {2}),
    ],
)
def test_ecm_returns_all_factors_found_by_trial_division(n, factors):
    from sympy_bela.sympy.ntheory import ecm

    assert ecm(n) == factors


def test_ecm_needs_curves_only_when_trial_division_leaves_composite_work():
    from sympy_bela.sympy.ntheory import ecm

    assert ecm(12, max_curve=0) == {2, 3}
    with pytest.raises(ValueError, match="Increase the bounds"):
        ecm(100003 * 100019, max_curve=0)
