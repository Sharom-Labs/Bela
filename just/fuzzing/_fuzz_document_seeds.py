"""Extract declarative reproducer calls, not executable Markdown programs."""

import ast
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from just.fuzzing._fuzz_adversarial import OPS

CALLS = (set(OPS) - {"integrate-definite", "rubi_integrate"}) | {
    "diff",
    "manualintegrate",
    "nonlinsolve",
    "risch_integrate",
    "checksol",
    "laplace_transform",
    "mellin_transform",
    "parse_mathematica",
    "msubs",
    "matrix_tensor_product",
    "matrix_to_density",
    "deltaproduct",
    "is_scalar_nonsparse_matrix",
}
# The table's source parser handles these constructor expressions. Do not
# execute imports, program control flow, assignment statements, or unknown calls.
CONSTRUCTORS = {
    "Symbol",
    "Function",
    "Integer",
    "Rational",
    "Float",
    "Matrix",
    "Mul",
    "Add",
    "Pow",
    "Poly",
    "Piecewise",
    "Abs",
    "Max",
    "Min",
    "sign",
    "Eq",
    "Ne",
    "And",
    "Or",
    "Not",
    "Xor",
    "Equivalent",
    "exp",
    "log",
    "sqrt",
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "sinh",
    "cosh",
    "tanh",
    "coth",
    "cot",
    "sec",
    "csc",
    "sinc",
    "erf",
    "erfi",
    "frac",
    "gamma",
    "uppergamma",
    "factorial",
    "li",
    "LambertW",
    "Mod",
    "zeta",
    "meijerg",
    "AccumBounds",
    "Ci",
    "Ei",
    "O",
    "acoth",
    "besseli",
    "besselk",
    "DiracDelta",
    "chebyshevt",
    "ceiling",
    "exp_polar",
    "fresnels",
    "Ge",
    "Le",
    "Heaviside",
    "rf",
    "KroneckerDelta",
    "Integral",
    "Sum",
    "Derivative",
    "eye",
    "zeros",
    "diff",
    "expand",
    "sympify",
}
GLOBALS = {
    "x",
    "y",
    "z",
    "t",
    "a",
    "b",
    "c",
    "d",
    "k",
    "m",
    "n",
    "r",
    "s",
    "u",
    "v",
    "f",
    "p",
    "q",
    "oo",
    "zoo",
    "nan",
    "E",
    "I",
    "pi",
    "GoldenRatio",
    "true",
    "false",
    "S",
}


class Translate(ast.NodeTransformer):
    def __init__(self, names):
        self.names = names

    def visit_Name(self, node):
        return self.names.get(node.id, node)

    def visit_Attribute(self, node):
        if isinstance(node.value, ast.Name) and node.value.id in ("sp", "sympy"):
            return ast.Name(id=node.attr, ctx=ast.Load())
        return self.generic_visit(node)


def source(node, bindings):
    node = Translate(bindings).visit(ast.parse(ast.unparse(node), mode="eval").body)
    for child in ast.walk(node):
        if isinstance(child, ast.Name) and child.id not in CONSTRUCTORS | GLOBALS:
            return None
        if isinstance(child, ast.Attribute) and child.attr not in {
            "diff",
            "Reals",
            "Complexes",
            "Zero",
            "One",
            "Integers",
        }:
            return None
        if isinstance(
            child,
            (ast.Lambda, ast.NamedExpr, ast.Subscript, ast.comprehension, ast.Starred),
        ):
            return None
        if isinstance(child, ast.Call) and not isinstance(
            child.func, (ast.Name, ast.Attribute, ast.Call)
        ):
            return None
    return ast.unparse(node)


# Examples embedded as prose or tables rather than as declarative calls.
# Keep the stated assumptions, even when a fully numeric case is cheaper.
INLINE_CASES = {
    "diophantine-permutes-points-into-no-solutions": [
        ("diophantine", ("x**2+y**2+3*x-5",)),
    ],
    "generated-code-computes-another-value": [
        ("pycode", ("2*frac(x)+frac(y)**2",)),
        ("ccode", ("Mod(x,3)",)),
    ],
    "powers-and-slices-of-matrices-of-symbolic-size": [
        ("MatPow.doit", ("MatPow(OneMatrix(2,2),Symbol('k',integer=True))",)),
    ],
    "residues-at-essential-singularities": [
        ("residue", ("z**2*exp(1/z)", "z", "0")),
    ],
    "rewrites-of-exponential-integrals-and-bessel-functions-hold-on-part-of-the-plane": [
        ("Basic.rewrite", ("Ei(3*z)", "expint")),
        ("Basic.rewrite", ("besseli(Rational(1,3),z)", "besselj")),
    ],
    "second-moments-depend-on-the-order-of-the-vertices": [
        ("Polygon.second_moment_of_area", ("Polygon((0,4),(4,4),(4,0),(0,0))",)),
    ],
    "smallest-singular-value-of-a-wide-matrix-is-zero": [
        ("MatrixBase.norm", ("Matrix([[1,3,5],[2,4,6]])", "-2")),
    ],
    "checkodesol-confirms-solutions-valid-only-for-positive-symbols": [
        ("dsolve", ("x*Derivative(f(x),x)-a*f(x)", "f(x)")),
        ("dsolve", ("Derivative(f(x),x)-sqrt(x**3)", "f(x)")),
    ],
    "cse-names-noncommutative-parts-with-commutative-symbols": [
        (
            "cse",
            (
                "Symbol('A',commutative=False)**-1*Symbol('B',commutative=False)**-1"
                "*Symbol('A',commutative=False)**-1",
            ),
        ),
    ],
    "ode-closed-forms-instead-of-series": [
        ("dsolve", ("Derivative(f(x),x,2)+x*Derivative(f(x),x)+f(x)", "f(x)")),
    ],
    "ode-first-order-by-symmetries": [
        ("dsolve", ("(x*Derivative(f(x),x)-f(x))**2-Derivative(f(x),x)**2-1", "f(x)")),
    ],
    "ode-nonlinear-second-order-by-reduction": [
        ("dsolve", ("f(x)*Derivative(f(x),x,2)-Derivative(f(x),x)**2", "f(x)")),
    ],
    "dsolve-dalembert-loses-slope-root": [
        ("dsolve", ("x*Derivative(f(x),x)+f(x)-4*sqrt(Derivative(f(x),x))", "f(x)")),
    ],
    "dsolve-false-homogeneous-slope-family": [
        (
            "dsolve",
            ("(2*x*f(x)**3-x**4)*Derivative(f(x),x)+2*x**3*f(x)-f(x)**4", "f(x)"),
        ),
    ],
    "dsolve-hypergeometric-primitive-loses-complex-branch": [
        ("dsolve", ("Derivative(f(x),x)-x*(f(x)**2-1)**Rational(2,3)", "f(x)")),
    ],
    "dsolve-loses-principal-square-root-domain": [
        (
            "dsolve",
            ("Derivative(f(x),x)-x**2*(sqrt(x**3-6*f(x))+Rational(1,2))", "f(x)"),
        ),
    ],
    "dsolve-unchecked-separation-branches": [
        ("dsolve", ("x**2*acot(f(x)/x)+x*f(x)*Derivative(f(x),x)-f(x)**2", "f(x)")),
    ],
    "mellin-transform-crashes-when-convergence-strips-cannot-be-ordered": [
        ("integrate", ("exp(x)*(x + 1)**(1/y)", "x")),
        ("integrate", ("x + exp(x)*(x + 100)**(k/y)", "x")),
    ],
    "upstream-reported-correction-adopted-by-bela": [
        ("series", ("sinc(sqrt(x))", "x", "0", "6")),
        ("Expr.nseries", ("Piecewise((sinc(y), x > 0), (x, True))", "x", "0", "3")),
    ],
    "hypergeometric-binomial-primitive-uses-wrong-sheet": [
        ("integrate", ("(x**2-1)**Rational(1,3)", "x")),
    ],
    "indefinite-binomial-powers-use-the-wrong-real-sheet": [
        ("integrate", ("(x**2-1)**Rational(3,4)", "x")),
        ("integrate", ("(x**3-1)**Rational(1,3)", "x")),
    ],
    "investigated-integral-inconsistencies-not-fixed": [
        ("manualintegrate", ("x*asin(a*x)", "x")),
        ("integrate", ("x**2*(a+x**6)**Rational(1,3)", "x")),
        ("integrate", ("(c+d*x)**m*uppergamma(3,a+b*x)", "x")),
    ],
    "floating-secant-cancellation-invents-pole-adjacent-solve-roots": [
        ("solve", ("sec(x)/(-2.5/((x+y)*cos(x)))", "x")),
    ],
    "meijer-g-antiderivatives-wrong-inside-their-own-region-with-no-piece-to-keep": [
        ("integrate", (src, var))
        for src, var in (
            ("1/sqrt(a**2-x**2)", "x"),
            ("(a**2-x**2)**Rational(5,2)", "x"),
            ("sqrt(x**2-a**2)/x**4", "x"),
            ("x**2/(a**2-x**2)**Rational(3,2)", "x"),
            ("1/(x**2+y**2)**Rational(3,2)", "x"),
            ("x*(c+x)**Rational(1,3)", "x"),
            ("asin(x)/x**2", "x"),
            ("1/(x**3*sqrt(x**2-16))", "x"),
            ("x**4/sqrt(x**10-2)", "x"),
            ("log(t)/(1+t)", "t"),
            ("1/(x*sqrt(a**2+x**2))", "x"),
            ("1/sqrt((x-I)**2-1)", "x"),
        )
    ],
    "parametric-solve-keeps-branch-roots-that-fail-at-valid-parameters": [
        ("solve", ("-x*p*(x/4+k+log(x))*(y-Rational(5,6)+x+Rational(1,3)**x)", "x")),
        ("solve", ("12/y+x**Rational(3,2)-pi**2*cosh(2**64+1)-p", "x")),
        ("solve", ("x*(y+Rational(1,2)+r)+log(x-Rational(1,2))", "x")),
    ],
    "reciprocal-trigonometric-zero-candidates-are-undefined-not-roots": [
        ("solveset", ("csc(x)", "x")),
        ("solveset", ("sec(x)", "x")),
        ("solveset", ("csc(Symbol('p', positive=True)*x)", "x")),
        (
            "solveset",
            ("sec(log(x)/(Float('3.14159', 5)*Symbol('q', rational=True)))", "x"),
        ),
    ],
    "qr-returns-two-orthonormal-columns-with-only-one-row-support": [
        ("MatrixBase.QRdecomposition", ("Matrix([[0,0],[x+1,2]])",)),
        (
            "MatrixBase.QRdecomposition",
            ("Matrix([[0,0],[Symbol('r', real=True)+x,x/z]])",),
        ),
    ],
}


def structured_cases(stem):
    # Constructors and their inputs are authored here; Markdown is never run.
    from _native_case_types import ST, D, E, K, M, T

    def construct(name, *args):
        return ST("_obj_construct", T("sympy." + name), *args)

    if stem == "root-sums-need-not-generate-the-splitting-field":
        polynomial = "x**3 + x + 1"
        r, s = (f"CRootOf({polynomial}, {i})" for i in (0, 1))
        cubic_field = ST("_obj_call", D("QQ"), T("algebraic_field"), E(f"{r} + {s}"))
        yield "_obj_call", [cubic_field, T("from_sympy"), E(r)]
    elif stem == "rootsum-drops-coefficient-dependence":
        yield "diff", [E("RootSum(z**2 - a, Lambda(z, exp(z)), z, auto=False)"), E("a")]
    elif stem == "quaternion-from-rotation-matrix-loses-half-turn-axis":
        yield (
            "Quaternion.from_rotation_matrix",
            [K("Quaternion"), M("[[0,-1,0],[-1,0,0],[0,0,-1]]")],
        )
    elif stem == "seriesdoit-drops-state-space-components-after-the-second":
        state = construct(
            "physics.control.StateSpace",
            *(E(f"Matrix([[{v}]])") for v in (-1, 1, 1, 0)),
        )
        for count in (1, 3):
            yield (
                "Series.doit",
                [construct("physics.control.Series", *([state] * count))],
            )
    elif stem == "symbolicsystemconstant-symbols-fails-when-time-is-absent":
        for rhs in (E("a"), E("0")):
            yield (
                "SymbolicSystem.constant_symbols",
                [construct("physics.mechanics.SymbolicSystem", [E("x")], [rhs])],
            )
    elif stem == "beam-load-ignores-zero-endpoint":
        beam = construct("physics.continuum_mechanics.beam.Beam", 10, 2, 3)
        yield "Beam.apply_load", [beam, 5, -3, -1, 0]
        bounded = ST("_obj_setup", beam, (T("apply_load"), (5, -3, 0, 0), ()))
        yield "Beam.shear_force", [bounded]
    elif stem == "cableapply-length-uses-a-difference-of-squares-for-distance":
        yield (
            "Cable.apply_length",
            [
                construct(
                    "physics.continuum_mechanics.cable.Cable",
                    (T("A"), 0, 0),
                    (T("B"), 4, 3),
                ),
                4,
            ],
        )

    elif stem in (
        "cablechange-support-checks-load-labels-instead-of-coordinates",
        "cableremove-loads-cannot-remove-a-distributed-load",
    ):
        constructor = "physics.continuum_mechanics.cable.Cable"
        if stem.startswith("cablechange-"):
            cable = construct(constructor, (T("A"), 0, 10), (T("B"), 10, 10))
            cable = ST(
                "_obj_setup", cable, (T("apply_load"), (-1, (T("P"), 5, 5, 9, 270)), ())
            )
            yield "Cable.change_support", [cable, T("B"), (T("C"), 8, 10)]
        else:
            cable = construct(constructor, (T("A"), 0, 0), (T("B"), 4, 3))
            cable = ST("_obj_setup", cable, (T("apply_load"), (0, (T("w"), 9)), ()))
            yield "Cable.remove_loads", [cable, T("w")]
    elif stem == "archremove-load-deletes-discontinuities-still-used-by-other-loads":
        arch = ST(
            "_obj_construct_kw",
            T("sympy.physics.continuum_mechanics.arch.Arch"),
            ((0, 0), (10, 0)),
            ((T("crown_x"), 5), (T("crown_y"), 5)),
        )
        arch = ST(
            "_obj_setup",
            arch,
            (T("apply_load"), (-1, T("C"), 2, 15), ((T("angle"), 90),)),
            (T("apply_load"), (-1, T("D"), 2, 10), ((T("angle"), 90),)),
            (T("remove_load"), (T("C"),), ()),
        )
        yield "Arch.remove_load", [arch, T("D")]

    elif (
        stem
        == "polycyclic-constructive-membership-can-cycle-instead-of-dividing-exponents"
    ):
        g = construct("combinatorics.permutations.Permutation", [1, 2, 3, 4, 0])
        group = construct("combinatorics.perm_groups.PermutationGroup", g)
        identity = construct("combinatorics.permutations.Permutation", 4)
        trivial = construct("combinatorics.perm_groups.PermutationGroup", identity)
        pc = construct(
            "combinatorics.pc_groups.PolycyclicGroup", [g], [group, trivial], [5]
        )
        collector = ST("_obj_attr_get", pc, T("collector"))
        yield (
            "Collector.constructive_membership_test",
            [collector, [ST("_obj_slot", g, T("pow"), 2)], g],
        )


def combo24_cases(stem):
    """Typed reproductions for bug pages brought in by the combo24 gate."""
    from _native_case_types import ST, E, R, T

    def call(op, *args, **kwargs):
        return op, args, kwargs

    def construct(path, *args):
        return ST("_obj_construct", T("sympy." + path), *args)

    x = E("x")
    n = E("n")
    imag = ST("_obj_slot", E("Q.imaginary"), T("call"), x)
    if stem == "affine-solve-divides-by-a-vanishing-parameter":
        yield call("solve", E("a*x - 1"), x)
    elif stem == "arg-one-sided-limit-loses-the-negative-real-cut":
        xr = E("Symbol('x', real=True)")
        yield call("limit", E("arg(-1 + I*Symbol('x', real=True))"), xr, 0, dir="-")
    elif stem == "atan2-at-negative-infinity-loses-the-zero-branch":
        yield call("Basic.subs", E("atan2(y, -oo)"), E("y"), 0)
    elif stem == "bessely-composed-series-truncates-the-pole-too-early":
        yield call("Expr.series", E("bessely(1, sin(x))"), x, 0, 4)
    elif stem == "expint-positive-ray-series-adds-a-cut-term":
        yield call("Expr.series", E("expint(4, x)"), x, 0, 6)
    elif stem == "facts-concluded-from-the-converse-of-a-rule":
        for src in ("factorial(Symbol('u', noninteger=True))", "rf(-1, pi)"):
            fact = "is_real" if src.startswith("factorial") else "is_integer"
            yield call("sympify", ST("_obj_attr_get", E(src), T(fact)))
    elif stem == "intervals-with-symbolic-ends-may-be-empty":
        interval = E("Interval(0, Symbol('r', real=True))")
        yield call("sympify", ST("_obj_attr_get", interval, T("measure")))
    elif stem == "normal-lines-of-ellipses-can-miss-the-point":
        yield call("Ellipse.normal_lines", E("Ellipse((0, 0), 3, 2)"), (E("S.Half"), 0))
    elif stem == "nroots-returns-zero-for-small-roots":
        yield call("nroots", E("x**2 - Rational(1, 10**40)"))
    elif stem == "triangle-circles-have-wrong-signs-and-sides":
        triangle = E("Triangle((0, 0), (0, 2), (6, 0))")
        yield call("sympify", ST("_obj_attr_get", triangle, T("inradius")))
    elif stem == "asinh-rewrite-to-atanh-changes-the-imaginary-cut":
        yield call(
            "Basic.subs", ST("Basic.rewrite", E("asinh(x)"), T("atanh")), x, E("2*I")
        )
    elif stem == "monotonicity-of-floor-can-recurse":
        xr = E("Symbol('x', real=True)")
        yield call(
            "is_increasing", E("floor(Symbol('x', real=True))"), E("Interval(0, 2)"), xr
        )
    elif stem == "definite-integrals-use-primitive-conditions-at-parametric-endpoints":
        yield call("integrate", E("exp(a*x)"), (x, 0, 1))
    elif stem == "real-parameter-limits-need-all-three-sign-fibers":
        yield call("limit", E("exp(-(Symbol('a', real=True)+2)*x)"), x, E("oo"))
    elif stem == "geometric-coefficient-ratio-modulus-at-infinity":
        radical = "((25 + 3*sqrt(69))/2)**Rational(1,3)"
        c = f"(-Rational(2,3) + (1-I*sqrt(3))*({radical})/6 + 2/(3*(1-I*sqrt(3))*({radical})))"
        a, b = f"(-{c}-1)", f"(-{c}-Rational(1,3))"
        yield call(
            "limit",
            E(f"Abs(({a}**(-x)+{b}**(-x))/({a}**(-x-1)+{b}**(-x-1)))"),
            x,
            E("oo"),
        )
    elif stem == "series-drops-a-flat-numerator-before-exponential-cancellation":
        yield call("Expr.series", E("(exp(exp(-1/x**2))-1)/exp(-1/x**2)"), x, 0, 4)
    elif stem == "symbolic-infinite-products-and-sums-lose-their-domains":
        yield call("summation", E("a**x"), (x, 1, E("oo")))
    elif stem == "product-fractional-power-loses-phase":
        k = E("Symbol('k', positive=True, integer=True)")
        n = E("Symbol('n', positive=True, integer=True)")
        yield call(
            "product",
            E("(-Symbol('k', positive=True, integer=True)-1)**Rational(3,2)"),
            (k, 1, n),
        )
    elif stem == "nsimplify-chops-components-beyond-tolerance":
        yield call(
            "nsimplify", E("Float('1e-40', 70)"), rational=False, tolerance=1e-45
        )
    elif stem == "strict-infinity-comparisons-must-retain-the-endpoint":
        yield call("sympify", E("Abs(Symbol('y', extended_real=True)) + 1 < oo"))
    elif stem == "reciprocal-trig-functions-are-not-always-extended-real":
        for name in ("tan", "cot", "sec", "csc"):
            a = E(f"{name}(Symbol('r', real=True) + pi/2)")
            yield call("sympify", ST("_obj_attr_get", a, T("is_extended_real")))
    elif stem == "extended-real-products-and-sums-can-be-nan":
        for a in [
            E("oo*Symbol('r', real=True)"),
            E("2*Symbol('r', real=True)*Symbol('e', extended_real=True)"),
        ]:
            yield call("sympify", ST("_obj_attr_get", a, T("is_extended_real")))
    elif stem == "accumulation-bounds-with-bounds-for-ends":
        for b in ["AccumBounds(0, 1)", "AccumBounds(0, oo)"]:
            yield call("sympify", E(f"{b} + Symbol('r', real=True)*{b}"))
    elif stem == "ask-nonzero-of-imaginary-magnitudes-and-powers":
        for a in [E("Abs(x)"), E("x**4")]:
            yield call("ask", ST("_obj_slot", E("Q.nonzero"), T("call"), a), imag)
    elif stem == "ask-ignores-zero-and-infinite-operands":
        for a in [E("x + I"), E("sqrt(2)*x")]:
            yield call("ask", ST("_obj_slot", E("Q.imaginary"), T("call"), a), imag)
    elif stem == "ask-positive-of-acos-and-acot-at-the-edges":
        real = ST("_obj_slot", E("Q.real"), T("call"), x)
        for a in [E("acot(x)"), E("acot(2*x)")]:
            yield call("ask", ST("_obj_slot", E("Q.positive"), T("call"), a), real)
    elif stem == "beta-density-and-cdf-escape-the-support":
        yield call(
            "Lambda.__call__", ST("density", R("Beta('X', 2, 3)")), E("Rational(9, 8)")
        )
    elif stem == "rayleigh-and-reciprocal-cdfs-escape-the-support":
        yield call("Lambda.__call__", ST("cdf", R("Rayleigh('R', 2)")), -1)
        yield call("Lambda.__call__", ST("cdf", R("Reciprocal('L', 2, 8)")), 16)
    elif stem == "checked-crt-can-return-a-period-that-omits-solutions":
        yield call(
            "Tuple.__getitem__", construct("ntheory.modular.crt", [4, 6], [0, 0]), 1
        )
    elif stem == "concave-polygon-enclosure-can-miss-boundary-crossings":
        yield call(
            "Polygon.encloses",
            E("Polygon((0,0),(6,0),(6,6),(4,6),(4,2),(2,2),(2,6),(0,6))"),
            E("Segment((1,3),(5,3))"),
        )
    elif stem == "convex-polygon-distance-can-miss-the-closest-edge":
        yield call(
            "Polygon.distance",
            E("Polygon((0,0),(3,0),(4,1))"),
            E("Polygon((9,-1),(12,7),(14,1))"),
        )
    elif stem == "convergence-tests-ignore-lattice-poles-and-misclassify-products":
        yield call("Sum.is_convergent", E("Sum(1/(k**2-1), (k,-oo,oo))"))
        yield call("Product.is_convergent", E("Product(1-1/k**2, (k,1,oo))"))
        yield call("Product.is_convergent", E("Product(cos(pi/k), (k,1,oo))"))
    elif stem == "ei-to-li-rewrite-can-change-logarithm-sheet":
        yield call("Basic.rewrite", E("Ei(1+7*I)"), T("li"))
    elif stem == "evalf-loses-digits-at-poles-and-in-small-complex-components":
        yield call("EvalfMixin.evalf", E("loggamma(-5+Rational(1,10**18))"), 15)
    elif stem == "evalf-misses-narrow-integral-peaks":
        yield call(
            "EvalfMixin.evalf",
            E("Integral(1 + exp(-10**7*(x - Rational(1, 3))**2), (x, 0, 1))"),
            15,
        )
    elif stem == "evalf-returns-zero-for-a-tiny-positive-sum":
        yield call(
            "EvalfMixin.evalf",
            E("Sum(Rational(1, 10**20)/(k*log(k)**2), (k, 2, oo))"),
            8,
        )
    elif stem == "meijer-g-at-unity-can-evaluate-to-nan":
        yield call(
            "EvalfMixin.evalf",
            E("meijerg(((Rational(1,2),1,1),()),((Rational(1,2),1),(0,)),1)"),
            25,
        )
    elif stem == "special-functions-raise-at-nonfinite-arguments":
        yield call("EvalfMixin.evalf", E("lowergamma(oo, 1)"), 15)
        yield call("floor", E("3*lowergamma(oo, 1)"))
    elif stem == "fresnels-of-a-large-argument-wrong-from-the-11th-digit":
        yield call("EvalfMixin.evalf", E("fresnels(2*10**10)"), 15)
    elif stem == "float-substitution-loses-digits-near-orthogonal-polynomial-roots":
        yield call("legendre", 7, E("Float('0.741531185599394')"))
        yield call("hermite", 5, E("Float('0.958572464613819')"))
    elif stem == "finite-complement-loses-symbolic-exclusion":
        yield call(
            "Complement", E("FiniteSet(Symbol('z', real=True),3,6)"), E("FiniteSet(6)")
        )
    elif stem == "inequality-solvers-discard-held-denominator-poles":
        r = E(
            "Gt(Mul((x-2)*(x-3)**2, Pow(x-2,-1,evaluate=False),evaluate=False),0,evaluate=False)"
        )
        yield call("reduce_inequalities", [r], x)
    elif stem == "irrational-integer-powers-need-not-be-irrational":
        yield call(
            "sympify",
            ST(
                "_obj_attr_get",
                E("Symbol('x', irrational=True)**2"),
                T("is_irrational"),
            ),
        )
    elif stem == "log-finiteness-with-zero-admitting-assumptions":
        yield call(
            "sympify",
            ST(
                "_obj_attr_get",
                E("log(3*Symbol('x',integer=True),evaluate=False)"),
                T("is_finite"),
            ),
        )
    elif stem == "matrix-assumptions-ignore-shape-and-adjoint":
        yield call(
            "ask",
            E("Q.symmetric(MatrixSymbol('A',2,2)*MatrixSymbol('B',2,2))"),
            E(
                "Q.symmetric(MatrixSymbol('A',2,2)) & Q.symmetric(MatrixSymbol('B',2,2))"
            ),
        )
    elif stem == "matrix-derivative-drops-a-shifted-trace-square":
        a = E("MatrixSymbol('A',3,3)")
        yield call("diff", E("trace(Identity(3)-MatrixSymbol('A',3,3))**2"), a)
    elif stem == "ode-series-omit-required-coefficients":
        yield call(
            "dsolve",
            E("Derivative(f(x),x,2)+f(x)"),
            E("f(x)"),
            hint=T("2nd_power_series_ordinary"),
            n=6,
        )
    elif stem == "bessel-asymptotic-series-have-wrong-signs":
        yield call("Expr.series", E("besselk(0, x)"), x, E("oo"), 3)
    elif stem == "closed-sums-miss-exceptional-parameters":
        k = E("Symbol('k', integer=True)")
        n = E("Symbol('n', integer=True, nonnegative=True)")
        yield call(
            "summation",
            E(
                "(-1)**Symbol('k', integer=True)"
                "*binomial(Symbol('n', integer=True, nonnegative=True),"
                " Symbol('k', integer=True))"
            ),
            (k, 0, n),
        )
    elif stem == "definite-integrals-jump-between-the-ends":
        yield call("integrate", E("1/(2 + I*cos(x))"), (x, 0, E("2*pi")))
        yield call("integrate", E("x*Heaviside(x - 1)"), (x, -3, 2))
    elif stem == "fourier-transforms-assume-a-positive-frequency":
        r = E("Symbol('r', real=True)")
        yield call("fourier_transform", E("1/(x**2 + 1)"), x, r)
    elif stem == "limits-of-abs-use-the-real-sign":
        yield call("limit", E("Abs(x + y)"), x, 0)
    elif stem == "loggamma-limits-left-of-zero-use-log-gamma":
        yield call("limit", E("loggamma(x)"), x, E("-Rational(1, 2)"))
    elif stem == "mellin-conditions-drop-the-argument-bound":
        yield call("integrate", E("1/(1 + y*x**2)"), (x, 0, E("oo")))
    elif stem == "mellin-transforms-are-inverted-term-by-term-on-different-lines":
        yield call("integrate", E("1/((x**2 + 3)*(x**2 + 2))"), (x, 1, E("oo")))
    elif stem == "series-convergence-tests-read-order-as-size":
        k = E("Symbol('k', integer=True, positive=True)")
        sine = E(
            "sin(Symbol('k', integer=True, positive=True))"
            "/Symbol('k', integer=True, positive=True)"
        )
        yield call("Sum.is_convergent", construct("Sum", sine, (k, 1, E("oo"))))
    elif stem == "oscillating-unit-circle-limit-loses-correlation":
        yield call("limit", E("sin(4/x-5)**2+cos(4/x-5)**2"), x, 0, dir=T("+"))
    elif stem == "radsimp-introduces-a-conjugate-zero":
        yield call(
            "radsimp", E("1/(Symbol('x',real=True)+sqrt(Symbol('y',positive=True)))")
        )
    elif stem == "radsimp-rewrites-half-integer-powers-as-square-roots":
        yield call("radsimp", E("1/(1+x**Rational(3,2))"))
    elif stem == "refine-principal-power-can-drop-imaginary-factor":
        yield call("refine", E("sqrt(x**2)"), imag)
    elif stem == "count-roots-rejects-a-complex-point":
        yield call("count_roots", E("x**2+1"), E("I"), E("I"))
    elif stem == "decompose-misses-nonmonic-integer-components":
        yield call("decompose", E("4*x**4+4*x**3+x**2+1"))
    elif stem == "resultant-loses-sign-after-odd-degree-swap":
        yield call("resultant", x, E("x**3+1"), x)
    elif stem == "rsolve-initial-expression-leaks-the-index":
        yield call(
            "rsolve",
            E("(-16*n**2+32*n-12)*f(n-1)+(4*n**2-12*n+9)*f(n)"),
            E("f(n)"),
            {1: E("binomial(2*n+1,3)")},
        )
    elif stem == "rsolve-poly-returns-inconsistent-free-ansatz":
        yield call("rsolve_poly", [-1, E("n+1")], E("n**2"), n)
    elif stem == "rsolve-returns-zero-despite-initial-values":
        yield call("rsolve", E("f(n+2) - 2*n*f(n+1) + f(n)"), E("f(n)"), [1, 0])
    elif stem == "scaled-ei-series-drops-the-leading-term":
        yield call("Expr.series", E("x*exp(-x)*Ei(x)"), x, E("oo"), 4)
    elif stem == "seed877-boolean-comparison-folds":
        yield call("simplify_logic", E("Eq(10*zoo*x,2*z)"))
    elif stem == "solveset-principal-branch-candidates":
        yield call("solveset", E("x**Rational(1,3)+1"), x, domain=E("S.Reals"))
    elif stem == "square-free-list-can-merge-coincident-finite-field-factors":
        yield call("sqf_list", E("(x-1)*(x+2)"), x, modulus=3)
    elif stem == "symmetric-factorizations-contaminate-compatible-zero-pivots":
        yield call("MatrixBase.cholesky", E("diag(0,1)"), hermitian=False)


LEGACY_SCENARIOS = {
    "coordinatesymbols-symbol-cache-overwrites-its-coordinate-system": (
        "CoordinateSymbol.chart_identity",
        None,
        ["int", 0],
    ),
    "printing-under-evaluatefalse-shows-231": (
        "str",
        "evaluate-false",
        ["div", ["int", 2], ["int", 3]],
    ),
    "a-product-with-a-zero-factor-is-sometimes-nonzero": (
        "assumptions",
        "held-zero-product",
        ["pow", ["neg", ["fn", "cos", ["const", "GoldenRatio"]]], ["rat", -1, 2]],
    ),
}


def subsystem_cases(stem):
    """Typed reproductions for the subsystem correction pages."""
    from _native_case_types import ST, D, E, T

    def call(op, *args, **kwargs):
        return op, args, kwargs

    x = E("x")
    if stem == "algebraic-field-sign-from-the-leading-coefficient":
        field = ST("_obj_call", D("QQ"), T("algebraic_field"), E("sqrt(2)"))
        elem = ST("_obj_call", field, T("from_sympy"), E("2 - sqrt(2)"))
        yield call("_obj_call", field, T("is_negative"), elem)
    elif stem == "diophantine-drops-solutions-from-a-point-on-two-axes":
        yield call("diophantine", E("2*x*y + y*z + z*x"))
    elif stem == "elliptic-curve-orders-and-torsion":
        curve = ST(
            "_obj_construct", T("sympy.ntheory.elliptic_curve.EllipticCurve"), -3, 3
        )
        point = ST("_obj_slot", curve, T("call"), 1, 1)
        yield call("EllipticCurvePoint.order", point)
    elif stem == "equal-domain-elements-compare-unequal":
        p = "Poly(x*y + x + z**2, x, y, z, modulus=2)"
        squared = E("Poly(x**2*y**2 + x**2 + z**4, x, y, z, modulus=2)")
        yield call("_obj_slot", E(f"{p}*{p}"), T("eq"), squared)
    elif stem == "evalf-chop-drops-numbers-inside-the-expression":
        yield call("N", E("sqrt(10**6 + 1)/1000"), 1, chop=True)
    elif stem == "integral-of-cancelling-powers-divides-by-zero":
        primitive = ST("integrate", E("a**x*b**x"), x)
        yield call("Basic.subs", primitive, [(E("b"), 2), (E("a"), E("Rational(1,2)"))])
    elif stem == "is-monotonic-ignores-jumps-and-corners":
        f = E("Piecewise((x, x < 0), (x - 5, True))")
        yield call("is_increasing", f, E("S.Reals"), x)
    elif stem == "nroots-fails-at-repeated-roots":
        yield call("nroots", E("(x - 1)**3"))
    elif stem == "pdsolve-returns-a-root-of-a-power":
        u = "Function('u')(x,y)"
        eq = E(f"y**2*Derivative({u},x) + x*Derivative({u},y) - x*({u} - 2*y)")
        yield call("pdsolve", eq)
    elif stem == "pdsolve-returns-an-answer-for-one-sign-of-a-variable":
        u = "Function('u')(x,y)"
        yield call("pdsolve", E(f"y*Derivative({u},x) - x*Derivative({u},y) - 2*{u}"))
    elif stem == "transform-refuses-a-change-of-sign":
        yield call("integrate", x, E("(x, a, b)"))
    elif stem == "rsolve-returns-zero-for-the-general-solution":
        yield call("rsolve", E("(n + 1)*f(n + 1) - (n + 3)*f(n)"), E("f(n)"))
    elif stem == "stirling-with-distance-and-few-sets":
        yield call("stirling", 7, 0, d=2)
    elif stem == "trigsimp-groebner-leaves-a-symbol-for-i":
        yield call("trigsimp_groebner", E("exp(2*I*x) + exp(-2*I*x)"))
    elif stem == "collect-splits-a-complex-exponential":
        yield call("collect", E("x*exp(I*y/2) + x**2"), x)
    elif stem == "conjugates-move-into-functions-on-their-branch-cuts":
        yield call("Basic.subs", E("conjugate(loggamma(x))"), x, E("-Rational(1, 2)"))
    elif stem == "elimination-divides-by-zeros-in-another-form":
        q = "log(6) - log(2) - log(3)"
        matrix = E(f"Matrix([[{q},1,2,3],[{q},2,4,7],[0,1,1,5],[0,2,5,9]])")
        yield call("MatrixBase.inv", matrix)
    elif stem == "elliptic-integrals-on-a-branch-cut":
        yield call(
            "N", E("elliptic_f(asin(Rational(1229, 1000)), Rational(25, 3))"), 15
        )
    elif stem == "equals-certified-counterexamples":
        yield call("Expr.equals", E("sqrt(x**2)"), E("Abs(x)"))
        yield call("Expr.equals", E("(-1)**E"), E("I"))
    elif stem == "complex-improper-integrals-can-hide-slower-divergence":
        yield call("integrate", E("atanh(x)"), E("(x, 2, oo)"))
    elif stem == "formal-puiseux-coefficients-keep-the-unshifted-variable":
        fps = ST("fps", E("acosh(x)"), x, 1)
        yield call("_obj_call", fps, T("truncate"), 3)
    elif stem == "noninteger-orthogonal-degrees-can-be-truncated-or-reflected":
        yield call("N", E("jacobi(Rational(1, 2), 1, 2, Rational(1, 3))"), 15)
        yield call("N", E("legendre(I, -Rational(1, 3))"), 15)
    elif stem == "formal-power-series-contradict-their-function":
        fps = ST("fps", E("1/(1 - x - x**2)"), x)
        yield call("_obj_call", fps, T("truncate"), 4)
    elif stem == "hyperbolic-functions-of-acoth-on-its-cut":
        yield call("Basic.subs", E("sinh(acoth(x))"), x, E("-Rational(1, 2)"))
    elif stem == "hyperexpand-exponential-integral-is-complex-for-negative-arguments":
        expanded = ST("hyperexpand", E("hyper((1, 1), (2, 2), x)"))
        yield call("Basic.subs", expanded, x, -1)
    elif stem == "images-of-integers-in-half-lines":
        yield call(
            "Intersection",
            E("ImageSet(Lambda(x, 3*x), S.Integers)"),
            E("Interval.open(0, oo)"),
        )
    elif stem == "images-of-sets-without-a-simpler-form":
        yield call("imageset", x, E("sqrt(x)"), E("Interval(-1, 4)"))
    elif stem == "monotonic-functions-with-a-flat-point":
        yield call("is_monotonic", E("x**3"), E("S.Reals"), x)
    elif stem == "set-ends-written-in-two-forms":
        yield call(
            "Union",
            E("Interval.Ropen(0, sqrt(3 + 2*sqrt(2)))"),
            E("Interval.Lopen(1 + sqrt(2), 5)"),
        )
    elif stem == "solveset-leaves-a-refuted-radical-root-undecided":
        root = E("sqrt(2)*x*sqrt(1/(x + 1)) + (x + 1)*(sqrt(2)*sqrt(1/(x + 1)) - 1)")
        yield call("solveset", root, x, E("S.Reals"))
    elif stem == "meijer-g-at-unity-uses-one-side-of-a-jump":
        value = E("meijerg([[], [1]], [[0], []], x)")
        yield call("Basic.subs", ST("hyperexpand", value), x, 1)
    elif stem == "polynomial-roots-strip-a-parameter-without-a-common-scale":
        yield call("diff", E("RootSum(x**3 + a*x + a**3, tan, x)"), E("a"))
    elif stem == "integrals-from-infinity-down-raise-a-typeerror":
        yield call("integrate", E("1/(x*log(x)**2)"), (x, E("oo"), 2))
    elif stem == "integration-with-parameters-fills-the-memory":
        # The other integral of the page fills the memory in SymPy.
        yield call(
            "integrate",
            E(
                "(x**2*log(x)**2 + 2*x*log(x)**2 + 3*x*log(x) - 3)"
                "/(x**2*log(x)**2 + x*log(x)**2 + 3*x*log(x))"
            ),
            x,
        )
    elif stem == "one-sided-limits-of-powers-come-from-the-right":
        yield call("limit", E("2**(1/x)"), x, 0, dir="-")
    elif stem == "ei-limits-at-zero-change-the-sheet-of-the-logarithm":
        yield call("limit", E("Ei(-x) - log(x)"), x, 0, dir="-")
    elif stem == "definite-integrals-take-a-value-from-another-branch":
        yield call("integrate", E("x**Rational(1, 3)*exp(x)"), (x, -3, -1))
    elif stem == "integrate-raises-where-a-method-gives-up":
        yield call("integrate", E("exp(x/log(x**2 + 1))*log(x)/log(x**2 + 1)"), x)
    elif stem == "zeta-of-a-very-large-order-raises":
        yield call("zeta", E("-Integer(2**64 + 1)"))
    elif stem == "spherical-bessel-rewrites-have-the-wrong-sign-or-order":
        rewritten = ST(
            "Basic.rewrite", E("jn(Symbol('n', integer=True), x)"), T("besselj")
        )
        yield call(
            "Basic.subs", rewritten, [(E("Symbol('n', integer=True)"), 0), (x, -1)]
        )


def doc_cases(root):
    for path in sorted((root / "docs/known-differences").glob("*.md")):
        text = path.read_text(encoding="utf-8")
        origin = path.relative_to(root).as_posix()
        if path.stem in LEGACY_SCENARIOS:
            op, arg, desc = LEGACY_SCENARIOS[path.stem]
            yield {
                "kind": "expr",
                "op": op,
                "arg": arg,
                "desc": desc,
                "source": origin,
                "raw_reference": True,
            }
        if path.stem == "asincoth8is-extended-real-is-sometimes-true":
            yield {
                "kind": "expr",
                "op": "assumptions",
                "arg": "coth-asin-warmed",
                "desc": ["fn", "asin", ["fn", "coth", ["int", 8]]],
                "source": origin,
                "raw_reference": True,
            }
        if path.stem == "oo-1sqrtnis-extended-positive-is-true-for-negative-n":
            for inf, fact in (
                ("oo", "is_extended_positive"),
                ("-oo", "is_extended_negative"),
            ):
                yield {
                    "kind": "expr",
                    "op": "assumptions",
                    "arg": fact,
                    "desc": [
                        "add",
                        ["const", inf],
                        ["div", ["int", 1], ["fn", "sqrt", ["sym", "n"]]],
                    ],
                    "source": origin,
                    "raw_reference": True,
                }
        for op, args in structured_cases(path.stem):
            from just.fuzzing._fuzz_table import encode

            yield {
                "kind": "table",
                "op": "@" + op,
                "arg": None,
                "desc": [
                    "table",
                    op,
                    0,
                    [encode(arg, [i]) for i, arg in enumerate(args)],
                    {},
                ],
                "source": origin,
                "raw_reference": True,
            }
        for op, args, kwargs in (
            *combo24_cases(path.stem),
            *subsystem_cases(path.stem),
        ):
            from just.fuzzing._fuzz_table import encode

            yield {
                "kind": "table",
                "op": "@" + op,
                "arg": None,
                "desc": [
                    "table",
                    op,
                    0,
                    [encode(arg, [i]) for i, arg in enumerate(args)],
                    {
                        key: encode(value, [len(args) + i])
                        for i, (key, value) in enumerate(kwargs.items())
                    },
                ],
                "source": origin,
                "raw_reference": True,
            }
        for op, args in INLINE_CASES.get(path.stem, ()):
            yield {
                "kind": "table",
                "op": "@" + op,
                "arg": None,
                "desc": ["table", op, 0, [["$s", "E", arg] for arg in args], {}],
                "source": origin,
                "raw_reference": True,
            }
        for block in re.findall(r"```python\n(.*?)```", text, re.DOTALL):
            if any(line.startswith(">>> ") for line in block.splitlines()):
                block = "\n".join(
                    line[4:]
                    for line in block.splitlines()
                    if line.startswith((">>> ", "... "))
                )
            try:
                tree = ast.parse(block)
            except SyntaxError:
                continue
            bindings = {}
            for stmt in tree.body:
                if isinstance(stmt, ast.Assign) and len(stmt.targets) == 1:
                    lhs = stmt.targets[0]
                    if (
                        isinstance(lhs, ast.Name)
                        and (value := source(stmt.value, bindings)) is not None
                    ):
                        bindings[lhs.id] = ast.parse(value, mode="eval").body
                    elif (
                        isinstance(lhs, ast.Tuple)
                        and isinstance(stmt.value, ast.Call)
                        and ast.unparse(stmt.value.func)
                        in ("symbols", "sp.symbols", "sympy.symbols")
                        and stmt.value.args
                        and isinstance(stmt.value.args[0], ast.Constant)
                        and isinstance(stmt.value.args[0].value, str)
                    ):
                        names = stmt.value.args[0].value.split()
                        if len(names) == len(lhs.elts) and all(
                            isinstance(e, ast.Name) for e in lhs.elts
                        ):
                            for target, name in zip(lhs.elts, names, strict=True):
                                value = ast.Call(
                                    func=ast.Name(id="Symbol", ctx=ast.Load()),
                                    args=[ast.Constant(name)],
                                    keywords=stmt.value.keywords,
                                )
                                if source(value, bindings) is not None:
                                    bindings[target.id] = value
                if isinstance(stmt, (ast.Expr, ast.Assign)):
                    candidate = stmt.value
                elif isinstance(stmt, ast.Assert):
                    candidate = stmt.test
                else:
                    continue
                for call in ast.walk(candidate):
                    if not isinstance(call, ast.Call):
                        continue
                    fn = call.func
                    op = (
                        fn.id
                        if isinstance(fn, ast.Name)
                        else fn.attr
                        if isinstance(fn, ast.Attribute)
                        and isinstance(fn.value, ast.Name)
                        and fn.value.id in ("sp", "sympy")
                        else None
                    )
                    args = call.args
                    if (
                        isinstance(fn, ast.Attribute)
                        and fn.attr in ("charpoly", "QRdecomposition")
                        and op is None
                    ):
                        op = "MatrixBase." + fn.attr
                        args = [fn.value, *args]
                    if op not in CALLS and op not in (
                        "MatrixBase.charpoly",
                        "MatrixBase.QRdecomposition",
                    ):
                        continue
                    rendered = [source(a, bindings) for a in args]
                    kwargs = {k.arg: source(k.value, bindings) for k in call.keywords}
                    if None in rendered or None in kwargs or None in kwargs.values():
                        continue

                    def leaf(s):
                        node = ast.parse(s, mode="eval").body
                        return (
                            ["$s", "T", node.value]
                            if isinstance(node, ast.Constant)
                            and isinstance(node.value, str)
                            else ["$s", "E", s]
                        )

                    yield {
                        "kind": "table",
                        "op": "@" + op,
                        "arg": None,
                        "desc": [
                            "table",
                            op,
                            0,
                            [leaf(s) for s in rendered],
                            {k: leaf(s) for k, s in kwargs.items()},
                        ],
                        "source": origin,
                        "raw_reference": True,
                    }
        for name in sorted(set(re.findall(r"tests/[\w/.-]+\.json", text))):
            data = root / name
            if not data.is_file():
                continue

            def walk(obj, provenance=f"{origin}:{name}"):
                if isinstance(obj, dict):
                    if all(k in obj for k in ("kind", "op", "desc")):
                        yield dict(obj, source=provenance, raw_reference=True)
                    else:
                        for v in obj.values():
                            yield from walk(v, provenance)
                elif isinstance(obj, list):
                    for v in obj:
                        yield from walk(v, provenance)

            yield from walk(json.loads(data.read_text(encoding="utf-8")))


def replay_coverage(root, paths):
    """Separate page provenance, encoded inputs, mutations, and actual runs."""
    from just.fuzzing.hunt_adversarial import BACKENDS

    pages = {
        p.relative_to(root).as_posix(): {}
        for p in sorted((root / "docs/known-differences").glob("*.md"))
    }
    for path in paths:
        with path.open(encoding="utf-8") as stream:
            for line in stream:
                row = json.loads(line)
                case = row.get("case", row)
                source = case.get("source", "").split(":", 1)[0].split("#", 1)[0]
                if source not in pages:
                    continue
                key = json.dumps(
                    [case[k] for k in ("kind", "op", "desc", "arg")], sort_keys=True
                )
                state = pages[source].setdefault(key, [False, False])
                state[0] |= bool(case.get("mutation"))
                backends = row.get("backends", {})
                state[1] |= all(
                    backends.get(b, {}).get("value", [None])[0] == "ok"
                    for b in BACKENDS
                )
    for page, rows in pages.items():
        yield (
            page,
            len(rows),
            sum(m for m, _ in rows.values()),
            sum(r for _, r in rows.values()),
        )


def main():
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit-replays", nargs="+", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    if args.audit_replays:
        print(
            "| Bug page | Distinct inputs | Mutated inputs | Three returned outputs |"
        )
        print("|---|---:|---:|---:|")
        for page, cases, mutated, dispatched in replay_coverage(
            root, args.audit_replays
        ):
            print(f"| `{page}` | {cases} | {mutated} | {dispatched} |")
        return
    for c in doc_cases(root):
        print(json.dumps(c, sort_keys=True))


if __name__ == "__main__":
    main()
