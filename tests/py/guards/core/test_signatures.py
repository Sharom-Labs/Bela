"""``inspect.signature`` of classes and functions, and calls through
their defaults and keyword names, compared with SymPy's."""

import importlib
import inspect

import pytest
import sympy_bela.sympy as sympy_bela
from module_namespace import public


def _sig(obj):
    """Names, kinds and defaults (SymPy's annotations aside)."""
    return [
        [p.name, p.kind.name, repr(p.default).replace("sympy", "sympy_bela")]
        for p in inspect.signature(obj).parameters.values()
    ]


def _sympy():
    import sympy

    return sympy


def _get(lib, path):
    mod, name = path.rsplit(".", 1)
    return getattr(importlib.import_module(f"{lib}.{mod}"), name)


@pytest.mark.parametrize(
    "path",
    [
        # natively constructed core classes
        "core.basic.Basic",
        "core.basic.Atom",
        "core.symbol.Symbol",
        "core.symbol.Dummy",
        "core.symbol.Wild",
        "core.numbers.Float",
        "core.numbers.Rational",
        "core.numbers.Integer",
        "core.numbers.IntegerConstant",
        "core.power.Pow",
        "core.add.Add",
        "core.mul.Mul",
        "core.containers.Tuple",
        "core.relational.Relational",
        "core.relational.Equality",
        "core.relational.StrictLessThan",
        "core.function.Derivative",
        "core.function.Subs",
        "core.mod.Mod",
        "concrete.summations.Sum",
        "series.limits.Limit",
        "series.order.Order",
        "sets.ConditionSet",
        "sets.FiniteSet",
        "sets.Union",
        "tensor.indexed.Idx",
        "tensor.indexed.Indexed",
        "tensor.indexed.IndexedBase",
        # function classes: SymPy reads `eval`
        "core.function.Function",
        "functions.elementary.trigonometric.sin",
        "functions.elementary.trigonometric.atan2",
        "functions.elementary.exponential.exp",
        "functions.elementary.exponential.log",
        "functions.elementary.miscellaneous.Max",
        "functions.elementary.miscellaneous.MinMaxBase",
        "functions.special.bessel.besselj",
        "functions.special.delta_functions.Heaviside",
        "functions.special.delta_functions.DiracDelta",
        "functions.combinatorial.numbers.divisor_sigma",
        "functions.combinatorial.numbers.bell",
        "logic.boolalg.And",
        "logic.boolalg.Not",
        # domains
        "polys.domains.IntegerRing",
        "polys.domains.FiniteField",
        "polys.domains.RealField",
        "polys.domains.AlgebraicField",
        "polys.domains.PolynomialRing",
        "polys.domains.gaussiandomains.GaussianInteger",
        # functions
        "core.function.expand",
        "core.function.expand_mul",
        "core.function.expand_power_base",
        "core.function.expand_log",
        "core.function.count_ops",
        "core.sympify.sympify",
        "core.evalf.N",
        "core.intfunc.num_digits",
        "core.factor_terms",
        "functions.elementary.miscellaneous.root",
        "logic.boolalg.to_cnf",
        "logic.boolalg.simplify_logic",
        "series.limits.limit",
        "series.gruntz.gruntz",
        "series.series.series",
        "simplify.simplify.nsimplify",
        "simplify.radsimp.radsimp",
        "simplify.radsimp.collect",
        "simplify.radsimp.fraction",
        "simplify.trigsimp.trigsimp",
        "polys.rationaltools.together",
        "polys.densebasic.dmp_ground_nth",
        "polys.densebasic.dup_convert",
        "polys.sqfreetools.dup_sqf_list",
        "polys.rootisolation.dup_isolate_real_roots",
        "polys.factortools.dmp_zz_i_factor",
        "polys.galoistools.gf_frobenius_monomial_base",
        "tensor.array.arrayop.tensorcontraction",
        "utilities.iterables.sequence_partitions",
        # Python-level classes and functions
        "vector.Del",
        "vector.BaseDyadic",
        "vector.VectorZero",
        "vector.VectorAdd",
        "vector.orienters.QuaternionOrienter",
        "diffgeom.Commutator",
        "diffgeom.BaseScalarField",
        "diffgeom.LieDerivative",
        "printing.glsl.GLSLPrinter",
        "printing.octave.OctaveCodePrinter",
        "strategies.tools.canon",
        "strategies.tools.subs",
        "unify.usympy.unify",
        "unify.rewrite.rewriterule",
    ],
)
def test_signature_matches_sympy(path, stored_sympy_reference):
    expected = stored_sympy_reference(
        "[[name, kind, repr(default)] for each parameter of sympy.<path>]",
        {"path": path},
        lambda: _sig(_get("sympy", path)),
    )
    assert _sig(_get("sympy_bela", path)) == expected


def test_user_classes_match_sympy(stored_sympy_reference):
    def signatures(m):
        class F(m.Function):
            @classmethod
            def eval(cls, a, b=2):
                return None

        class B(m.Basic):
            def __new__(cls, p, q):
                return super().__new__(cls, p, q)

        return [_sig(F), _sig(B), _sig(m.Function("f"))]

    expected = stored_sympy_reference(
        "signatures of a Function with eval(cls, a, b=2), a Basic with"
        " __new__(cls, p, q), and Function('f')",
        {},
        lambda: signatures(_sympy()),
    )
    assert signatures(sympy_bela) == expected


@pytest.mark.parametrize(
    "call",
    [
        "expand((x + 1)**2*(y + 1), deep=None)",
        "expand(exp(x + y)*(x + 1)**2, power_exp=None, mul=0)",
        "expand_mul(x*(x + y), deep=None)",
        "expand_power_base((x*y)**z, deep=None, force=True)",
        "together(1/x + 1/y, fraction=None)",
        "radsimp(1/(1 + sqrt(2)), symbolic=None)",
        "collect(x*y + x + x**2*y, x, distribute_order_term=None)",
        "sympify('x^2', convert_xor=True)",
        "N(pi, 5)",
        "Eq(x, x, evaluate=False)",
        "Lt(x, 1, evaluate=False)",
        "Derivative(x**2, x, evaluate=True)",
        "FiniteSet(1, 1, evaluate=False)",
        "Union(Interval(0, 1), Interval(1, 2), evaluate=False)",
        "Add(x, x, evaluate=False, _sympify=True)",
        "Wild('a', exclude=())",
        "Limit(1/x, x, 0, dir='+')",
        "limit(1/x, x, 0, dir='-')",
    ],
)
def test_defaults_and_keywords_behave_as_sympy(call, stored_sympy_reference):
    def run(m):
        ns = public(m)
        ns.update(zip("xyz", m.symbols("x y z")))
        return m.srepr(eval(call, ns))

    expected = stored_sympy_reference(
        "srepr(eval(call)) in SymPy's namespace with symbols x, y, z",
        {"call": call},
        lambda: run(_sympy()),
    )
    assert run(sympy_bela) == expected


def test_cached_native_signature_follows_constructor_replacement():
    class NativeSubclass(sympy_bela.Symbol):
        pass

    assert _sig(NativeSubclass) == _sig(sympy_bela.Symbol)

    def new(cls, name, tag=None):
        return cls.__xnew__(cls, name)

    NativeSubclass.__new__ = new
    assert [p[0] for p in _sig(NativeSubclass)] == ["name", "tag"]


def test_cached_eval_signature_follows_mutable_function_metadata(
    stored_sympy_reference,
):
    def signatures(m):
        class F(m.Function):
            @classmethod
            def eval(cls, a, b):
                return None

        out = [_sig(F), _sig(F)]
        function = F.eval.__func__
        function.__defaults__ = (2,)
        out.append(_sig(F))
        function.__defaults__ = None
        function.__annotations__ = {"b": int}
        out.append(str(inspect.signature(F)))
        function.__annotations__ = {}
        function.__signature__ = inspect.Signature(
            [
                inspect.Parameter("changed", inspect.Parameter.POSITIONAL_ONLY),
            ]
        )
        out.append(str(inspect.signature(F)))
        return out

    expected = stored_sympy_reference(
        "signatures of a Function whose eval(cls, a, b) gains defaults,"
        " annotations and __signature__ in turn",
        {},
        lambda: signatures(_sympy()),
    )
    assert signatures(sympy_bela) == expected


def test_custom_eval_callable_does_not_require_func_attribute():
    class Eval:
        @property
        def __func__(self):
            raise AssertionError("not a bound method")

        def __call__(self, argument):
            return None

    class F(sympy_bela.Function):
        pass

    F.eval = Eval()
    assert [p[0] for p in _sig(F)] == ["argument"]


def test_cached_eval_signature_handles_closures(stored_sympy_reference):
    def signature(m):
        value = m.Symbol("signature_closure")

        class F(m.Function):
            @classmethod
            def eval(cls, argument):
                return value

        return [_sig(F), _sig(F)]

    expected = stored_sympy_reference(
        "signature of a Function whose eval(cls, argument) closes over a Symbol, twice",
        {},
        lambda: signature(_sympy()),
    )
    assert signature(sympy_bela) == expected


def _plain(value):
    return [_plain(v) for v in value] if isinstance(value, list) else int(value)


def test_polys_keyword_names(stored_sympy_reference):
    def run(m):
        db = importlib.import_module(f"{m}.polys.densebasic")
        domains = importlib.import_module(f"{m}.polys.domains")
        ZZ, QQ = domains.ZZ, domains.QQ
        f = [[1, 2], [3]]
        return [
            _plain(db.dmp_ground_nth(f=f, N=(1, 0), u=1, K=ZZ)),
            [str(c) for c in db.dup_convert(f=[1, 2], K0=ZZ, K1=QQ)],
            _plain(db.dmp_ground_LC(f, 1, K=ZZ)),
            _plain(db.dmp_permute(f, P=[1, 0], u=1, K=ZZ)),
        ]

    expected = stored_sympy_reference(
        "[dmp_ground_nth(f=f, N=(1, 0), u=1, K=ZZ),"
        " [str(c) for c in dup_convert(f=[1, 2], K0=ZZ, K1=QQ)],"
        " dmp_ground_LC(f, 1, K=ZZ), dmp_permute(f, P=[1, 0], u=1, K=ZZ)]"
        " for f = [[1, 2], [3]]",
        {},
        lambda: run("sympy"),
    )
    assert run("sympy_bela") == expected
