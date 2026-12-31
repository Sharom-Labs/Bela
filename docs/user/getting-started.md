# Getting started with bela

bela is an alpha symbolic mathematics library with a Python API modeled on
SymPy 1.14. Install the release with `python -m pip install sympy-bela`, or
follow the [source setup guide](../contributing/setup.md) to build it.

Use `import sympy_bela.sympy as sympy` in your own module. It gives that module a familiar
name without replacing the real SymPy in other modules. Don't pass objects
between the two libraries as if they were interchangeable.

For an existing application, [import `sympy_bela.auto` first](../../README.md#opt-in-sympy-imports)
to make later `sympy` imports use bela throughout the process.

Each example is standalone. For a short tour of the import options, see the
[quick start](../guide/getting-started.md).

## 1. Factor a polynomial

Use a symbolic variable rather than a floating-point approximation.

```python
import sympy_bela.sympy as sympy

x = sympy.Symbol("x")
print(sympy.factor(x**2 - 1))
```

```text
(x - 1)*(x + 1)
```

## 2. Differentiate an expression

```python
import sympy_bela.sympy as sympy

x = sympy.Symbol("x")
print(sympy.diff(sympy.sin(x**2), x))
```

```text
2*x*cos(x**2)
```

## 3. Check an antiderivative by differentiating

Indefinite integration returns one antiderivative, without adding an arbitrary
constant. For this polynomial the residual simplifies exactly to zero.

```python
import sympy_bela.sympy as sympy

x = sympy.Symbol("x")
f = 3*x**2 + 2
primitive = sympy.integrate(f, x)
print(primitive)
print(sympy.simplify(sympy.diff(primitive, x) - f))
```

```text
x**3 + 2*x
0
```

## Integrate several expressions

Use `integrate_many` when the entries are independent. It returns a list in
input order. An integral that bela cannot evaluate stays unevaluated.

```python
from sympy_bela import integrate_many, set_num_threads
from sympy_bela.sympy import cos, symbols

x, y = symbols("x y")
with set_num_threads(2):
    primitives = integrate_many([x, cos(x)], x)  # [x**2/2, sin(x)]
    mixed = integrate_many([(x, x), (y, (y, 0, 1))])  # [x**2/2, 1/2]
```

Pass any iterable of entries, such as a list, tuple, or generator. Positional arguments after the
collection are shared. To give each entry its own arguments, put those
arguments in tuples and omit the shared positional arguments. Keyword options
apply to every call. `integrate` still takes one expression. A string like
`"x**2"` can be one entry, but it cannot be the whole collection.

Bela uses one thread by default. Set `BELA_THREADS=2` before starting Python,
call `set_num_threads(2)`, or use the `with` block above to change the number
only for the current thread and block. Small batches and batches that need
Python callbacks run on the calling thread. Generators are evaluated one
entry at a time so their code runs in the same order as in a loop.

## 4. Solve a linear system exactly

Use `Rational` for an exact fraction; `1/3` on its own is already a Python
float by the time bela receives it.

```python
import sympy_bela.sympy as sympy

rhs = sympy.Matrix([1, sympy.Rational(1, 3)])
print(sympy.Matrix([[1, 1], [1, -1]]).LUsolve(rhs))
```

```text
Matrix([[2/3], [1/3]])
```

## Solve several independent problems

Use `solve_many` for independent calls to `solve`. An entry can be one
expression or a list of equations that belong to the same system.

```python
from sympy_bela import set_num_threads, solve_many
from sympy_bela.sympy import symbols

x, y = symbols("x y")
system = [x + y - 3, x - y - 1]
with set_num_threads(2):
    solutions = solve_many([system, x**2 - 4], [x, y], dict=True)
    different_symbols = solve_many([(system, [x, y]), (x**2 - 4, x)])
```

The outer collection can be any iterable of entries. A tuple entry gives
the arguments for one `solve` call, so do not combine tuple entries with shared
positional arguments. Keyword options, including `bela=`, apply to every call.
Each result keeps its usual type, and the outer result is a list in input
order. A string can be one entry, but not the whole collection. The ordinary
`solve` function is unchanged. See [batch integration and solving](independent-calls.md)
for failure and threading behavior.

Next: [differences from SymPy](differences-from-sympy.md).
