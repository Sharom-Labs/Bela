"""Simplification inputs and targets. See README.md for attribution and domains."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Case:
    id: str
    category: str
    source: str
    expression: str
    target: str
    variables: str  # x: real, p/q: positive, n: positive integer
    points: tuple[tuple[str, ...], ...]
    domain: str


REAL = (("-7/4",), ("-1/8",), ("0",), ("3/8",), ("1",), ("11/4",))
PAIR = (("-7/4", "3/8"), ("3/8", "-7/4"), ("0", "1"), ("1", "0"), ("3/2", "7/4"))
POS = (("1/8",), ("1/2",), ("1",), ("3/2",), ("5",))
POS_PAIR = (("1/8", "7/4"), ("1/2", "1/8"), ("1", "1"), ("5", "3/2"))
HALF_INT = (("1/2",), ("1",), ("3/2",), ("2",), ("7/2",))
INTEGER = (("1",), ("2",), ("3",), ("7",))
NO_VARS = ((),)

CASES = (
    Case(
        "pythagorean",
        "trig",
        "simplify:test_simplify_other",
        "sin(x)**2 + cos(x)**2",
        "1",
        "x",
        REAL,
        "all real x",
    ),
    Case(
        "double-angle",
        "trig",
        "trigsimp:test_trigsimp1 (symmetric sum, y=x)",
        "2*sin(x)*cos(x)",
        "sin(2*x)",
        "x",
        REAL,
        "all real x",
    ),
    Case(
        "sine-sum",
        "trig",
        "trigsimp:test_trigsimp1",
        "sin(x+y) + sin(x-y)",
        "2*sin(x)*cos(y)",
        "xy",
        PAIR,
        "all real x,y",
    ),
    Case(
        "cosine-difference",
        "trig",
        "trigsimp:test_trigsimp1",
        "cos(x+y) - cos(x-y)",
        "-2*sin(x)*sin(y)",
        "xy",
        PAIR,
        "all real x,y",
    ),
    Case(
        "tangent-product",
        "trig",
        "trigsimp:test_trigsimp1",
        "2*tan(x)*cos(x)",
        "2*sin(x)",
        "x",
        REAL,
        "cos(x) != 0",
    ),
    Case(
        "atan-exact",
        "trig",
        "Fungrim:7dd050",
        "atan(2-sqrt(3))",
        "pi/12",
        "",
        NO_VARS,
        "principal real arctangent",
    ),
    Case(
        "atan-eighth",
        "trig",
        "Fungrim:a9ecff",
        "atan(sqrt(2)-1)",
        "pi/8",
        "",
        NO_VARS,
        "principal real arctangent",
    ),
    Case(
        "denest-sum",
        "radicals",
        "sqrtdenest:test_sqrtdenest",
        "sqrt(5+2*sqrt(6))",
        "sqrt(2)+sqrt(3)",
        "",
        NO_VARS,
        "principal square roots",
    ),
    Case(
        "denest-offset",
        "radicals",
        "Original: non-denesting control",
        "sqrt(3+2*sqrt(3))",
        "sqrt(3+2*sqrt(3))",
        "",
        NO_VARS,
        "principal roots; hold control",
    ),
    Case(
        "denest-difference",
        "radicals",
        "sqrtdenest:test_sqrtdenest (sign variant)",
        "sqrt(5-2*sqrt(6))",
        "sqrt(3)-sqrt(2)",
        "",
        NO_VARS,
        "principal square roots",
    ),
    Case(
        "principal-cube-root",
        "radicals",
        "simplify:test_nthroot",
        "(90+34*sqrt(7))**Rational(1,3)",
        "3+sqrt(7)",
        "",
        NO_VARS,
        "positive radicand",
    ),
    Case(
        "rationalize",
        "radicals",
        "radsimp:test_radsimp (variant)",
        "1/(2+sqrt(3))",
        "2-sqrt(3)",
        "",
        NO_VARS,
        "principal square root",
    ),
    Case(
        "root-of-square",
        "radicals",
        "Original: real branch control",
        "Pow(x**2,Rational(1,2),evaluate=False)",
        "Abs(x)",
        "x",
        REAL,
        "all real x",
    ),
    Case(
        "log-constants",
        "logs-exps",
        "simplify:test_simplify_expr",
        "log(2)+log(3)",
        "log(6)",
        "",
        NO_VARS,
        "positive log arguments",
    ),
    Case(
        "log-scale",
        "logs-exps",
        "simplify:test_simplify_expr",
        "log(2*p)-log(2)",
        "log(p)",
        "p",
        POS,
        "p > 0",
    ),
    Case(
        "log-weighted",
        "logs-exps",
        "simplify:test_logcombine_1 (positive specialization)",
        "log(p)+2*log(q)",
        "log(p*q**2)",
        "pq",
        POS_PAIR,
        "p,q > 0",
    ),
    Case(
        "log-quotient",
        "logs-exps",
        "simplify:test_logcombine_1 (specialized exponent)",
        "3*log(p)-log(q)",
        "log(p**3/q)",
        "pq",
        POS_PAIR,
        "p,q > 0",
    ),
    Case(
        "exp-product",
        "logs-exps",
        "powsimp:test_powsimp",
        "exp(x)*exp(y)",
        "exp(x+y)",
        "xy",
        PAIR,
        "all real x,y",
    ),
    Case(
        "exp-factored",
        "logs-exps",
        "simplify:test_simplify_issue_1308",
        "exp(Rational(-1,2))+exp(Rational(-3,2))",
        "(1+E)*exp(Rational(-3,2))",
        "",
        NO_VARS,
        "real constants",
    ),
    Case(
        "fraction-sum",
        "rational",
        "simplify:test_simplify_expr",
        "1/x+1/y",
        "(x+y)/(x*y)",
        "xy",
        (PAIR[0], PAIR[1], PAIR[4]),
        "x*y != 0",
    ),
    Case(
        "zero-numerator",
        "rational",
        "simplify:test_simplify_expr",
        "(4+4*x-2*(2+2*x))/(2+2*x)",
        "0",
        "x",
        REAL,
        "x != -1",
    ),
    Case(
        "cancel-square",
        "rational",
        "simplify:test_simplify_expr",
        "(-4*x*y**2-2*y**3-2*x**2*y)/(x+y)**2",
        "-2*y",
        "xy",
        PAIR,
        "x+y != 0",
    ),
    Case(
        "cancel-common",
        "rational",
        "simplify:test_simplify_expr",
        "(x+x*y)/x",
        "1+y",
        "xy",
        (PAIR[0], PAIR[1], PAIR[3], PAIR[4]),
        "x != 0",
    ),
    Case(
        "difference-cubes",
        "rational",
        "Original: removable pole",
        "(x**3-1)/(x-1)",
        "1+x+x**2",
        "x",
        tuple(pt for pt in REAL if pt != ("1",)),
        "x != 1",
    ),
    Case(
        "gamma-step",
        "special",
        "simplify:test_simplify_other",
        "gamma(p+1)/gamma(p)",
        "p",
        "p",
        HALF_INT,
        "p > 0",
    ),
    Case(
        "gamma-repeat",
        "special",
        "gammasimp:test_gammasimp (iterated recurrence)",
        "gamma(p+3)/gamma(p)",
        "p*(p+1)*(p+2)",
        "p",
        HALF_INT,
        "p > 0",
    ),
    Case(
        "gamma-reflection",
        "special",
        "gammasimp:test_gammasimp",
        "gamma(x)*gamma(1-x)",
        "pi/sin(pi*x)",
        "x",
        (("-3/2",), ("-1/2",), ("1/2",), ("3/2",)),
        "real noninteger x",
    ),
    Case(
        "factorial-step",
        "special",
        "simplify:test_simplify_other (quotient term)",
        "factorial(n)/gamma(n)",
        "n",
        "n",
        INTEGER,
        "positive integer n",
    ),
    Case(
        "hyper-empty",
        "special",
        "simplify:test_simplify_expr",
        "hyper([],[],x)",
        "exp(x)",
        "x",
        REAL,
        "all real x",
    ),
    Case(
        "piecewise-condition",
        "piecewise",
        "simplify:test_Piecewise (condition isolated)",
        "Piecewise((x,x < (x+1)*(x-1)-x**2+2),(2,True))",
        "Piecewise((x,x < 1),(2,True))",
        "x",
        REAL,
        "all real x, including x=1",
    ),
    Case(
        "piecewise-values",
        "piecewise",
        "simplify:test_Piecewise (branches adapted)",
        "Piecewise((x*(x+1)-(x+1),x < 0),(sin(x)**2+cos(x)**2,True))",
        "Piecewise((x**2-1,x < 0),(1,True))",
        "x",
        REAL,
        "all real x",
    ),
    Case(
        "piecewise-merge",
        "piecewise",
        "Original: equal values on both sides",
        "Piecewise((sin(x)**2+cos(x)**2,x <= 0),(1,True))",
        "1",
        "x",
        REAL,
        "all real x",
    ),
    Case(
        "piecewise-nested",
        "piecewise",
        "Original: first-match and equality boundary",
        "Piecewise((Piecewise((x,x < 0),(0,True)),x <= 1),(0,True))",
        "Piecewise((x,x < 0),(0,True))",
        "x",
        REAL,
        "all real x, including x=0 and x=1",
    ),
    Case(
        "piecewise-branch-guard",
        "piecewise",
        "Original: branch-local removable pole",
        "Piecewise((3,Eq(x,1)),((x**2-1)/(x-1),True))",
        "Piecewise((3,Eq(x,1)),(x+1,True))",
        "x",
        REAL,
        "all real x; x=1 takes first branch",
    ),
)


def stress_cases():
    """Original deterministic families; derivations and scope in README.md."""
    from math import comb

    def case(family, index, category, lhs, rhs, variables, points, domain):
        return Case(
            f"{family}-{index:02}",
            category,
            f"Original: {family}",
            lhs,
            rhs,
            variables,
            points,
            domain,
        )

    small = (("-3/4",), ("-1/4",), ("0",), ("1/4",), ("3/4",))
    twod = (("-3/8", "1/4"), ("1/8", "-3/8"), ("0", "0"), ("3/8", "3/8"))
    branch = (("-3",), ("-1",), ("-1/8",), ("0",), ("1/8",), ("1",), ("3",))
    reflection = (("-3/2",), ("-1/2",), ("1/2",), ("3/2",))

    def poly(coeffs, degree_step=1):
        return (
            "+".join(f"({a})*x**{i * degree_step}" for i, a in enumerate(coeffs) if a)
            or "0"
        )

    def product(a, b):
        return [
            sum(x * b[k - i] for i, x in enumerate(a) if 0 <= k - i < len(b))
            for k in range(len(a) + len(b) - 1)
        ]

    for i, (a, b) in enumerate(
        (
            (2, 5),
            (3, 7),
            (5, 11),
            (6, 13),
            (7, 17),
            (10, 19),
            (11, 23),
            (13, 29),
            (14, 31),
            (15, 37),
        ),
        1,
    ):
        # Square and then reconstruct the positive root, including a 3-surd square.
        k = i + 1
        yield case(
            "surd-three",
            i,
            "radicals",
            f"sqrt({k * k + a + b}+{2 * k}*sqrt({a})+{2 * k}*sqrt({b})+2*sqrt({a * b}))",
            f"{k}+sqrt({a})+sqrt({b})",
            "",
            NO_VARS,
            "principal positive roots",
        )
        yield case(
            "surd-nested",
            i,
            "radicals",
            f"sqrt({k * k + a + b}+2*sqrt({a * b})+{2 * k}*sqrt({a + b}+2*sqrt({a * b})))",
            f"{k}+sqrt({a})+sqrt({b})",
            "",
            NO_VARS,
            "principal positive roots",
        )
        yield case(
            "surd-cubic",
            i,
            "radicals",
            f"({k**3 + 3 * k * a}+{3 * k * k + a}*sqrt({a}))**Rational(1,3)",
            f"{k}+sqrt({a})",
            "",
            NO_VARS,
            "principal positive roots",
        )
        yield case(
            "surd-reciprocal",
            i,
            "radicals",
            f"1/(sqrt({b})-sqrt({a}))",
            f"(sqrt({b})+sqrt({a}))/{b - a}",
            "",
            NO_VARS,
            "positive denominator",
        )

        u, v = f"({k}*x)", f"({k + 1}*y)"
        yield case(
            "multi-angle-product",
            i,
            "trig",
            f"cos({u}+{v})-cos({u}-{v})",
            f"-2*sin({u})*sin({v})",
            "xy",
            twod,
            "real x,y",
        )
        yield case(
            "multi-angle-cubic",
            i,
            "trig",
            f"3*sin({u})-4*sin({u})**3",
            f"sin({3 * k}*x)",
            "x",
            small,
            "real x",
        )
        yield case(
            "multi-angle-telescope",
            i,
            "trig",
            f"sin({u}+{v})*cos({v})-cos({u}+{v})*sin({v})",
            f"sin({u})",
            "xy",
            twod,
            "real x,y",
        )
        yield case(
            "multi-angle-chebyshev",
            i,
            "trig",
            f"8*cos({u})**4-8*cos({u})**2+1",
            f"cos({4 * k}*x)",
            "x",
            small,
            "real x",
        )

        yield case(
            "hyperbolic-shift",
            i,
            "hyperbolic-exp",
            f"(cosh({u})+sinh({u}))*exp(-{k - 1}*x)",
            "exp(x)",
            "x",
            small,
            "real x",
        )
        yield case(
            "hyperbolic-rotate",
            i,
            "hyperbolic-exp",
            f"cosh({u}+{v})-cosh({u})*cosh({v})",
            f"sinh({u})*sinh({v})",
            "xy",
            twod,
            "real x,y",
        )
        yield case(
            "hyperbolic-quotient",
            i,
            "hyperbolic-exp",
            f"(exp(2*{u})-1)/(exp(2*{u})+1)",
            f"tanh({u})",
            "x",
            small,
            "real x",
        )
        yield case(
            "hyperbolic-invariant",
            i,
            "hyperbolic-exp",
            f"(exp({u})-sinh({u}))**2-sinh({u})**2",
            "1",
            "x",
            small,
            "real x",
        )

        yield case(
            "log-power-scale",
            i,
            "logs-exps",
            f"log(({b}*p)**{k})-log({b}**{k})",
            f"{k}*log(p)",
            "p",
            POS,
            "p > 0",
        )
        yield case(
            "log-product-power",
            i,
            "logs-exps",
            f"log(p**{k}/q**{k + 1})+{k + 1}*log(q)",
            f"{k}*log(p)",
            "pq",
            POS_PAIR,
            "p,q > 0",
        )
        yield case(
            "power-real-exponent",
            i,
            "logs-exps",
            f"(p*q)**(x+{k})/((p*q)**{k}*q**x)",
            "p**x",
            "pqx",
            tuple(pt + sample for pt, sample in zip(POS_PAIR, small, strict=False)),
            "p,q > 0; x real",
        )
        yield case(
            "power-log-real",
            i,
            "logs-exps",
            f"exp(x*log(p**{k}/q**{k + 1}))",
            f"(p**{k}/q**{k + 1})**x",
            "pqx",
            tuple(
                pt + sample
                for pt, sample in zip(reversed(POS_PAIR), small, strict=False)
            ),
            "p,q > 0; x real",
        )

        yield case(
            "piecewise-clip",
            i,
            "piecewise",
            f"Piecewise((-{b},x*16 < -{b}),({a},x*16 > {a}),(16*x,True))",
            f"Min({a},Max(-{b},x*16))",
            "x",
            branch + ((f"{a}/16",), (f"-{b}/16",)),
            "real x; includes both clip boundaries",
        )
        yield case(
            "piecewise-order",
            i,
            "piecewise",
            f"Max({k}*x,{k}*y)+Min({k}*x,{k}*y)",
            f"{k}*(x+y)",
            "xy",
            twod,
            "real x,y",
        )
        yield case(
            "piecewise-dominated",
            i,
            "piecewise",
            f"Piecewise((Piecewise(({k}*x,x < -1),(0,True)),x <= 1),(0,True))",
            f"Piecewise(({k}*x,x < -1),(0,True))",
            "x",
            branch,
            "real x",
        )
        yield case(
            "piecewise-absolute",
            i,
            "piecewise",
            f"Max({k}*(x-1),{k}*(1-x))",
            f"{k}*Abs(x-1)",
            "x",
            branch,
            "real x",
        )

        yield case(
            "gamma-shift",
            i,
            "special",
            f"gamma(p+{k})/(gamma(p)*rf(p,{k - 1}))",
            f"p+{k - 1}",
            "p",
            HALF_INT,
            "p > 0",
        )
        yield case(
            "gamma-reflect-shift",
            i,
            "special",
            f"gamma(x+{k})*gamma(1-x-{k})*sin(pi*x)",
            f"(-1)**{k}*pi",
            "x",
            reflection,
            "real noninteger x",
        )
        yield case(
            "binomial-adjacent",
            i,
            "special",
            f"binomial(n+{k}, {k})/binomial(n+{k}, {k - 1})",
            f"(n+1)/{k}",
            "n",
            INTEGER,
            "positive integer n",
        )
        yield case(
            "factorial-gamma-dual",
            i,
            "special",
            f"factorial(n+{k})*gamma(n)/ (factorial(n)*gamma(n+{k}))",
            f"(n+{k})/n",
            "n",
            INTEGER,
            "positive integer n",
        )

        degree = 10 + 4 * i
        p = [(-1) ** j * (1 + (j * j + 7 * i * j) % 19) for j in range(degree + 1)]
        p[0] += 70  # dominates on |x| <= 3/4, since |p_j| <= 19
        numerator, denominator = product(p, [a, 1]), product(p, [b, 1])
        yield case(
            "rational-dense",
            i,
            "rational",
            f"({poly(numerator)})/({poly(denominator)})",
            f"(x+{a})/(x+{b})",
            "x",
            small,
            "real x where original denominator is nonzero",
        )
        yield case(
            "rational-geometric",
            i,
            "rational",
            f"(1-x**{degree})/({poly([1] * degree)})",
            "1-x",
            "x",
            small,
            "original denominator nonzero",
        )
        yield case(
            "rational-lacunary",
            i,
            "rational",
            f"({poly(product(p[:6], [a, 1]), k)})/({poly(product(p[:6], [b, 1]), k)})",
            f"(x**{k}+{a})/(x**{k}+{b})",
            "x",
            small,
            "original denominator nonzero",
        )
        expanded = "+".join(
            f"{(-1) ** j * comb(degree, j)}*x**{degree - j}*y**{j}"
            for j in range(degree + 1)
        )
        yield case(
            "rational-bivariate",
            i,
            "rational",
            f"(({expanded})-(x-y)**{degree})/(1+x**2+y**2)",
            "0",
            "xy",
            twod,
            "real x,y",
        )

    # Lower-degree rows above are controls; these are a stress tier for GCD
    # and polynomial conversion, with unrelated dense integer coefficients.
    for i, degree in enumerate((72, 96, 128, 160, 192), 1):
        common = [
            80,
            *(1 + ((j**3 + 13 * j + i * j * j) % 47) for j in range(1, degree + 1)),
        ]
        numerator = poly(product(common, [2 + i, -3, 0, 1]))
        denominator = poly(product(common, [5 + i, 1, 2]))
        yield case(
            "rational-high-gcd",
            i,
            "rational",
            f"({numerator})/({denominator})",
            f"(x**3-3*x+{2 + i})/(2*x**2+x+{5 + i})",
            "x",
            (("-1/4",), ("1/8",), ("1/4",)),
            "real x where original denominator is nonzero",
        )


CASES += tuple(stress_cases())
