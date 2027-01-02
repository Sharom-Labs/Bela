# Covariant derivatives depend on temporary-function cache state

**SymPy 1.14.0, independently verified.** Ordinary public calls on fresh,
mathematically identical charts can leave an internal undefined-function
derivative in `BaseCovarDerivativeOp`'s result. For the polar metric
`dx ⊗ dx + x**2 dy ⊗ dy`, differentiation of `y*e_y` along `e_y` can return
`y*Subs(Derivative(_#_0(_xi), _xi), _xi, y) + e_y` instead of
`-x*y*e_x + e_y`. An isolated call can appear correct: the failure depends on
the ordinary function-derivative cache populated by preceding field calls.

The independent coordinate formula is
`(∇_a v)^k = a^i ∂_i v^k + Γ^k_ij a^i v^j`.
Here `Γ^x_yy = -x`, `Γ^y_xy = Γ^y_yx = 1/x`, so the two components are
`-x*y` and `1`. No undefined function occurs in either the input or that
calculation. The standalone regression constructs only real public charts,
fields, tensor products, metrics and covariant operators; it pins the wrong
1.14 result after replaying the public-call sequence from a cold cache.
It does not use replacement objects or derive its oracle from sympy-Bela.

Temporary vector-application heads must both avoid existing function names
and remain stable for a particular scalar field when subsequent calls see a
subset of those fields. Otherwise chain-rule derivatives obtain different
bound Dummies: their `Subs` objects compare equal but structural `subs`
does not remove the covariant placeholder. Bela assigns field-keyed fresh
heads to actual scalar fields; ordinary caller protocol objects keep the
source naming path. The independent regression also checks all eighteen
flat/polar combinations of three directions and three vector fields against
coordinate calculus, including sums and nonconstant direction coefficients.

Regression: `tests/py/diffgeom/test_diffgeom.py::test_covariant_derivative_matches_coordinate_formula`.
No copied upstream assertion is changed; `TEST_EDITS` is unchanged.

Three-backend replay seed: `tests/py/fuzz/document_seeds/covariant-derivatives-depend-on-temporary-function-cache-state.json`.
