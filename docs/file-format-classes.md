# The classes in files of `to_bytes`

Part of [the file format](file-format.md): 260 classes, each with revision 1, all
read since sympy-Bela 0.1.4 where no other release is given. A class row in a file has one of these names.

Conventions:

- The arguments of a class node are listed in order. `*` means any number of them, also none unless stated.
- **Enforced**, in files and by `to_bytes`: the number of arguments, and the kinds that are written with a class name
  (`Tuple` with its stated length and items, `TupleArg`, `Lambda`, `Str`, `Integer`, `Symbol`, `ExprCondPair`), `bool`
  (`BooleanTrue` or `BooleanFalse`), and **symbol** (kinds 4 to 7). They mean exactly that class. A few classes have more
  rules, [listed below](#rules-for-single-classes). A reader must enforce all of these.
- **Not enforced:** expr (also where no kind is given), logic, set, matrix, and any. They say what the argument is meant
  to be, and every class argument of the file format is valid there. Bela builds sums of matrix expressions (`Sum(A**x, (x, 0,
  3))`), `exp(A)`, and `sin(Interval(0, 1))`, held, without complaint, and what it can build, a file must hold.
- The meaning is that of SymPy 1.14 for the class of that name. It never changes: another meaning is another revision.
- The order mark in the class row is explained [there](file-format.md#file): it is 0 or 1 for `Add`, `Mul`, `Max`, `Min`, `And`, `Or`,
  `Xor`, `Equivalent`, `KroneckerDelta`, and `Derivative`, always 1 for `FiniteSet`, `Union`, `Intersection`, `Order`, `hyper`, and `meijerg`,
  and always 0 for all others.
- The names are file names. Bela may call the class something else: `adjoint` is called `Dagger` as soon as
  `sympy.physics.quantum` is imported, and is still written `adjoint`.

**What `.args` does not hold.** Every other attribute found on objects of these classes is derived, and is computed again:
cached results (hashes, sort keys, facts); the element set of `FiniteSet` and the iteration order of `And`'s argument
set; the internal domain and the key order of a matrix; recorded commutativity of `Add` and `Mul`; the `rep` of `Poly`,
which is built from the terms. The `str` subclass of a name is dropped.

**Left out on purpose**, although they belong to these areas: `Dict`, which keeps its insertion order in an attribute
of its Python class, where the engine does not see it; `LaplaceTransform` and the other transforms, because
`InverseLaplaceTransform(F, s, t, None)` holds a private `Dummy("None")` of its process, which is not that object in
another one; set ordinals, `SetExpr`, matrix factorizations, `PermutationMatrix`, and `MatrixPermute`, for a smaller
first group; `HyperRep` classes, which are internal.

### Rules for single classes

Also enforced:

| Class | Rule |
|---|---|
| `Integral`, `NonElementaryIntegral`, `Sum`, `Product`, `Derivative` | At least one variable |
| `Order` | It may have no variable: `Order(1)` |
| `Sum`, `Product` | Each index has a first and a last value |
| `Limit` | The direction is a `Symbol` of kind 4, without facts, named `+`, `-`, or `+-` |
| `Lambda` | No symbol occurs twice in the signature, at any depth (two nodes with equal symbols count as twice), and no `Tuple` with items either. The signature may be empty |
| `Subs` | The variables are all different, and there is one point for each |
| `ImageSet` | One set for each item of the signature of f, so at least one if f has arguments |
| `FunctionMatrix` | The signature of f has two items |
| `RootSum`, `ElementwiseApplyFunction` | The signature of f has one item |
| `KroneckerDelta` | The range, if there is one, is a `Tuple` of two items |
| `bell` | The third argument, if there is one, is a `Tuple`, of any length |
| `hyper` | Both lists are `TupleArg`s, of any length |
| `meijerg` | Both lists are `TupleArg`s of exactly two `TupleArg`s, each of any length |
| `ComplexRootOf` | The first argument is an `Add` of at least two terms. Each term is c, x, c·x, x**n, or c·x**n, where c is an `Integer`, n is an `Integer` of at least 2, and x is the same symbol everywhere. The products and powers are nodes `Mul` and `Pow` with two arguments. No two terms have the same exponent of x, and one has x. So there is no coefficient such as i, 1/2, π, or y. The polynomial is irreducible over the rational numbers†. The index is an `Integer` from 0, and below the highest exponent |
| `Inverse` | The second argument is the `Integer` −1 |
| `BlockMatrix` | The argument is an explicit matrix (kind 12, flavor 0 or 2). Its cells are not checked |
| `Piecewise`, `MatAdd`, `MatMul`, `HadamardProduct`, `KroneckerProduct` | At least one argument |

**Repeated roots** do not occur in a file, since an irreducible polynomial has none. If a program asks for a root of another
polynomial, Bela finds the irreducible factor that has the root, and the object holds that factor and the number of the root there. For
`x**4 + 2*x**2 + 1`, which is `(x**2 + 1)**2`, the numbers 0 and 1 give −i, which is `ComplexRootOf(x**2 + 1, 0)`, and 2 and 3 give i,
`ComplexRootOf(x**2 + 1, 1)`.

**Which root** a `ComplexRootOf` is: the real roots come first, in increasing order. Then come the other roots in pairs of conjugates, the one with the negative imaginary part first. The *pairs* have the order in which SymPy 1.14
numbers them, which comes from its way to isolate the roots. It is often, but not always, that of the real parts. Bela keeps
this numbering for this format forever. There is no short rule for it: another program may need Bela, SymPy, or a numeric check to
find out which non-real root is meant, and should otherwise keep the polynomial and the index, and not guess.
`crates/bela-serialization/tests/files/roots.txt` has examples: the coefficients, highest first, the index, the real
part, and the imaginary part, with tabs between them.

### Elementary functions (48)

`exp(x)`, `log(x) or log(x, b)`, `LambertW(x) or LambertW(x, k)`, `exp_polar(x)`, `sin(x)`, `cos(x)`, `tan(x)`, `cot(x)`, `sec(x)`, `csc(x)`, `sinc(x)`, `asin(x)`, `acos(x)`, `atan(x)`, `acot(x)`, `asec(x)`, `acsc(x)`, `atan2(y, x)`, `sinh(x)`, `cosh(x)`, `tanh(x)`, `coth(x)`, `sech(x)`, `csch(x)`, `asinh(x)`, `acosh(x)`, `atanh(x)`, `acoth(x)`, `asech(x)`, `acsch(x)`, `Abs(x)`, `sign(x)`, `re(x)`, `im(x)`, `arg(x)`, `conjugate(x)`, `transpose(x)`, `adjoint(x)`, `polar_lift(x)`, `periodic_argument(x, period)`, `principal_branch(x, period)`, `floor(x)`, `ceiling(x)`, `frac(x)`, `Mod(p, q)`, `Rem(p, q)`, `Max(*xs)`, `Min(*xs)`.

### Combinatorial and number theory functions (29)

`factorial(n)`, `factorial2(n)`, `subfactorial(n)`, `binomial(n, k)`, `RisingFactorial(x, k)`, `FallingFactorial(x, k)`, `fibonacci(n) or fibonacci(n, x)`, `lucas(n)`, `tribonacci(n) or tribonacci(n, x)`, `bernoulli(n) or bernoulli(n, x)`, `bell(n) or bell(n, x) or bell(n, k, xs: Tuple)`, `euler(n) or euler(n, x)`, `genocchi(n) or genocchi(n, x)`, `andre(n)`, `catalan(n)`, `harmonic(n) or harmonic(n, m)`, `partition(n)`, `motzkin(n)`, `totient(n)`, `reduced_totient(n)`, `mobius(n)`, `primenu(n)`, `primeomega(n)`, `primepi(n)`, `divisor_sigma(n) or divisor_sigma(n, k)`, `udivisor_sigma(n) or udivisor_sigma(n, k)`, `legendre_symbol(a, p)`, `jacobi_symbol(m, n)`, `kronecker_symbol(a, n)`.

### Special functions (80)

`gamma(x)`, `loggamma(x)`, `digamma(x)`, `trigamma(x)`, `polygamma(n, x)`, `multigamma(x, p)`, `lowergamma(a, x)`, `uppergamma(a, x)`, `beta(x) or beta(x, y)`, `betainc(a, b, x1, x2)`, `betainc_regularized(a, b, x1, x2)`, `erf(x)`, `erfc(x)`, `erfi(x)`, `erf2(x, y)`, `erfinv(x)`, `erfcinv(x)`, `erf2inv(x, y)`, `Ei(x)`, `expint(nu, x)`, `li(x)`, `Li(x)`, `Si(x)`, `Ci(x)`, `Shi(x)`, `Chi(x)`, `fresnels(x)`, `fresnelc(x)`, `zeta(s) or zeta(s, a)`, `dirichlet_eta(s) or dirichlet_eta(s, a)`, `riemann_xi(s)`, `polylog(s, x)`, `lerchphi(x, s, a)`, `stieltjes(n) or stieltjes(n, a)`, `besselj(nu, x)`, `bessely(nu, x)`, `besseli(nu, x)`, `besselk(nu, x)`, `hankel1(nu, x)`, `hankel2(nu, x)`, `jn(nu, x)`, `yn(nu, x)`, `hn1(nu, x)`, `hn2(nu, x)`, `airyai(x)`, `airybi(x)`, `airyaiprime(x)`, `airybiprime(x)`, `marcumq(m, a, b)`, `elliptic_k(m)`, `elliptic_f(x, m)`, `elliptic_e(m) or elliptic_e(x, m)`, `elliptic_pi(n, m) or elliptic_pi(n, x, m)`, `mathieus(a, q, x)`, `mathieuc(a, q, x)`, `mathieusprime(a, q, x)`, `mathieucprime(a, q, x)`, `legendre(n, x)`, `assoc_legendre(n, m, x)`, `hermite(n, x)`, `hermite_prob(n, x)`, `laguerre(n, x)`, `assoc_laguerre(n, a, x)`, `chebyshevt(n, x)`, `chebyshevu(n, x)`, `chebyshevt_root(n, k)`, `chebyshevu_root(n, k)`, `gegenbauer(n, a, x)`, `jacobi(n, a, b, x)`, `Ynm(n, m, theta, phi)`, `Znm(n, m, theta, phi)`, `DiracDelta(x) or DiracDelta(x, k)`, `Heaviside(x, h0)`, `SingularityFunction(x, a, n)`, `KroneckerDelta(i, j) or KroneckerDelta(i, j, range: Tuple(first, last))`, `LeviCivita(*indices)`, `hyper(ap: TupleArg, bq: TupleArg, x)`, `meijerg(as: TupleArg(TupleArg, TupleArg), bs: TupleArg(TupleArg, TupleArg), x)`, `appellf1(a, b1, b2, c, x, y)`, `owens_t(h, a)` (from 0.1.9).

### Constants (no arguments) (13)

| Name | Arguments |
|---|---|
| `Pi`, `Exp1`, `ImaginaryUnit`, `EulerGamma`, `Catalan`, `GoldenRatio`, `TribonacciConstant` | π, e, i, and the named constants |
| `Infinity`, `NegativeInfinity`, `ComplexInfinity`, `NaN` | `oo`, `-oo`, `zoo`, `nan` |
| `BooleanTrue`, `BooleanFalse` | SymPy's `true`, `false`; written `bool` below |

### Arithmetic and calculus (19)

| Name | Arguments |
|---|---|
| `Add` | *terms: expr, at least 2 |
| `Mul` | *factors: expr, at least 2 |
| `Pow` | base: expr, exponent: expr |
| `UnevaluatedExpr` | value: expr |
| `Derivative` | e: expr, then per variable, in the order of differentiation, Tuple(variable: expr, count: expr) |
| `Subs` | e: expr, variables: Tuple of one or more different symbols, points: Tuple of as many expr. [What `e` may hold](file-format.md#what-a-subs-may-hold) |
| `Integral` | integrand: expr, then per variable, innermost first, Tuple(x), Tuple(x, upper), or Tuple(x, lower, upper) |
| `NonElementaryIntegral` | as `Integral`, known to have no elementary antiderivative |
| `Sum` | term: expr, then per index, innermost first, Tuple(i, first, last) |
| `Product` | as `Sum` |
| `Limit` | e: expr, x: expr, x0: expr, direction: Symbol `+`, `-`, or `+-` |
| `Order` | e: expr, then per variable Tuple(x: symbol, point: expr) |
| `Lambda` | signature: Tuple of symbols and nested Tuples of them, body: any |
| `IdentityFunction` | none; the function x -> x |
| `Piecewise` | *pieces: ExprCondPair; the first piece whose condition is true holds |
| `ExprCondPair` | value: expr, condition: logic |
| `AccumulationBounds` | min: expr, max: expr |
| `ComplexRootOf` | polynomial: expr in one symbol, index: Integer from 0. [Which root](#rules-for-single-classes) |
| `RootSum` | polynomial: expr, f: Lambda, x: symbol. The sum of f over the roots of the polynomial in x |

### Containers (2)

| Name | Arguments |
|---|---|
| `Tuple` | *items: any |
| `TupleArg` | *items: expr or TupleArg; the parameter lists of `hyper` and `meijerg` |

### Logic (17)

| Name | Arguments |
|---|---|
| `Equality`, `Unequality`, `StrictLessThan`, `LessThan`, `StrictGreaterThan`, `GreaterThan` | left: any, right: any. `Eq`, `Ne`, `<`, `<=`, `>`, `>=` |
| `And`, `Or`, `Xor`, `Nand`, `Nor`, `Xnor`, `Equivalent` | *args: logic |
| `Not` | arg: logic |
| `Implies` | p: logic, q: logic |
| `ITE` | condition: logic, then: logic, else: logic |
| `Contains` | x: any, s: set |

### Sets (22)

| Name | Arguments |
|---|---|
| `EmptySet`, `UniversalSet`, `Naturals`, `Naturals0`, `Integers`, `Rationals`, `Reals`, `Complexes` | none |
| `Interval` | start: expr, end: expr, left_open: bool, right_open: bool |
| `FiniteSet` | *elements: any |
| `Union`, `Intersection`, `ProductSet`, `DisjointUnion` | *sets: set |
| `Complement`, `SymmetricDifference` | a: set, b: set |
| `Range` | start: expr, stop: expr, step: expr; stop is not included |
| `ImageSet` | f: Lambda, *sets: set, one per argument of f |
| `ConditionSet` | x: symbol or Tuple, condition: logic, base: set |
| `PowerSet` | s: set |
| `CartesianComplexRegion` | s: set of pairs (x, y), for x + iy |
| `PolarComplexRegion` | s: set of pairs (r, θ) |

### Matrix expressions (30)

| Name | Arguments |
|---|---|
| `MatrixSymbol` | name: Str or symbol, rows: expr, columns: expr |
| `MatrixElement` | m: matrix, i: expr, j: expr; from 0 |
| `MatAdd`, `MatMul`, `HadamardProduct`, `KroneckerProduct` | *args: matrix (`MatMul` also expr) |
| `MatPow` | base: matrix, exponent: expr |
| `Inverse` | m: matrix, exponent: Integer -1 |
| `Transpose`, `Adjoint`, `Trace`, `Determinant`, `Permanent` | m: matrix |
| `HadamardPower` | base: matrix or expr, exponent: matrix or expr |
| `Identity` | n: expr |
| `ZeroMatrix`, `OneMatrix` | rows: expr, columns: expr |
| `GenericIdentity`, `GenericZeroMatrix` | none |
| `MatrixUnit` | rows: expr, columns: expr, i: expr, j: expr |
| `BlockMatrix` | blocks: immutable matrix of matrices |
| `BlockDiagMatrix` | *blocks: matrix |
| `DiagMatrix`, `DiagonalMatrix`, `DiagonalOf` | m: matrix |
| `DotProduct` | a: matrix, b: matrix |
| `FunctionMatrix` | rows: expr, columns: expr, f: Lambda of (i, j) |
| `ElementwiseApplyFunction` | f: Lambda, m: matrix |
| `MatrixSlice` | m: matrix, rows: Tuple(start, stop, step), columns: the same |
| `MatrixSet` | rows: expr, columns: expr, entries: set |
