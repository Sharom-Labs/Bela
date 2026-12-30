"""`to_bytes` and `from_bytes`: every class that files can hold comes back,
here and in another process, and everything else is refused by name."""

import copy
import pickle
import subprocess
import sys
import zlib
from pathlib import Path

import pytest
import sympy_bela.sympy as s
from file_examples import DUMMIES, EXAMPLES, ROOTS, ROWS, class_names, describe
from sympy_bela import from_bytes, to_bytes

x, y, z, n = s.symbols("x y z n")
f, g, h = s.symbols("f g h", cls=s.Function)
HERE = Path(__file__).parents[2] / "support"


@pytest.mark.parametrize("name", EXAMPLES)
def test_a_value_comes_back(name):
    value = EXAMPLES[name]
    data = to_bytes(value)
    again = from_bytes(data)
    assert describe(again) == describe(value)
    assert to_bytes(again) == data


def test_expressions_are_the_same_objects():
    values = {k: v for k, v in (EXAMPLES | DUMMIES).items() if isinstance(v, s.Basic)}
    again = from_bytes(to_bytes(values))
    assert [k for k in values if again[k] != values[k]] == []


def test_every_class_has_an_example():
    names = set()
    for value in EXAMPLES.values():
        names |= class_names(to_bytes(value))
    # `jacobi` and the others are functions like any other here.
    assert sorted(set(ROWS) - names) == []


STORED = HERE.parents[2] / "crates/bela-serialization/tests/files"


@pytest.mark.parametrize(
    "path", sorted(STORED.glob("releases/*.txt")), ids=lambda p: p.stem
)
def test_files_of_every_release_are_read(path):
    """These files are never changed. A failure means that somebody's files
    can't be read any more, or mean something else."""
    lines = path.read_text().splitlines()
    assert len(lines) > 100
    wrong = []
    for line in lines:
        name, file, text = line.split("\t")
        if describe(from_bytes(bytes.fromhex(file))) != text:
            wrong.append(name)
    assert wrong == []


@pytest.mark.parametrize(
    "path", sorted(STORED.glob("releases/*.txt")), ids=lambda p: p.stem
)
def test_the_roots_of_polynomials_keep_their_numbers(path):
    files = dict(line.split("\t")[:2] for line in path.read_text().splitlines())
    for coefficients, values in ROOTS.items():
        roots = from_bytes(bytes.fromhex(files[f"roots of {coefficients}"])).args
        assert [r.args[1] for r in roots] == list(range(len(values)))
        numbers = [complex(r.evalf(20)) for r in roots]
        assert numbers == pytest.approx(values, abs=1e-12), coefficients


@pytest.mark.parametrize(
    "make, change",
    [
        (list, lambda v: v.append(5)),
        (lambda: [1], lambda v: v.append(5)),
        (dict, lambda v: v.update(a=5)),
        (set, lambda v: v.add(5)),
        (lambda: s.zeros(1, 0), lambda v: v.row_del(0)),
        (lambda: s.zeros(1, 1), lambda v: v.__setitem__((0, 0), 5)),
    ],
    ids=["empty list", "list", "empty dict", "empty set", "empty matrix", "matrix"],
)
def test_mutable_objects_stay_one_or_two(make, change):
    a, b = make(), make()
    first, second, third = from_bytes(to_bytes(((a,), (b,), (a, None))))
    assert first[0] is third[0]
    assert first[0] is not second[0]
    before = repr(second[0])
    change(first[0])
    assert repr(third[0]) == repr(first[0]) != before
    assert repr(second[0]) == before


@pytest.mark.parametrize(
    "make", [set, frozenset, dict.fromkeys], ids=["set", "frozenset", "dict"]
)
def test_numbers_that_bela_tells_apart(make):
    for value in (
        make([1.0, s.Integer(1)]),
        make([s.Integer(0), -0.0]),
        make([1 + 0j, s.Integer(1), s.Rational(1, 2)]),
    ):
        again = from_bytes(to_bytes(value))
        assert again == value
        assert sorted(map(repr, again)) == sorted(map(repr, value))
    for value in (
        make([True, 1.5]),
        make([1, s.Rational(1, 2), 0.5]),
        make([s.true, s.Integer(1)]),
        make([s.Float(1), 1]),
    ):
        assert from_bytes(to_bytes(value)) == value


def with_checksum(data):
    return bytes(data) + zlib.crc32(data).to_bytes(4, "little")


def test_a_deep_finite_set():
    e = x
    for _ in range(4400):
        e = s.Tuple(e)
    # Made from another class, since `FiniteSet` takes long to make one.
    data = to_bytes(e)[:-4].replace(b"\x05Tuple\x01\x00", b"\x09FiniteSet\x01\x01")
    again = from_bytes(with_checksum(data))
    assert type(again) is s.FiniteSet
    assert again == {again.args[0]}


SPARSE = lambda e: s.ImmutableSparseMatrix([[e, 0], [0, e]])
AROUND = {
    "dense": lambda e: s.ImmutableMatrix([[e]]),
    "Tuple": s.Tuple,
    "function": lambda e: f(e, evaluate=False),
    "sin": lambda e: s.sin(e, evaluate=False),
    "Pow": lambda e: s.Pow(e, 3, evaluate=False),
    "Add": lambda e: s.Add(e, 1, evaluate=False),
    "Mul": lambda e: s.Mul(e, 2, evaluate=False),
    "Lambda": lambda e: s.Lambda(y, e),
}


@pytest.mark.parametrize("name", AROUND)
def test_sparse_matrices_below_much(name):
    """The Python object of each node here holds those of its arguments."""
    bottom, around = SPARSE(x), AROUND[name]
    if name not in ("dense", "Tuple", "Lambda"):
        bottom = s.Trace(bottom)
    data = to_bytes(deep(bottom, around, 20_000))
    again = from_bytes(data)
    assert to_bytes(again) == data


def test_sparse_matrices_inside_each_other():
    # Put together here, since making the matrices takes long.
    count = 20_000
    nodes = [b"\x04\x01x"] + [
        b"\x0c\x02\x01\x01\x01\x00" + uint(i) for i in range(count)
    ]
    parts = [
        to_bytes(x)[:19],
        b"\0",
        uint(count + 1),
        *nodes,
        b"\0",
        uint(count),
        b"\0",
    ]
    data = with_checksum(b"".join(parts))
    again = from_bytes(data)
    assert type(again) is s.ImmutableSparseMatrix
    assert to_bytes(again) == data


def uint(n):
    out = b""
    while n > 127:
        out, n = out + bytes([n & 127 | 128]), n >> 7
    return out + bytes([n])


@pytest.mark.parametrize("around", [s.Mul, s.Add])
def test_a_shared_sparse_matrix_is_not_asked_again_at_every_level(around):
    """This took twice as long for each level."""
    e = deep(s.Trace(SPARSE(x)), lambda e: around(e, e, evaluate=False), 200)
    data = to_bytes(e)
    del e
    assert to_bytes(from_bytes(data)) == data


def deep(e, around, levels):
    for _ in range(levels):
        e = around(e)
    return e


def test_a_subs_that_equals_its_own_point():
    # Subs(Subs(0*x*Subs(0, (y, n, x), (2, 1, z)), (n, z, x, y), (p, x, x, x)), (z, x), (x, x))
    # with p = Subs(0*x*y, (x, y), (x, x)), which made Bela panic.
    data = to_bytes(x)[:16] + bytes.fromhex(
        "00010403055475706c65010004537562730100034d756c010016010004017904016e040178400301"
        "020301020201020104017a40030506074103000408040178420300090a400402070301420300010a"
        "4002030140020a0a41030d0e0f4004100a0a0341030b0c114002070340020a0a4103121314001500"
    )
    again = from_bytes(with_checksum(data))
    assert again.args[0] == again.args[0].args[2][0]


def test_a_key_that_python_cannot_hash_is_a_bad_file():
    e = x
    for _ in range(3000):
        e = s.Tuple(e)
    # A tuple of one item, made into a set.
    data = bytearray(to_bytes((e,))[:-4])
    data[data.rindex(b"\x17\x01")] = 26
    with pytest.raises(ValueError, match="recursion"):
        from_bytes(with_checksum(data))


def test_files_made_by_hand_are_read():
    wrong = []
    for line in (STORED / "valid.txt").read_text().splitlines():
        name, file, text = line.split("\t")
        # `from_bytes` returns single values only.
        if text.startswith("named("):
            with pytest.raises(ValueError, match="named"):
                from_bytes(bytes.fromhex(file))
        elif describe(from_bytes(bytes.fromhex(file))) != text:
            wrong.append(name)
    assert wrong == []


def test_invalid_files_are_value_errors():
    for line in (STORED / "invalid.txt").read_text().splitlines():
        name, file, _ = line.split("\t")
        with pytest.raises(ValueError):
            from_bytes(bytes.fromhex(file))
            pytest.fail(name)


SCRIPT = """
import sys, pickle
sys.path.insert(0, {here!r})
from file_examples import EXAMPLES, describe
from sympy_bela import from_bytes, to_bytes
mode, path = sys.argv[1:]
if mode == "write":
    data = {{k: to_bytes(v) for k, v in EXAMPLES.items()}}
    pickle.dump(data, open(path, "wb"))
else:
    files = pickle.load(open(path, "rb"))
    # Read all before anything else is made.
    values = {{k: from_bytes(v) for k, v in files.items() if k != "dummies"}}
    first, second = map(from_bytes, files["dummies"])
    assert first + second[0] - second[0] == first and first - second[1] == 0
    wrong = [k for k, v in values.items() if describe(v) != describe(EXAMPLES[k])]
    wrong += [k for k, v in values.items() if to_bytes(EXAMPLES[k]) != files[k]]
    assert wrong == [], wrong
"""


def run(mode, path):
    script = SCRIPT.format(here=str(HERE))
    subprocess.run([sys.executable, "-c", script, mode, str(path)], check=True)


def test_values_come_back_in_another_process(tmp_path):
    path = tmp_path / "files"
    run("write", path)
    theirs = pickle.loads(path.read_bytes())
    # The same bytes in each process.
    assert [k for k, v in EXAMPLES.items() if to_bytes(v) != theirs[k]] == []
    d = s.Dummy("t")
    theirs["dummies"] = [to_bytes(d**2 + d), to_bytes([d, d**2 + d])]
    path.write_bytes(pickle.dumps(theirs))
    run("read", path)


def test_lists_and_matrices_keep_their_identity():
    inner, m = [x], s.Matrix([[x]])
    a, b, c, d, e = from_bytes(to_bytes([inner, inner, [x], m, m]))
    assert a is b and a is not c
    assert d is e and d is not m
    a.append(1)
    d[0, 0] = y
    assert inner == [x] and m[0, 0] == x


# What differentiation makes


@pytest.mark.parametrize(
    "e",
    [
        f(g(x)).diff(x),
        f(g(x)).diff(x, 2),
        f(g(x)).diff(x, 3),
        f(x, g(x)).diff(x),
        f(x, g(x)).diff(x, 2),
        f(x, g(x)).diff(x, 3),
        f(x**2 + y).diff(x),
        f(x**2 + y).diff(x, y),
        f(x**2 + y).diff(x, 2, y),
        f(x * y, g(h(x))).diff(x, 2, y),
        f(g(x, y), g(y, x)).diff(x, y, 2),
        f(s.sin(x) / x + s.sqrt(y)).diff(x, 3),
        f(s.exp(-x) * s.pi, x).diff(x, 2),
        f(s.zeta(3) * x, s.besselj(0, x)).diff(x, 2),
        s.besselj(n, g(x)).diff(x),
        s.besselj(n, g(x)).diff(x, n),
        s.besselj(g(x), x).diff(x),
        s.besselj(g(x), x**2 + 1).diff(x, 2),
        s.polygamma(g(x), x).diff(x),
        s.legendre(g(x), y).diff(x),
        s.zeta(x, y * x).diff(x),
        s.uppergamma(g(x), x).diff(x),
        s.lowergamma(x**2, x).diff(x),
        s.elliptic_pi(g(x), x).diff(x),
        s.hyper((f(x), 1), (g(x),), x).diff(x),
        s.hyper((1, 2), (3,), f(x)).diff(x, 2),
        s.hyper((f(x), n), (3,), g(x)).diff(x),
        s.meijerg(((f(x),), ()), ((0,), ()), y).diff(x),
        s.expint(g(x), x).diff(x),
        s.Integral(f(x, y), (y, 0, g(x))).diff(x),
        s.sin(f(g(x))).diff(x, 2),
    ],
)
def test_derivatives_come_back(e):
    assert describe(from_bytes(to_bytes(e))) == describe(e)


def test_a_subs_with_an_integral_in_it_is_refused_by_name():
    e = s.Subs(s.Integral(f(x, y), (y, 0, x)), x, 2)
    with pytest.raises(TypeError, match="a Subs with this in its body.*: Integral"):
        to_bytes(e)


@pytest.mark.parametrize(
    ("inner", "reason"),
    [
        (s.Integral(g(y), (y, 0, x)), "Integral"),
        (s.Piecewise((x, x > 0), (0, True)), "Piecewise with a constant piece"),
        (x * s.besselk(0, 1), "function of constants in it: besselk"),
        (x * s.zeta(17), "number in zeta"),
        (x**5000 + 1, "very large result"),
    ],
)
def test_a_derivative_that_is_refused_says_why(inner, reason):
    with pytest.raises(TypeError, match=reason):
        to_bytes(f(inner).diff(x))


# What can't be stored


class MySymbol(s.Symbol):
    pass


class MyFunction(s.Function):
    nargs = 1


class MyExpr(s.Expr):
    pass


class MyList(list):
    pass


class MyInt(int):
    pass


@pytest.mark.parametrize(
    "value",
    [
        MySymbol("x"),
        MySymbol("x") + 1,
        MyFunction(x),
        MyFunction,
        MyExpr(x),
        MyExpr(x) + 1,
        MyList([1]),
        MyInt(3),
        s.sin,
        s.Symbol,
        # A name of their own: str() has an address or a path, and every test process must find the same names.
        pytest.param(object(), id="object"),
        print,
        pytest.param(s, id="module"),
        b"abc",
        range(3),
        s.Dict({x: 1}),
        s.Poly(x**2 + s.sqrt(2), x, extension=True),
    ],
)
def test_what_a_file_cannot_hold_is_refused(value):
    for held in [value, [value], {"a": (1, value)}]:
        with pytest.raises(TypeError, match="^(cannot|a file cannot)"):
            to_bytes(held)


def test_a_message_says_where():
    with pytest.raises(TypeError, match=r'type object \(at \["a"\]\[1\]\)'):
        to_bytes({"a": [1, object()]})


def test_containers_inside_themselves():
    loop = []
    loop.append(loop)
    with pytest.raises(TypeError, match="contains itself"):
        to_bytes(loop)
    deep = []
    for _ in range(999):
        deep = [deep]
    again = from_bytes(to_bytes(deep))
    for _ in range(999):
        (again,) = again
    assert again == []
    with pytest.raises(ValueError, match="1000 containers|1,000 containers"):
        to_bytes([deep])


def test_a_deep_expression():
    e = x
    for _ in range(20_000):
        e = s.sin(e, evaluate=False)
    data = to_bytes(e)
    assert from_bytes(data) == e


# Files that are not good


@pytest.mark.parametrize("data", ["text", 3, None, [1]], ids=str)
def test_only_bytes_are_read(data):
    with pytest.raises(TypeError):
        from_bytes(data)


def test_a_damaged_file_is_a_value_error():
    data = to_bytes([x + y, f(x), s.Matrix([[x]])])
    for i in range(len(data)):
        with pytest.raises(ValueError):
            from_bytes(data[:i])
        with pytest.raises(ValueError):
            from_bytes(data[:i] + bytes([data[i] ^ 1]) + data[i + 1 :])
    with pytest.raises(ValueError):
        from_bytes(data + b"\0")
    with pytest.raises(ValueError):
        from_bytes(pickle.dumps(x))


def test_reading_runs_no_code_and_imports_nothing():
    # A name in the file is only ever looked up in the list of classes.
    data = to_bytes(s.Function("os.system")(s.Symbol("__import__('os')")))
    before = set(sys.modules)
    e = from_bytes(data)
    assert set(sys.modules) == before
    assert e.func.__name__ == "os.system" and e.args[0].name == "__import__('os')"


def test_copies_have_the_same_bytes():
    value = EXAMPLES["shared"]
    assert to_bytes(copy.deepcopy(value)) == to_bytes(value)
