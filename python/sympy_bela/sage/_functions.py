"""Pairs of functions of SageMath and Bela that have the same values.

Each pair was compared with numbers: positive, negative, and complex ones,
and on the branch cuts. `tests/py/sage/test_conversion.py` repeats this. A
function that is in neither table has no counterpart, and converting it is an
error.
"""

import sage.all as sage

from sympy_bela import sympy as bela
from sympy_bela.sage._errors import ConversionError

# SageMath's name and number of arguments, Bela's class, and SageMath's
# callable if it has another name. The arguments are the same in the same order.
_SAME = """
    conjugate/1 conjugate; real_part/1 re; imag_part/1 im; arg/1 arg
    ceil/1 ceiling; floor/1 floor; frac/1 frac; factorial/1 factorial
    binomial/2 binomial; max/* Max max_symbolic; min/* Min min_symbolic
    exp/1 exp; log/1 log; polylog/2 polylog; lambert_w/1 LambertW
    harmonic_number/1 harmonic; harmonic_number/2 harmonic
    sin/1 sin; cos/1 cos; tan/1 tan; cot/1 cot; sec/1 sec; csc/1 csc
    arcsin/1 asin; arccos/1 acos; arctan/1 atan; arccot/1 acot
    arcsec/1 asec; arccsc/1 acsc; arctan2/2 atan2
    sinh/1 sinh; cosh/1 cosh; tanh/1 tanh; coth/1 coth; sech/1 sech; csch/1 csch
    arcsinh/1 asinh; arccosh/1 acosh; arctanh/1 atanh; arccoth/1 acoth
    arcsech/1 asech; arccsch/1 acsch
    dirac_delta/1 DiracDelta; kronecker_delta/2 KroneckerDelta; sgn/1 sign
    zeta/1 zeta; hurwitz_zeta/2 zeta; stieltjes/1 stieltjes; prime_pi/1 primepi
    erf/1 erf; erfc/1 erfc; erfi/1 erfi; erfinv/1 erfinv
    fresnel_sin/1 fresnels; fresnel_cos/1 fresnelc
    exp_integral_e/2 expint; Ei/1 Ei exp_integral_ei
    log_integral/1 li; sin_integral/1 Si; cos_integral/1 Ci
    sinh_integral/1 Shi; cosh_integral/1 Chi
    airy_ai/1 airyai; airy_bi/1 airybi
    airy_ai_prime/1 airyaiprime; airy_bi_prime/1 airybiprime
    bessel_J/2 besselj; bessel_Y/2 bessely; bessel_I/2 besseli; bessel_K/2 besselk
    hankel1/2 hankel1; hankel2/2 hankel2
    spherical_bessel_J/2 jn; spherical_bessel_Y/2 yn
    elliptic_e/2 elliptic_e; elliptic_ec/1 elliptic_e; elliptic_f/2 elliptic_f
    elliptic_kc/1 elliptic_k; elliptic_pi/3 elliptic_pi
    chebyshev_T/2 chebyshevt; chebyshev_U/2 chebyshevu; legendre_P/2 legendre
    gen_legendre_P/3 assoc_legendre; hermite/2 hermite; laguerre/2 laguerre
    gen_laguerre/3 assoc_laguerre; gegenbauer/3 gegenbauer; jacobi_P/4 jacobi
    gamma/1 gamma; gamma/2 uppergamma gamma_inc; gamma_inc_lower/2 lowergamma
    log_gamma/1 loggamma; beta/2 beta; psi/2 polygamma
"""


def _same():
    for entry in _SAME.replace("\n", ";").split(";"):
        if entry.strip():
            key, class_name, *other = entry.split()
            name, count = key.split("/")
            yield name, count, class_name, other[0] if other else name


def _spherical(function):
    # For other orders the two libraries differ on the negative real axis.
    def convert(order, argument):
        if order.is_number and not order.is_integer:
            raise ConversionError("a spherical Bessel function needs an integer order")
        return function(order, argument)

    return convert


def _heaviside(argument):
    if argument.is_zero:
        raise ConversionError(
            "heaviside(0) has no value in SageMath, but has one in Bela"
        )
    return bela.Heaviside(argument)


TO_BELA = {
    (name, count): getattr(bela, class_name) for name, count, class_name, _ in _same()
}
TO_BELA |= {
    ("abs", "1"): bela.Abs,
    ("dilog", "1"): lambda z: bela.polylog(2, z),
    # The branch comes first in SageMath and last in Bela.
    ("lambert_w", "2"): lambda branch, z: bela.LambertW(z, branch),
    ("heaviside", "1"): _heaviside,
    ("unit_step", "1"): lambda x: bela.Heaviside(x, 1),
    ("psi", "1"): lambda x: bela.polygamma(0, x),
    ("exp_integral_e1", "1"): lambda z: bela.expint(1, z),
    ("log_integral_offset", "1"): bela.Li,
    ("spherical_bessel_J", "2"): _spherical(bela.jn),
    ("spherical_bessel_Y", "2"): _spherical(bela.yn),
    ("hypergeometric", "3"): lambda upper, lower, z: bela.hyper(upper, lower, z),
    ("hypergeometric_M", "3"): lambda a, b, z: bela.hyper([a], [b], z),
}


def function_to_bela(name, arguments):
    """Bela's value of SageMath's built-in function `name`."""
    make = TO_BELA.get((name, str(len(arguments)))) or TO_BELA.get((name, "*"))
    if make is None:
        raise ConversionError(
            f"SageMath's function {name} has no checked counterpart in Bela"
        )
    return make(*arguments)


def _held(function):
    # Without `hold`, a half-integer order becomes an elementary expression
    # with another sign on the negative real axis.
    return lambda order, argument: function(order, argument, hold=True)


def _upper_gamma(order, argument):
    # `gamma(0, z)` becomes `-Ei(-z)` at once, which differs from it by a
    # multiple of `pi*I` for most complex z.
    if order == 0:
        return sage.exp_integral_e1(argument)
    return sage.gamma_inc(order, argument)


def _lambert(argument, branch=0):
    return sage.lambert_w(branch, argument)


def _exponential_integral(order, argument):
    if order == 1:
        return sage.exp_integral_e1(argument)
    return sage.exp_integral_e(order, argument)


def _step(argument, at_zero=None):
    if at_zero is None or at_zero == sage.QQ((1, 2)):
        return sage.heaviside(argument)
    if at_zero == 1:
        return sage.unit_step(argument)
    raise ConversionError(
        "SageMath has no step function with this value at 0: " + str(at_zero)
    )


def _delta(argument, order=0):
    if order == 0:
        return sage.dirac_delta(argument)
    variable = sage.SR.symbol()
    derivative = sage.dirac_delta(variable).derivative(variable, int(order))
    return derivative.subs({variable: argument})


def _sinc(argument):
    return sage.cases([(argument == 0, 1), (True, sage.sin(argument) / argument)])


def _zeta(argument, shift=None):
    if shift is None:
        return sage.zeta(argument)
    return sage.hurwitz_zeta(argument, shift)


def _elliptic_e(*arguments):
    return (sage.elliptic_ec if len(arguments) == 1 else sage.elliptic_e)(*arguments)


def _elliptic_pi(*arguments):
    if len(arguments) == 2:
        n, m = arguments
        return sage.elliptic_pi(n, sage.pi / 2, m)
    return sage.elliptic_pi(*arguments)


def _only(count, function):
    """`function` for exactly this number of arguments."""

    def convert(*arguments):
        if len(arguments) != count:
            raise ConversionError(
                f"{function} with {len(arguments)} arguments has no counterpart"
            )
        return function(*arguments)

    return convert


TO_SAGE = {
    getattr(bela, class_name): (
        getattr(sage, name) if count == "*" else _only(int(count), getattr(sage, name))
    )
    for _, count, class_name, name in _same()
}
TO_SAGE |= {
    bela.Abs: lambda z: sage.SR(z).abs(),
    bela.harmonic: sage.harmonic_number,
    bela.LambertW: _lambert,
    bela.Heaviside: _step,
    bela.DiracDelta: _delta,
    bela.zeta: _zeta,
    bela.expint: _exponential_integral,
    bela.uppergamma: _upper_gamma,
    bela.besselj: _held(sage.bessel_J),
    bela.bessely: _held(sage.bessel_Y),
    bela.besseli: _held(sage.bessel_I),
    bela.elliptic_e: _elliptic_e,
    bela.elliptic_pi: _elliptic_pi,
    bela.hyper: sage.hypergeometric,
    bela.digamma: _only(1, sage.psi),
    bela.trigamma: _only(1, lambda z: sage.psi(1, z)),
    bela.Li: sage.log_integral_offset,
    bela.sinc: _sinc,
    bela.RisingFactorial: sage.rising_factorial,
    bela.FallingFactorial: sage.falling_factorial,
    bela.erf2: lambda x, y: sage.erf(y) - sage.erf(x),
}
