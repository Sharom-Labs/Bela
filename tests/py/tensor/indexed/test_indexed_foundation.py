"""Independent SymPy 1.14 comparisons of the native indexed family.

No cached bela results, structural normalization, or runtime oracle fallback.
"""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


def namespace(engine):
    ns = vars(engine).copy()
    ns["Array"] = importlib.import_module(f"{engine.__name__}.tensor.array").Array
    ns.update(vars(importlib.import_module(f"{engine.__name__}.tensor.index_methods")))
    ns.update({name: engine.Symbol(name, integer=True) for name in "ijklmnp"})
    ns.update({name: engine.Symbol(name) for name in "xyz"})
    ns.update({name: engine.IndexedBase(name) for name in "AB"})
    return ns


def snapshot(engine, value):
    if isinstance(value, dict):
        return sorted(
            [(snapshot(engine, k), snapshot(engine, v)) for k, v in value.items()],
            key=repr,
        )
    if isinstance(value, (set, frozenset)):
        return ("set", sorted([snapshot(engine, v) for v in value], key=repr))
    if isinstance(value, (tuple, list)):
        return (type(value).__name__, [snapshot(engine, v) for v in value])
    if value is None or isinstance(value, (str, bool, int)):
        return value
    return (type(value).__name__, engine.srepr(value))


def evaluate(engine, source):
    try:
        return snapshot(engine, eval(source, namespace(engine)))
    except Exception as exc:  # noqa: BLE001 -- compare original exceptions
        return ("ERROR", type(exc).__name__, str(exc))


SOURCES = [
    "Idx('q')",
    "Idx(i)",
    "Idx(i+2)",
    "Idx(2)",
    "Idx(-3, (0,1))",
    "Idx(i,0)",
    "Idx(i,-2)",
    "Idx(i,oo)",
    "Idx(i,-oo)",
    "Idx(i,x)",
    "Idx(i,(x,y))",
    "Idx(i,(-oo,oo))",
    "Idx(i,(4,1))",
    "Idx(Symbol('q'))",
    "Idx(Symbol('q',integer=False))",
    "Idx(Rational(1,2))",
    "Idx(i,())",
    "Idx(i,(1,2,3))",
    "Idx(i,Rational(3,2))",
    "Idx(i,Symbol('q',integer=False))",
    "Idx(i,(0,Rational(1,2)))",
    "(Idx(i).args,Idx(i).func(*Idx(i).args),Idx(i).free_symbols)",
    "(Idx(i,n).args,Idx(i,n).free_symbols,Idx(i,n).lower,Idx(i,n).upper)",
    "Idx(i,n).subs(n,m)",
    "Idx(i,(0,n)).subs(n,1.5)",
    "Idx(i,n).xreplace({i:j,n:m})",
    "Idx(i,n).subs(i,2)",
    "(IndexedBase('a').args,IndexedBase('a').shape,IndexedBase('a').free_symbols)",
    "IndexedBase('a',shape=n)",
    "IndexedBase('a',shape=())",
    "IndexedBase('a',shape=(n,m)).free_symbols",
    "IndexedBase(Symbol('a',integer=True)) == IndexedBase('a',integer=True)",
    "IndexedBase('a',positive=True) == IndexedBase('a',positive=True,real=True)",
    "IndexedBase('a',positive=True) != IndexedBase('a')",
    "IndexedBase('a',shape=(n,m))[i]",
    "IndexedBase('a',shape=(n,m))[i,j,k]",
    "Indexed(IndexedBase('a',shape=(n,m)),i)",
    "Indexed('a')",
    "Indexed(A[i],j)",
    "Indexed(x+1,i)",
    "A[i,j] == A[(i,j)] == A[[i,j]] == A[Tuple(i,j)]",
    "(A[i,j].args,A[i,j].indices,A[i,j].base,A[i,j].rank,A[i,j].name)",
    "A[i,j].shape",
    "A[i,j].ranges",
    "Indexed('a',Idx(i,n),Idx(j,m)).shape",
    "Indexed('a',Idx(i,n),Idx(j)).shape",
    "Indexed(IndexedBase('a',shape=(2,3)),Idx(i,n),Idx(j)).ranges",
    "Indexed(IndexedBase('a',shape=(2,3)),Idx(i,n),Idx(j)).shape",
    "IndexedBase('a',shape=(n,m))[i,j].subs(m,n)",
    "A[i].subs(A,{1:2})",
    "A[1].subs(A,{1:2})",
    "A[2].subs(A,range(5))",
    "IndexedBase(range(0))",
    "Indexed(Tuple(4,5),1)",
    "(A[i].free_symbols,A[i,j+k].free_symbols,A[i].func(*A[i].args))",
    "(2*A[i]+3*A[i]).coeff(A[i])",
    "(A[i]/A[i+1]).coeff(A[i])",
    "A[i].subs([(A[i],A[j]),(A[j],x)])",
    "A[i].subs({A[i]:A[j],A[j]:x},simultaneous=True)",
    "(A[i]*A[j]).xreplace({A[i]:A[j],A[j]:A[i]})",
    "A[i].diff(A[j])",
    "A[i,j].diff(A[k,l])",
    "A[i,i].diff(A[j,k])",
    "A[i].diff(A[i,j])",
    "A[i].diff(B[j])",
    "A[i].diff(i)",
    "A[i+1].diff(i)",
    "A[i,j].diff(x)",
    "(A[i]**3).diff(A[j],2)",
    "sin(A[i]*A[j]).diff(A[k])",
    "(A[i]*A[j]).diff(A[k],A[l])",
    "Derivative(A[i],A[j],evaluate=False).doit()",
    "Subs(A[i],A[i],A[j]).diff(A[k])",
    "Subs(A[i]*x,x,A[j]).diff(A[k])",
    "Subs(A[i]*x,A[j],x).diff(A[k])",
    "Subs(Function('f')(A[i]),A[i],A[k]).diff(A[j])",
    "Subs(Derivative(Function('f')(x),x),x,A[i]).diff(A[j])",
    "Subs(A[i],A[i],A[j]**2).diff(A[k],2)",
    "Sum(2*A[Idx('q')],(Idx('q'),-oo,oo)).diff(A[j]).doit()",
    "Sum(A[i]*A[j],(i,0,2)).diff(A[k])",
    "(A[i].is_constant(),A[i].is_constant(j),A[i].is_constant(i))",
    "exp(A[i]).series(A[i],0,3)",
    "Order(A[i]**4,A[i]).contains(A[i]**5)",
    "Order(A[i]**4,A[i]).contains(A[i]**3)",
    "(IndexedBase('a',commutative=False)[i]*IndexedBase('b',commutative=False)[j]).args",
    "IndexedBase('a',commutative=False)[i]*IndexedBase('b',commutative=False)[j] != IndexedBase('b',commutative=False)[j]*IndexedBase('a',commutative=False)[i]",
    "(IndexedBase('a',positive=True).is_real,IndexedBase('a',positive=True)[i].is_positive)",
    "(Idx(i,x).upper.is_integer,Idx(i,x).is_integer)",
    "(A[i].is_integer,A[i].is_real,A[i].is_commutative)",
    "(latex(A[i,j]),pretty(A[i,j]),latex(Idx('alpha')),pretty(Idx('alpha')))",
    "(latex(A[i]**2+sin(A[j])),pretty(A[i]**2+sin(A[j])))",
]


@pytest.mark.parametrize("source", SOURCES)
def test_indexed_live(source):
    assert evaluate(sympy_bela, source) == evaluate(sympy, source)


@pytest.mark.parametrize("left,right", [(5, 1)])
@pytest.mark.parametrize("op", ["<", "<=", ">", ">="])
def test_bound_comparisons(left, right, op):
    source = f"Idx('i',({left},4)) {op} {right}"
    assert evaluate(sympy_bela, source) == evaluate(sympy, source)


@pytest.mark.parametrize(
    "assumptions", ["positive=True", "integer=True", "commutative=False", "real=False"]
)
def test_assumption_rebuilds(assumptions):
    source = f"IndexedBase('a',shape=(n,m),{assumptions})[i,j].subs(n,2)"
    for engine in (sympy_bela, sympy):
        e = eval(source, namespace(engine))
        # Full predicates are compared independently, not just srepr.
        predicates = [
            getattr(e, "is_" + fact)
            for fact in ("integer", "real", "positive", "commutative", "finite")
        ]
        if engine is sympy_bela:
            actual = predicates
        else:
            assert actual == predicates


def test_user_function_hooks_and_original_exception():
    for engine in (sympy_bela, sympy):
        A = engine.IndexedBase("A")
        i, j = engine.symbols("i j", integer=True)

        class F(engine.Function):
            def fdiff(self, argindex=1):
                return 2 * self.args[0]

        assert F(A[i]).diff(A[j]) == 2 * A[i] * engine.KroneckerDelta(i, j)
        original = RuntimeError("indexed callback sentinel")

        class Broken(engine.Function):
            def fdiff(self, argindex=1, error=original):
                raise error

        with pytest.raises(RuntimeError) as raised:
            Broken(A[i]).diff(A[j])
        assert raised.value is original


def test_public_identity_and_noniterability():
    for engine in (sympy_bela, sympy):
        module = importlib.import_module(f"{engine.__name__}.tensor.indexed")
        from_iterables = importlib.import_module(
            f"{engine.__name__}.utilities.iterables"
        )
        A = module.IndexedBase("A")
        i = module.Idx("i")
        assert type(A[i]) is engine.Indexed
        assert A[i] == engine.Indexed(A, i)
        assert not from_iterables.iterable(A)
        assert not from_iterables.iterable(A[i])
        with pytest.raises(TypeError):
            iter(A[i])


@pytest.mark.parametrize(
    "source",
    [
        "IndexedBase(Tuple(1,2))",
        "IndexedBase(Array([1,2]))",
        "Indexed(Array([x,x**2]),1)",
        "Indexed(Matrix([[1,2],[3,4]]),1,0)",
        "Indexed(Tuple(x,y),i)",
        "Indexed(Range(5),i)",
        'IndexedBase(Symbol("a",integer=True)).subs(Symbol("a",integer=True),Symbol("b",integer=True))',
        'Sum(A[Idx("q",n)],(Idx("q",n),0,n-1)).subs(n,3)',
        "(A[i]**4).diff(A[j],3)",
        "(A[i,j]**3).diff(A[k,l],2)",
        "Subs(Subs(A[i],A[i],x),x,A[j]).diff(A[k])",
        "A[i].diff(A)",
        'Idx("q").diff(Idx("q"))',
    ],
)
def test_array_bases_and_rebuilds(source):
    assert evaluate(sympy_bela, source) == evaluate(sympy, source)


@pytest.mark.parametrize(
    "source",
    [
        'latex(Indexed("x3",Idx("i",Symbol("N"))))',
        'latex(Indexed("x4",Idx("i",(x,y))))',
        "A[i].is_meromorphic(i,0)",
        "A[i].is_meromorphic(A[i],0)",
        "solveset(A[i]-1,A[i],S.Reals)",
        "nonlinsolve([A[i],0],A[i],y)",
    ],
)
def test_downstream_examples(source):
    assert evaluate(sympy_bela, source) == evaluate(sympy, source)


@pytest.mark.parametrize(
    "source",
    [
        'Idx("q",(None,n))',
        'Idx("q",(n,None))',
        'Idx("q",[])',
        'Idx("q",[0,n])',
        'Idx("q","m")',
        'Idx("q",(0,"m"))',
        "A[()]",
        "A[[]]",
        "A[:]",
        "A[None]",
        "IndexedBase(1)[i].free_symbols",
        "IndexedBase(1)[i].diff(i)",
        'IndexedBase("a",shape=[])[i].shape',
        'IndexedBase("a",positive=True).func(*IndexedBase("a",positive=True).args) == IndexedBase("a",positive=True)',
        'IndexedBase("a",positive=True).assumptions0',
    ],
)
def test_constructor_refusals(source):
    assert evaluate(sympy_bela, source) == evaluate(sympy, source)


@pytest.mark.parametrize(
    "source",
    [
        "Idx(2,(None,n))",
        "IndexedBase(None)",
        "Indexed(Tuple(x,y),i).shape",
        "Indexed(Range(5),i).shape",
        "Indexed(Array([x,x**2]),i).shape",
        "Indexed(Array([x,x**2]),i).diff(x)",
        "Indexed(Array([x,x**2]),i).subs(i,1)",
        "Indexed(Array([[x,y],[x**2,y**2]]),i,j).subs({i:1,j:0})",
    ],
)
def test_concrete_array_integration(source):
    assert evaluate(sympy_bela, source) == evaluate(sympy, source)


@pytest.mark.parametrize(
    "operation",
    [
        ".subs(n,2)",
        ".xreplace({n:2})",
        ".func(*e.args)",
    ],
)
def test_explicit_assumptions_reconstruction(operation):
    def result(engine):
        ns = namespace(engine)
        e = engine.IndexedBase(engine.Symbol("a"), shape=ns["n"], positive=True)
        ns["e"] = e
        rebuilt = eval("e" + operation, ns)
        return snapshot(
            engine, (rebuilt.args, rebuilt.is_positive, rebuilt.assumptions0)
        )

    assert result(sympy_bela) == result(sympy)


@pytest.mark.parametrize(
    "source",
    [
        "IndexedBase(1).is_number",
        "IndexedBase(1)[2].is_number",
        "(IndexedBase(1)[2]+3).is_number",
        "A[2].is_number",
    ],
)
def test_scalar_base_number_metadata(source):
    assert evaluate(sympy_bela, source) == evaluate(sympy, source)


@pytest.mark.parametrize(
    "source",
    [
        'Indexed(MatrixSymbol("M",n,m),i,j)',
        'Indexed(MatrixSymbol("M",n,m),1,2)',
        'Indexed(MatrixSymbol("M",n,m),i,j).shape',
        'A[i,j].subs(A,MatrixSymbol("M",n,m))',
        "IndexedBase(Matrix([[1,2],[3,4]]))",
        "Indexed(Matrix([[1,2],[3,4]]),i,j).shape",
        "A[i].subs(A,ImmutableMatrix([[1,2]])).subs(i,1)",
    ],
)
def test_existing_matrix_family_interop(source):
    assert evaluate(sympy_bela, source) == evaluate(sympy, source)


@pytest.mark.parametrize("iterable", [False, True])
def test_user_array_protocols(iterable):
    results = []
    for engine in (sympy_bela, sympy):

        class Container(engine.Basic):
            def __getitem__(self, index):
                return 7 + index

            shape = (3,)

        if iterable:
            Container.__iter__ = lambda self: iter((7, 8, 9))
        obj = Container(engine.Integer(3))
        A = engine.IndexedBase("A")
        i = engine.Symbol("i", integer=True)
        result = (
            engine.Indexed(obj, i).shape,
            engine.Indexed(obj, 1),
            A[1].subs(A, obj),
            A[i].subs(A, obj).subs(i, 1),
        )
        results.append(snapshot(engine, result))
    assert results[0] == results[1]


def test_user_array_original_exception_on_native_rebuild():
    for engine in (sympy_bela, sympy):
        original = IndexError("array protocol sentinel")

        class Container(engine.Basic):
            def __getitem__(self, index, error=original):
                raise error

            def __iter__(self):
                return iter(())

        A = engine.IndexedBase("A")
        with pytest.raises(IndexError) as raised:
            A[1].subs(A, Container())
        assert raised.value is original


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_indexed_constructor_and_layout_transport(package):
    s = import_compat(package)
    i = s.Idx("i", (0, 1))
    j = s.Idx("j", (0, 2))
    a = s.IndexedBase("A", shape=(2, 3), offset=5, strides=(3, 1))
    assert a.shape == (2, 3)
    assert a.offset == 5
    assert a.strides == (3, 1)
    assert a[i, j].shape == (2, 3)
    assert i.lower == 0 and i.upper == 1
    assert s.Indexed([7, 9], 1) == 9
    error = importlib.import_module(package + ".tensor.indexed").IndexException
    with pytest.raises(error):
        a[0, 1, 2]


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_contraction_structure_sets_and_nested_terms(package):
    s = import_compat(package)
    get = importlib.import_module(
        package + ".tensor.index_methods"
    ).get_contraction_structure
    i = s.Idx("i", 2)
    x, y = s.IndexedBase("x"), s.IndexedBase("y")
    expr = x[i] * y[i]
    assert get(expr) == {(i,): {expr}}
    assert get(x[i]) == {None: {x[i]}}
