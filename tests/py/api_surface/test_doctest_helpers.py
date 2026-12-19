"""Helpers SymPy's docstring examples use (``just sympy-doctests``),
against SymPy: top-level names, module-level helpers and their results."""

import importlib

import pytest

CASES = [
    # Top-level names SymPy exports.
    (
        "sympy",
        (
            "[n in __all__ for n in ('trailing', 'prod', 'vectorize', 'arity', "
            "'symarray', 'flatten', 'group', 'cartes', 'threaded', 'timed', "
            "'singularityintegrate', 'check_assumptions', 'reshape')]"
        ),
    ),
    ("sympy", "trailing(128), trailing(63), trailing(0), trailing(-12)"),
    ("sympy", "prod(range(1, 5)), prod([], 3), prod([x, 2], y)"),
    ("sympy", "flatten([1, [2, (3,)]]), group([1, 1, 2]), has_dups((1, 2, 1))"),
    ("sympy", "list(subsets([1, 2], 2)), list(variations([1, 2], 2))"),
    ("sympy", "list(rotations([1, 2, 3])), has_variety((1, 1))"),
    ("sympy", "failing_assumptions(6*x + y, positive=True)"),
    ("sympy", "arity(lambda x, y: x), list(cartes([1], [2, 3]))"),
    ("sympy", "symarray('a', (2, 3)).tolist()"),
    ("sympy", "symarray('', 3, positive=True)[0].is_positive"),
    ("sympy", "list2numpy([x, 1]).tolist(), matrix2numpy(Matrix([[x]])).tolist()"),
    # sympy.core.evalf's helpers.
    ("sympy.core.evalf", "bitcount(5), bitcount(-8), fastlog((0, 5, 1, 3))"),
    ("sympy.core.evalf", "fastlog(None), fastlog((0, 0, 0, 0))"),
    ("sympy.core.evalf", "pure_complex(S(2) + 3*I), pure_complex(S(2), or_real=True)"),
    # crt(check=False): the plain CRT result, unverified.
    (
        "sympy.ntheory.modular",
        "crt([12, 6, 17], [3, 4, 2]), crt([3, 5], [2, 3], check=False)",
    ),
    ("sympy.ntheory.modular", "crt([0, 5], [2, 3], check=False)"),
    # Poly.rem/quo/exquo retract their own result to the ring.
    (
        "sympy",
        "Poly(x**2 + 1, x).quo(Poly(x - 1, x)), Poly(x**2 + 1, x).quo(Poly(2*x, x))",
    ),
    ("sympy", "Poly(2*x**2 - 2, x).exquo(Poly(2*x - 2, x))"),
    # The pretty form of a Range with symbolic bounds.
    ("sympy", "pretty(Range(n, n + 20, 3)), pretty(Range(n, n + 6, 3))"),
    ("sympy", "pretty(Range(n, oo, 2)), pretty(Range(-oo, n, 2), use_unicode=False)"),
    # A user BinaryRelation's reflexivity; a user Function's _eval_refine.
    (
        "sympy",
        (
            "class MyRel(BinaryRelation):\n"
            "    name = 'R'\n"
            "    is_reflexive = False\n"
            "R = MyRel()\n"
            "R.register(Number, Number)(lambda a, b, assumptions: a > b)\n"
            "ask(R(x, x)), ask(R(2, 1)), ask(R(1, 2)), ask(R(2, 2))"
        ),
    ),
    (
        "sympy",
        (
            "class MyAbs(Function):\n"
            "    @classmethod\n"
            "    def eval(cls, x, assumptions=True):\n"
            "        if AssumptionsWrapper(x, assumptions).is_nonnegative:\n"
            "            return x\n"
            "    def _eval_refine(self, assumptions):\n"
            "        return MyAbs.eval(self.args[0], assumptions)\n"
            "MyAbs(x), MyAbs(x).refine(Q.positive(x)), refine(MyAbs(x) + 1, Q.positive(x))"
        ),
    ),
    # Free group elements: printed by __str__, classes named as SymPy's.
    (
        "sympy.combinatorics.free_groups",
        (
            "F, a, b = free_group('a b')\n"
            "sstr(FreeGroupElement), sstr(a*b**2), type(a), sstr([a, F.identity])"
        ),
    ),
    (
        "sympy.combinatorics.fp_groups",
        "F, a, b = free_group('a b')\ntype(FpGroup(F, [a**2]).dtype(a))",
    ),
    # A Polyhedron rotated after reset (corners back to a Tuple).
    (
        "sympy.combinatorics.polyhedron",
        (
            "Permutation = type(cube.pgroup[0])\n"
            "c = cube.copy()\n"
            "c.rotate(0)\n"
            "c.reset()\n"
            "c.rotate(Permutation([[1, 2]], size=8))\n"
            "c.corners"
        ),
    ),
    # ArrowStringDescription keeps None attributes and prints as SymPy's.
    (
        "sympy.categories.diagram_drawing",
        (
            "a = ArrowStringDescription(unit='mm', curving=None, curving_amount=None, "
            "looping_start='u', looping_end='l', horizontal_direction='', "
            "vertical_direction='', label_position='_', label='f')\n"
            "str(a), a.curving, a.looping_start, a.forced_label_position"
        ),
    ),
    (
        "sympy.categories.diagram_drawing",
        (
            "a = ArrowStringDescription('mm', '^', 12, None, None, 'd', 'r', '_', 'f')\n"
            "a.arrow_style = '{-->}'\n"
            "a.label_displacement = '>'\n"
            "str(a), a.looping_end"
        ),
    ),
    # NO's iterators are generators; Flatten is a printable iterator.
    (
        "sympy.physics.secondquant",
        (
            "a, b = symbols('a b', above_fermi=True)\n"
            "i, j = symbols('i j', below_fermi=True)\n"
            "no = NO(Fd(a)*F(i)*F(b)*Fd(j))\n"
            "type(no.iter_q_creators()).__name__, list(no.iter_q_annihilators())"
        ),
    ),
    (
        "sympy.tensor.array.arrayop",
        (
            "A = Array(range(6)).reshape(2, 3)\n"
            "f = Flatten(A)\n"
            "sstr(f), next(f), list(f), list(Flatten([[1, 2], [3, 4]])), list(Flatten(Matrix([[1, 2]])))"
        ),
    ),
    # CoordSystem.transformation is a Lambda of a Matrix; Lambda relations
    # with Matrix bodies give their entries.
    (
        "sympy.diffgeom.rn",
        (
            "import warnings\n"
            "warnings.simplefilter('error')\n"
            "R2_r.transformation(R2_p), R2_p.transformation(R2_r)(1, 2)"
        ),
    ),
    (
        "sympy.diffgeom",
        (
            "p = Patch('P', Manifold('M', 2))\n"
            "a, b = symbols('a b', real=True)\n"
            "r, t = symbols('r t', nonnegative=True)\n"
            "rel = {('C', 'P'): Lambda((a, b), Matrix([sqrt(a**2 + b**2), atan2(b, a)])), "
            "('P', 'C'): Lambda((r, t), Matrix([r*cos(t), r*sin(t)]))}\n"
            "C = CoordSystem('C', p, [a, b], rel)\n"
            "P = CoordSystem('P', p, [r, t], rel)\n"
            "u, v = C.symbols\n"
            "u.rewrite(P), sqrt(u**2 + v**2).rewrite(P).simplify(), C.transform(P)"
        ),
    ),
    # Basic.__new__(Add, ...) (sympy.strategies.util.new) is an unevaluated Add.
    (
        "sympy.strategies",
        (
            "e = Basic.__new__(Add, 3*x, S(5))\n"
            "e, type(e).__name__, e.args, e == Add(3*x, 5, evaluate=False)"
        ),
    ),
    (
        "sympy.strategies",
        (
            "rl = glom(lambda x: x.as_coeff_Mul()[1], lambda x: x.as_coeff_Mul()[0], "
            "lambda cnt, arg: cnt * arg)\n"
            "rl(Add(x, -x, 3*x, 2, 3, evaluate=False))"
        ),
    ),
]


def run(root, module, src):
    M = importlib.import_module(root)
    _ = M.__all__
    ns = dict(vars(M))
    mod = importlib.import_module(root + module.removeprefix("sympy"))
    # dir(): a package may provide its names lazily (module __getattr__).
    ns.update({n: getattr(mod, n) for n in dir(mod) if not n.startswith("__")})
    ns["BinaryRelation"] = importlib.import_module(root + ".assumptions").BinaryRelation
    wrapper = importlib.import_module(root + ".assumptions.wrapper")
    ns["AssumptionsWrapper"] = wrapper.AssumptionsWrapper
    x, y = M.symbols("x y")
    ns.update(x=x, y=y, n=M.Symbol("n", integer=True))
    *body, last = src.split("\n")
    try:
        exec("\n".join(body), ns)  # noqa: S102 - our own test snippets
        return str(eval(last, ns))
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


@pytest.mark.parametrize(("module", "src"), CASES)
def test_same_as_sympy(module, src):
    assert run("sympy_bela.sympy", module, src) == run("sympy", module, src)
