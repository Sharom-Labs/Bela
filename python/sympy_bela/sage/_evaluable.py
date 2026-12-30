"""Write a result so that SageMath computes the right numbers from it.

`.n()` of SageMath is wrong or `NaN` for some functions of real arguments:
beyond a branch point it takes the other side of the cut, or leaves out the
imaginary part. Everything here is an identity between two exact expressions.
"""

from sympy_bela import sympy as bela

_HALF_TURN = bela.I * bela.pi / 2


def _arccos(z):
    if z > 1:
        return bela.I * bela.acosh(z)
    return bela.pi - bela.I * bela.acosh(-z) if z < -1 else None


def _arccosh(z):
    if z < -1:
        return bela.acosh(-z) + bela.I * bela.pi
    return bela.I * bela.acos(z) if z < 1 else None


def _arcsech(z):
    if z == 0:
        return None
    return _arccosh(1 / z) or bela.acosh(1 / z)


def _arctanh(z):
    if abs(z) > 1:
        return bela.atanh(1 / z) - bela.sign(z) * _HALF_TURN
    return None


def _arccoth(z):
    if z != 0 and abs(z) < 1:
        return bela.atanh(z) - bela.sign(z) * _HALF_TURN
    return None


def _bessely(order, z):
    if z < 0 and order.is_Integer:
        both = bela.bessely(order, -z) + 2 * bela.I * bela.besselj(order, -z)
        return (-1) ** order * both
    return None


_BEYOND = {
    bela.acos: _arccos,
    bela.acosh: _arccosh,
    bela.asech: _arcsech,
    bela.atanh: _arctanh,
    bela.acoth: _arccoth,
    bela.bessely: _bessely,
}


def _dilogarithm(z):
    """`polylog(2, z)` for a number that is greater than 1."""
    logarithm = bela.log(z)
    return (
        bela.pi**2 / 3
        - logarithm**2 / 2
        - bela.I * bela.pi * logarithm
        - bela.polylog(2, 1 / z)
    )


def _has_digits(z):
    return all(part.is_Rational or part.is_Float for part in z.as_real_imag())


def _polylog(order, z, numbers):
    if order == 1:
        return -bela.log(1 - z)
    if order != 2:
        # SageMath computes the numbers of a higher order only if the argument
        # is written with digits, not for exp(7).
        whole = order.is_Integer and order > 2
        if numbers and whole and z.is_number and not _has_digits(z):
            order = int(order)
            return z * bela.hyper([1] * (order + 1), [2] * order, z)
        return None
    return _dilogarithm(z) if z.is_number and z.is_real and z > 1 else None


def _lerchphi(z, order, shift):
    if z == 1:
        return bela.zeta(order, shift)
    if z == -1:
        even, odd = (bela.zeta(order, (shift + i) / 2) for i in (0, 1))
        return (even - odd) / 2**order
    if shift == 1 and z != 0:
        return bela.polylog(order, z) / z
    return None


def _binomial(top, count):
    """SageMath refuses fractions, or stops with an error of a library."""
    if not (top.is_Rational and count.is_Rational) or (
        top.is_Integer and count.is_Integer
    ):
        return None
    if count.is_Integer:
        if count < 0:
            return bela.S.Zero
        return bela.ff(top, count) / bela.factorial(count)
    if top.is_Integer and top < 0:
        return None
    if (top - count).is_Integer and top < count:
        return bela.S.Zero
    return bela.gamma(top + 1) / (bela.gamma(count + 1) * bela.gamma(top - count + 1))


def _dirichlet_eta(order, shift=bela.S.One):
    if order == 1 or shift != 1:
        return bela.log(2) if order == shift == 1 else None
    return (1 - 2 ** (1 - order)) * bela.zeta(order)


def _written(function, numbers):
    """Another expression of one function value, or `None`."""
    kind, arguments = function.func, function.args
    if kind is bela.polylog:
        return _polylog(*arguments, numbers)
    if kind is bela.lerchphi:
        return _lerchphi(*arguments)
    if kind is bela.dirichlet_eta:
        return _dirichlet_eta(*arguments)
    if kind is bela.binomial:
        return _binomial(*arguments)
    z = arguments[-1]
    if kind is bela.sign:
        return z / bela.Abs(z) if z.is_number and z.is_real is False else None
    if kind in _BEYOND and all(a.is_number for a in arguments) and z.is_real:
        return _BEYOND[kind](*arguments)
    return None


_KINDS = (
    *(bela.polylog, bela.lerchphi, bela.dirichlet_eta, bela.sign, bela.binomial),
    *_BEYOND,
)


def evaluable(expression, numbers=False):
    """The expression with such functions replaced.

    Functions of a variable stay, because SageMath can plot, integrate, and
    differentiate them best that way.

    With `numbers`, polylogarithms of a higher order get a form that is longer,
    but that `.n()` can compute.
    """
    found = sorted(expression.atoms(*_KINDS), key=bela.count_ops)
    changes = {}
    for function in found:
        inner = function.xreplace(changes)
        if isinstance(inner, _KINDS):
            other = _written(inner, numbers)
            inner = inner if other is None else other
        if inner != function:
            changes[function] = inner
    return expression.xreplace(changes) if changes else expression
