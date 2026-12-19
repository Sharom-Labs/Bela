"""Category theory against SymPy: objects, morphisms, categories and
diagrams (``sympy.categories.baseclasses``), the grid layout and Xy-pic
drawing (``sympy.categories.diagram_drawing``), and the containers they
are built on (``Str``, ``Dict``). Each case is evaluated in both and
compared by ``srepr``, ``str``, ``latex`` and ``pretty``."""

import inspect

import pytest
import sympy
import sympy.categories
import sympy.categories.baseclasses
import sympy.core.symbol
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.categories as _bela_sympy_categories  # noqa: F401 - load the submodule
import sympy_bela.sympy.categories.baseclasses as _bela_sympy_categories_baseclasses  # noqa: F401 - load the submodule
from module_namespace import public
from sympy_bela.sympy.core.symbol import Str

CASES = [
    # -- Str and Dict
    "Str('f')",
    'Str("it\'s")',
    "Str('f') == Str('f')",
    "Str('f') == Str('g')",
    "Str('f').name",
    "Str('f').args",
    "Str('f').free_symbols",
    "Str('f').is_commutative",
    "Tuple(Str('b'), Str('a'))",
    "sorted([Str('b'), Str('a'), x], key=default_sort_key)",
    "Str('a').compare(Str('b'))",
    "Str('a').compare(x)",
    "Str(1)",
    "Dict({x: 1, 2: x})",
    "Dict((1, 2), (3, 4))",
    "Dict()",
    "Dict({x: 1})[x]",
    "Dict({x: 1}).get(y, 5)",
    "x in Dict({x: 1})",
    "Dict({x: 1}) == {x: 1}",
    "len(Dict({x: 1, 2: 3}))",
    "sorted(Dict({x: 1, 2: 3}).keys(), key=default_sort_key)",
    "Dict({x: 1}).subs(x, 3)",
    "Dict({x: Str('f')})",
    "sympify({x: 1})",
    "Dict(1, 2)",
    # -- objects and morphisms
    "A",
    "A == Symbol('A')",
    "A == Object('A')",
    "A.name",
    "A.free_symbols",
    "Object('A', positive=True)",
    "FiniteSet(A, B, x)",
    "f",
    "f.domain",
    "f.codomain",
    "f.name",
    "f.args",
    "f.free_symbols",
    "IdentityMorphism(A)",
    "IdentityMorphism(A).codomain",
    "g * f",
    "(g * f).components",
    "(g * f).domain",
    "(g * f).codomain",
    "h * g * f",
    "CompositeMorphism(f, g, h)",
    "CompositeMorphism([f, g])",
    "CompositeMorphism(f)",
    "f * IdentityMorphism(A)",
    "IdentityMorphism(B) * f",
    "IdentityMorphism(A) * IdentityMorphism(A)",
    "(h * g * f).flatten('u')",
    "f * g",
    "f * None",
    "CompositeMorphism(f, None, 1)",
    "NamedMorphism(A, B, '')",
    "Morphism(A, B)",
    "sorted([g, f, IdentityMorphism(A), g * f], key=default_sort_key)",
    "FiniteSet(g, f, g * f)",
    # -- categories and diagrams
    "Category('K')",
    "Category('K', FiniteSet(A, B), [Diagram([f])])",
    "Category('K', FiniteSet(A, B)).objects",
    "Category('K').name",
    "Category('')",
    "Class(FiniteSet(A, B))",
    "Diagram()",
    "Diagram([f])",
    "Diagram([f, g])",
    "Diagram([f, g]).premises",
    "Diagram([f, g]).objects",
    "Diagram([f, g]).hom(A, C)",
    "Diagram({f: 'unique'})",
    "Diagram({f: ['unique', 'isomorphism'], g: 'unique'})",
    "Diagram([f, g], {g * f: 'unique'})",
    "Diagram([f, g], {g * f: 'unique'}).conclusions",
    "Diagram([f], [g])",
    "Diagram(Dict({f: FiniteSet('unique'), g: 'unique'}))",
    "Diagram([f, g], {f: 'u', g * f: 'v'}).subdiagram_from_objects(FiniteSet(A, B))",
    "Diagram([f]).subdiagram_from_objects(FiniteSet(A, D))",
    "Diagram({IdentityMorphism(A): 'unique'})",
    "Diagram().is_subdiagram(Diagram())",
    "Diagram().is_subdiagram(Diagram([f]))",
    "Diagram([f]).is_subdiagram(Diagram())",
    "Diagram([f]).is_subdiagram(Diagram([f, g]))",
    "Diagram([f, g]).is_subdiagram(Diagram([f]))",
    "Diagram([f, g], {g * f: 'unique'}).is_subdiagram(Diagram([f, g]))",
    "Diagram([f, g], {g * f: 'unique'}).hom(A, C)",
    "Diagram([f, g], {g * f: 'unique'}).hom(A, A)",
    "Diagram([f, g], {g * f: 'unique'}).subdiagram_from_objects(FiniteSet())",
    "(g * f).flatten('')",
    "Category('K').hom(A, B)",
    "Category('K').all_morphisms()",
    # -- grids and drawing
    "str(DiagramGrid(Diagram([f, g])))",
    "str(DiagramGrid(Diagram([f, g, h, k])))",
    "str(DiagramGrid(Diagram([f, g, h, k]), layout='sequential'))",
    "str(DiagramGrid(Diagram([f, g, h]), transpose=True))",
    "str(DiagramGrid(Diagram([f, g, h, k]), groups=[[A, B], [C, D]]))",
    "DiagramGrid(Diagram([f, g])).morphisms",
    "xypic_draw_diagram(Diagram([f, g], {g * f: 'unique'}))",
    "xypic_draw_diagram(Diagram([f, g, h, k]))",
    "xypic_draw_diagram(Diagram([f, g, h, k]), layout='sequential')",
    "xypic_draw_diagram(Diagram([f, g, NamedMorphism(B, B, 'l')]))",
    "xypic_draw_diagram(Diagram([f, NamedMorphism(B, A, 'r')]))",
    "xypic_draw_diagram(Diagram([f, g]), diagram_format='@+1cm')",
    "xypic_draw_diagram(Diagram([f]))",
    "xypic_draw_diagram(Diagram([f]), layout='sequential')",
    "xypic_draw_diagram(Diagram([f]), transpose=True)",
    "xypic_draw_diagram(Diagram([f, g]))",
    "xypic_draw_diagram(Diagram([f, g]), layout='sequential')",
    "xypic_draw_diagram(Diagram([f, g]), transpose=True)",
    "xypic_draw_diagram(Diagram([f, g, NamedMorphism(A, C, 'h')]))",
    "xypic_draw_diagram(Diagram([f, g, NamedMorphism(A, C, 'h')]), layout='sequential')",
    "xypic_draw_diagram(Diagram([f, g, NamedMorphism(A, C, 'h')]), transpose=True)",
]


def run(M, c):
    cat = M.categories
    ns = public(M)
    ns.update({k: getattr(cat, k) for k in cat.__all__})
    ns["Class"] = cat.baseclasses.Class
    ns["Str"] = Str if M is sympy_bela else sympy.core.symbol.Str
    ns["Dict"] = M.Dict
    A, B, C, D = (cat.Object(n) for n in "ABCD")
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        A=A,
        B=B,
        C=C,
        D=D,
        f=cat.NamedMorphism(A, B, "f"),
        g=cat.NamedMorphism(B, C, "g"),
        h=cat.NamedMorphism(C, D, "h"),
        k=cat.NamedMorphism(A, D, "k"),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, tuple):
        return repr(tuple(M.srepr(a) if isinstance(a, M.Basic) else repr(a) for a in v))
    if isinstance(v, list):
        return repr([M.srepr(a) if isinstance(a, M.Basic) else repr(a) for a in v])
    if isinstance(v, (set, frozenset)):
        return repr(sorted(str(a) for a in v))
    if isinstance(v, dict):
        return repr(sorted((str(a), str(b)) for a, b in v.items()))
    if isinstance(v, (bool, type(None), str, int)):
        return repr(v)
    return " | ".join(
        [
            M.srepr(v),
            str(v),
            repr(v),
            M.latex(v),
            M.pretty(v),
            M.pretty(v, use_unicode=False),
        ]
    )


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def _grid_printers(M):
    cat = M.categories
    A, B, C = (cat.Object(n) for n in "ABC")
    f = cat.NamedMorphism(A, B, "f")
    g = cat.NamedMorphism(B, C, "g")
    grid = cat.DiagramGrid(cat.Diagram([f, g]))
    return M.latex(grid), M.pretty(grid)


def test_grid_printing():
    assert _grid_printers(sympy_bela) == _grid_printers(sympy)


def test_object_is_a_symbol_of_its_own_class():
    A = sympy_bela.categories.Object("A")
    assert isinstance(A, sympy_bela.Symbol)
    assert type(A) is sympy_bela.categories.Object
    assert type((A + 1).args[1]) is sympy_bela.categories.Object
    assert A != sympy_bela.Symbol("A")
    assert (A + 1).subs(A, 2) == 3


def test_pickle():
    import pickle

    cat = sympy_bela.categories
    A, B = cat.Object("A"), cat.Object("B")
    for e in (
        A,
        Str("f"),
        sympy_bela.Dict({A: 1}),
        cat.NamedMorphism(A, B, "f"),
        cat.Diagram([cat.NamedMorphism(A, B, "f")]),
    ):
        assert pickle.loads(pickle.dumps(e)) == e


def test_is_subdiagram_signature():
    assert str(inspect.signature(sympy_bela.categories.Diagram.is_subdiagram)) == str(
        inspect.signature(sympy.categories.Diagram.is_subdiagram)
    )


def test_formatter_exception_is_not_replaced_by_core_error():
    cat = sympy_bela.categories
    f = cat.NamedMorphism(cat.Object("A"), cat.Object("B"), "f")
    d = cat.Diagram([f])
    drawer = cat.XypicDiagramDrawer()

    def fail(_arrow):
        raise RuntimeError("formatter sentinel")

    drawer.default_arrow_formatter = fail
    with pytest.raises(RuntimeError, match="formatter sentinel"):
        drawer.draw(d, cat.DiagramGrid(d))


def _binding_outcome(function, args, kwargs):
    try:
        return function(*args, **kwargs)
    except (TypeError, NotImplementedError) as exc:
        return type(exc).__name__, str(exc)


@pytest.mark.parametrize(
    ("method", "args", "kwargs"),
    [
        ("hom", (), {}),
        ("hom", (None,), {}),
        ("hom", (None, 1), {}),
        ("hom", (None, 1, 2, 3), {}),
        ("hom", (None, 1, 2), {"A": 3}),
        ("hom", (None, 1, 2), {"wrong": 3}),
        ("hom", (), {"self": None, "A": 1, "B": 2}),
        ("hom", (None,), {"B": 2, "A": 1}),
        ("all_morphisms", (), {}),
        ("all_morphisms", (None, 1), {}),
        ("all_morphisms", (None,), {"self": None}),
        ("all_morphisms", (None,), {"wrong": 1}),
        ("all_morphisms", (), {"self": None}),
    ],
)
def test_category_query_argument_binding(method, args, kwargs):
    expected = _binding_outcome(
        getattr(sympy.categories.Category, method), args, kwargs
    )
    actual = _binding_outcome(getattr(sympy_bela.categories.Category, method), args, kwargs)
    assert actual == expected
