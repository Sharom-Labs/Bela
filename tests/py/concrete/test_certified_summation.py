from sympy_bela.sympy import Symbol, binomial, gamma, summation

n, k = Symbol("n", integer=True, nonnegative=True), Symbol("k", integer=True)


def test_sum_of_squared_binomial_coefficients():
    term = binomial(n, k) ** 2
    result = summation(term, (k, 0, n))
    assert (result - binomial(2 * n, n)).rewrite(gamma).simplify() == 0
    assert [result.subs(n, i) for i in range(5)] == [1, 2, 6, 20, 70]
