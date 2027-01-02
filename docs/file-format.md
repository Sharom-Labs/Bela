# The file format of `to_bytes`

`sympy_bela.to_bytes` writes this format, and `sympy_bela.from_bytes` reads it.
[Saving expressions](user/saving.md) says how to use them. This page is for
people who want to read or write such files with another program, and for
changes to sympy-Bela itself.

## What stays the same

- Every Bela reads every file that an earlier release wrote. The exception is a
  class that Bela itself has removed: the error names it. Bela also protects its
  own hash table from files that were [made to fill it](#limits). No expression that
  a program makes for its own purpose comes near that.
- Nothing is evaluated on reading. (For a `Subs`, Bela computes a key to find
  [equal ones](#what-a-subs-may-hold); the node itself stays as it is.)
- Reading never runs code from a file, never imports a module that a file names,
  and never recurses into the file. A bad file is an error.
- Values with [the same content](#layout) give the same bytes on every machine with the same release.
  A later release may write other bytes for them. Equal is not enough: equal `Subs` can have different
  variables. Nor is computing something again: Bela can find another form of the same answer in another
  process, and its new dummies have other numbers. The exception is a sum, a product,
  or another [sorted class](#file) that holds undefined functions with the same name
  and different assumptions: their order is that in which the program made them.

## Writing your own reader

This page and the [list of classes](file-format-classes.md) are all that you need; no part of Bela's code is.
A reader without a computer algebra system can stop at the node table: it is the
whole value. In order:

1. Check the magic, then the checksum, the tag, and the version, as
   [the fixed parts](#the-fixed-parts) say.
2. Read the class table, the nodes, the values, and the extras. For a kind, a
   class name, a revision, a domain, or a fact that you don't know, stop, and
   name it with the release in `needs`.
3. Check that nothing is left, the rules for what a `ref` may point to, and the
   arguments that the list of classes calls enforced.
4. Make each node into an object of yours, in the order of the file. Don't
   evaluate: `sin(0)` in a file is the held `sin(0)`, and `2**3` is a power.

A file can come from somebody who wants to do harm:

- Compare each count with the bytes that are left before you reserve memory: every
  item takes at least one byte. Only the rows, the columns, and the cells of a
  sparse matrix, and the exponents of a polynomial can be large in a small file.
- Don't recurse, neither when you read nor in what you do with the result, nor when you free it. A few
  kilobytes can hold an expression thousands of levels deep, also through the `exclude` list of a `Wild`.
- A node can be shared: 60 tuples can stand for 2^60 when they are written out.
  Compute hashes, depths, sizes, and whether something is hashable once for each
  node, and not for each place where it occurs. Before you print, count.
- The exponent of a `Float` can have 65,536 bits. Don't turn such a number into an
  integer or a fraction without a look at its size.

### Example files

In `crates/bela-serialization/tests/files/`, with one file in each line, and tabs
between its parts:

- `releases/` has a list for each release that writes anything differently from the one before: a name, the file
  in hexadecimal, and the value written out. Every later Bela reads all of them. (0.1.5 to 0.1.8
  write what 0.1.4 does, and 0.1.9 adds only `owens_t`.) These texts were written from the values before they were stored, not from the files.
- `valid.txt` has the same three parts, for files that Bela itself would write in another way or not at all: named
  values, extras, and other orders.
- `roots.txt` says which root of a polynomial [each number means](file-format-classes.md#rules-for-single-classes).
- `invalid.txt` has files to be refused: a name, the file, and the reason. It starts with `invalid:` for a broken
  rule, with `limit:` for what only goes beyond a number in the table of [limits](#limits), and with `later:` for what a later
  release may add. A `Subs` or a generator that Bela refuses because of its [estimate](#what-a-subs-may-hold) is `later:` too.

The text of a value has this form, with `, ` between the items of every list:

| Value | Text |
|---|---|
| a class node | `Name(argument, ...)`, with the arguments in the order of the file; for order 1, in Bela's standard order. So the text of a sum with order 1 whose file has another order can't be made without Bela: compare the terms without their order. `valid.txt` has such files, and their names say so |
| `Integer`, `Rational`, `Float` | `Integer(5)`, `Rational(-22, 7)`, `Float(3*2^-1, precision=53)` with the m and e of the file |
| `Symbol`, `Dummy`, `Wild` | `Symbol("x", real=True, "of mine"=False)`: the name, then the facts in the order of the file, those of the user's own with quotes. `Dummy("t", 5, integer=True)`: the index follows the name. `Wild("w", integer=True, exclude=[Integer(1)])`: the list is always there |
| functions | `Function("f", real=True, nargs=[1, 3])`, or `nargs=any`, and `Function(...)(argument, ...)` when applied. `WildFunction("F", nargs=any)` |
| `Str`, Python `str` | `Str("a")`, `"a"` |
| matrices | `ImmutableDenseMatrix(rows, columns, [cells])` with all cells row by row, `MutableDenseMatrix`, `ImmutableSparseMatrix`, `MutableSparseMatrix` |
| `Poly`, `PurePoly` | `Poly([generators], domain, {[2, 0]: coefficient, ...})`: the terms in the order of the file; `{}` for zero |
| domains | `ZZ`, `QQ`, `ZZ_I`, `QQ_I`, `RR(53)`, `CC(53)`, `GF(5, symmetric=True)`, `ring(ground, order, [generators])`, `field(ground, order, [generators])` |
| coefficients | `ZZ` and `GF`: `7`, the number in the file. `QQ`: `1/3`, `2/1`. `RR`: `3*2^-1`. `ZZ_I`, `QQ_I`, `CC`: `(real, imaginary)`. A ring: its terms, `{[1, 0]: 3}`. A field: `{...}/{...}` |
| Python numbers and names | `None`, `True`, `False`, `5`; `float(3ff8000000000000)` and `complex(..., ...)` with the 64 bits of each double, highest first, in hexadecimal |
| containers | `tuple(...)`, `list(...)`, `dict(key: value, ...)`; `set(...)` and `frozenset(...)` with their elements sorted by their text, character by character |
| named values | `named("a": value, "b": value)` |

In a string, `"` and `\` have a `\` before them, and every character outside of
space to `~` is `\u{3b1}` with its number in hexadecimal. A list, dict, set, or
mutable matrix that occurs again is `#1=...` the first time and `#1` after that,
numbered in the order of their first places in the text. (No set in the examples
holds one.)

## Layout

This page and the [list of classes](file-format-classes.md) are the specification. **Whatever they do not allow is invalid,** and a reader must
refuse it. A few rules are marked † because checking them can be too expensive, or needs Bela: breaking them is just
as invalid, but a reader may fail to notice.

**"The same content"** below means: the same kind and the same data, and `ref`s to nodes with the same content. In detail:

- Floats are compared by their bits. So `1`, `True`, `1.0`, and `Integer(1)` differ, and so do two symbols with other given
  facts, or with the same facts in another order.
- A class node: the same name, revision, order mark, and arguments, in the same order. For order 1, the arguments are taken
  in the reader's standard order. Without knowing that order, compare them in the order of the file.†
- A set or frozenset: the same elements, in any order. A dict: the same items, in the same order.
- A list, dict, set, or mutable matrix has the same content only as itself, that is, as the same node. This also holds
  inside others: `([],)` and `([],)` with two different lists are two tuples with different content. (Only Python's
  `tuple` and containers that can change hold such objects. No expression does.)

**"All different"** means that no two have the same content, whether they are one node or two. Bela also refuses two equal
symbols with different given facts there (`x` and `Symbol("x", commutative=True)`).†

### The fixed parts

These hold for every version of the format, now and later:

- a file starts with the magic, the tag, the version, and `needs`, as in the table below;
- its last 4 bytes are the checksum of everything before them, computed as below.

A reader checks in this order: the magic (if it is wrong, this is not a Bela file); the checksum (if it is wrong, the file
is damaged); the tag (another one is another kind of Bela file); the version (0 is invalid; for a later one, name the
release in `needs`, and stop, since nothing else about its layout is known). So damage is never reported as a later
version.

### Primitives
| Name | Encoding |
|---|---|
| `uint` | LEB128: seven bits per byte, low bits first, high bit = more follows. Below 2^64, in the shortest form |
| `integer` | `uint` h = 2·n + s, then n bytes of magnitude, least significant first. s = 1 for negative. The last byte is not 0. Zero is `00`; h = 1 is invalid. Any size |
| `string` | `uint` length in bytes, then UTF-8 (no surrogates). No normalization; NUL and the empty string are allowed unless stated |
| `flag` | `uint` 0 or 1 |
| `ref` | `uint`: the number of an *earlier* node in the node table |

There is no other number encoding, except the 8-byte IEEE double (little-endian) of a Python `float` or `complex`. All
its bits are kept, including -0.0 and NaN payloads. "Counted X" means a `uint` count, then that many X.

### File
| Part | Content |
|---|---|
| magic | 8 bytes `89 42 45 4C 41 0D 0A 1A` (`\x89BELA\r\n\x1a`): catches text-mode transfers, as in PNG |
| tag | 4 bytes `EXPR` |
| version | 4 bytes, unsigned, little-endian: 1 |
| needs | 3 `uint`: the oldest Bela release that can read this file, such as 0, 1, 4. For error messages only: a reader neither checks it nor refuses because of it |
| class table | counted class rows: `string` name, `uint` revision, `flag` order |
| node table | counted nodes, at least one, children before parents, numbered from 0 |
| values | `uint` 0, then the number of a node: a single value. Or `uint` 1, then counted pairs of a `string` name and the number of a node: named values, at least one, names not empty and all different |
| extras | counted extras (0 in version 1): `string` name (not empty, all different), `flag` must-understand, `uint` length, that many bytes |
| checksum | 4 bytes, little-endian: CRC-32 of everything before it, as in zlib and PNG: reflected polynomial `EDB88320`, start value and final XOR `FFFFFFFF` |

A writer of version 1 writes no extras. A reader skips an extra that it does not know, whatever its bytes are, but refuses
the file if that extra is must-understand. No extra is known yet.

Every node is used by a later node or a value, and every class row by a node. What an extra says about a node doesn't count. No two class rows are
alike.

**Class rows.** Name and revision are in the list of classes. *Revision* counts, from 1, the changes to the argument list of
the class or to the *meaning* of an argument. *Order* is about classes whose
arguments Bela sorts:

| Class | Order |
|---|---|
| `Add`, `Mul`, `Max`, `Min`, `And`, `Or`, `Xor`, `Equivalent`, `KroneckerDelta` (the two indices), `Derivative` (the variables) | 1 if the arguments are in Bela's standard order, as in every evaluated sum, and 0 if they are not, or if Bela doesn't check it |
| `FiniteSet`, `Union`, `Intersection`, `Order` (the variables), `hyper` (within each list), `meijerg` (within each of the four lists) | 1 always: Bela sorts them in held objects too. 0 is invalid |
| every other class | 0 always, since the order has a meaning or Bela never changes it. 1 is invalid |

(`MatAdd` and `MatMul` are in the last row, although their Python classes derive from `Add` and `Mul`.) So `x + y` and
`Add(y, x, evaluate=False)` use two rows named `Add`. The mark is needed because in Bela two objects with their arguments
in another order are not equal. If a later release changes the standard order, it sorts the arguments with order 1
again, and an old file still equals what the program makes then.

- Order 1 says: "this is the sum, product, or set of these arguments, in the reader's own standard order", whatever order
  the file has.
- Order 0 says: "in exactly this order".

The order of noncommutative factors among themselves always has a meaning, and no reader changes it.

Bela's standard order is not described here, and no other program needs it to give a file the right meaning. A reader may
keep the order of the file, for both marks: Bela writes arguments with order 1 in its standard order. A writer uses 1 for
the usual sum, product, or set, in any order, and 0 for one that is held in a special order. The mark can never be false in
a way that changes the mathematical value.

**What Bela 0.1.4 does with order 1.** It sorts the arguments of `Add` and `Mul` always. It sorts those of the other classes in
the first row of the table if they are small: at most 1,024 nodes when they are written out, and no `Subs`, or, for a
`Derivative`, a variable that is neither a symbol nor an applied undefined function. For the rest, and for the classes in the second row,
it keeps the order of the file, since sorting could take very long. For files from Bela 0.1.4 that is the standard order. For
a file from another program it may be another one: then the object that Bela reads has the right meaning, but `==` says that it
differs from the one that Bela makes. The same limits decide when Bela writes 0 because it doesn't check. A later release may
sort more.

**What commutes.** A symbol or an undefined function is noncommutative if the fact *commutative* is given as false.
Without that fact it is commutative; the same fact given as true changes nothing about that, but is kept. (Such a symbol
equals the one without the fact, and its content differs.) Matrix expressions are noncommutative.
`KroneckerDelta`, `Trace`, `Determinant`, `Permanent`, `MatrixElement`, and `DotProduct` are commutative scalars,
whatever they hold. Everything else is noncommutative if one of its arguments is, and an applied undefined
function also if the function is. A reader that cannot tell keeps the order of all factors.

### Nodes
Each node starts with a `uint` kind. Kinds from 64 up are applications of class row (kind − 64): counted `ref`s, the
arguments as the list of classes describes them. Kinds below 64 have their own layout. The objects are those of SymPy with these names:

| Kind | Object | After the kind |
|---|---|---|
| 1 | `Integer` | `integer` |
| 2 | `Rational` | `integer` numerator, not 0, `integer` denominator ≥ 2, no common factor† (other than 1) |
| 3 | `Float` | `uint` precision in bits (at least 1), then a binary number (below) |
| 4 | `Symbol`, no assumptions | `string` name |
| 5 | `Symbol` | `string` name, facts (at least one) |
| 6 | `Dummy` | `string` name, `integer` `dummy_index` (may be negative), facts (any number, also none) |
| 7 | `Wild` | `string` name, facts, counted `ref`s to class arguments (`exclude`: the order counts, repeats are allowed) |
| 8 | undefined function `f` | `string` name, facts, nargs |
| 9 | `f(x, ...)` | counted `ref`s: first the function, a node of kind 8, then the arguments. The count includes the function. If the function has nargs, the number of arguments is one of them |
| 10 | `Str` | `string` |
| 11 | `WildFunction` | `string` name, nargs |
| 12 | explicit matrix | `uint` flavor (0 immutable dense, 1 mutable dense, 2 immutable sparse, 3 mutable sparse), `uint` rows, `uint` columns, entries |
| 13 | `Poly` | `flag` 1 for `PurePoly`, counted `ref`s to the generators (1 to 1,000, all different, and none of them a generator of the domain or of one inside it), `ref` to a domain, terms |
| 14 | polynomial domain | below |
| 16, 17, 18 | Python `None`, `False`, `True` | |
| 19 | Python `int` | `integer` |
| 20, 21 | Python `float`, `complex` | one double; two doubles, real part first |
| 22 | Python `str` | `string` |
| 23, 24 | `tuple`, `list` | counted `ref`s |
| 25 | `dict` | `uint` count, then for each item the `ref`s of its key and its value, in the dict's order |
| 26, 27 | `set`, `frozenset` | counted `ref`s, in any order |

All other kinds are free for later. A reader refuses them, as it does everything that it doesn't know.

**What a `ref` may point to.**

- *Class arguments* are kinds 1 to 7, 9 to 11, 12 with flavor 0 or 2, 13, and classes (64 and up). Where the list of
  classes enforces a number or a narrower kind, that counts. Arguments of kind 9 and of classes, matrix entries, generators,
  and expression coefficients are class arguments.
- Kind 14 is used only by kinds 13 and 14, and is never a value.
- Items of Python containers, and values, are anything but kind 14.
- The key of a dict and the element of a set must be hashable: not a list, dict, set, or mutable matrix, nor a tuple
  or frozenset that holds one, at any depth.
- No two keys of a dict, and no two elements of a set, are equal, in the sense of the next paragraph.† A reader has to
  notice the same node, equal strings, equal whole numbers among kinds 17 to 21, and an `Integer` with the value of a kind
  17, 18, or 19.
- At most one key or element is a NaN: a `float` NaN, or a `complex` with one. Python can hold several, and nothing
  tells them apart.
- *Equal keys* are defined by the kinds, and don't depend on a release of Bela or SymPy:
    - Two keys with the same content are equal, and so are two expressions that differ only in the order of given facts, or in given
      facts from which the same ones follow.
    - Python numbers (kinds 17 to 21) are equal if their values are: `1`, `True`, `1.0`, and `1+0j`.
    - An `Integer` equals the Python `int` and `bool` of the same value, and *not* the `float` or `complex`. So `{1.0, Integer(1)}`
      and `{0.0, Integer(0)}` are sets of two elements, and `{1, Integer(1)}` is not.
    - A `Float` of precision 53 equals the Python `float` of the same value, and no `Integer`, `Rational`, `int`, or `bool`.
    - `Infinity` and `NegativeInfinity` equal the `float`s inf and -inf. `BooleanTrue` and `BooleanFalse` equal `True` and `False`.
    - A `complex` equals the expression that it becomes in Bela, such as `1.5*I`.
    - Two tuples are equal if their items are, one by one, and so are a tuple and a `Tuple`. Two frozensets are equal if each element
      of one equals one of the other.
    - Everything else is different.
- A container never holds itself, at any depth: a `ref` points to an earlier node. Python can make such a list; it cannot
  be stored.

**When two dummies are the same.** If their names, their indices, and their given facts are all the same, the facts in any order: in one file, in
two files, and between a file and the running program. So a dummy that is read is the one that was written, also if it is
still in use. Each Bela process starts to number its dummies at a random place. That two dummies of different
processes meet is therefore unlikely, and not impossible.

**The parts in the table:**

- **facts**: a counted list. Each is a `uint` 2·c + v, where v is 1 for true. c is the position
  (from 0) in this list: algebraic, antihermitian, commutative, complex,
  composite, even, extended_negative, extended_nonnegative, extended_nonpositive, extended_nonzero, extended_positive,
  extended_real, finite, hermitian, imaginary, infinite, integer, irrational, negative, noninteger, nonnegative,
  nonpositive, nonzero, odd, polar, positive, prime, rational, real, transcendental, zero. Kinds 5 and 6 may also have
  facts of the user's own (`below_fermi=True`): c = 63, and then the `string` name, which is
  none of these 31 names. No fact occurs twice, with whatever values.
    - *Order.* Listed facts come first, in the order in which they were given, then the user's own, in theirs. A
      reader keeps this order. How the two kinds were mixed is not stored. The order has no other meaning, but it is part
      of the content.
    - Only *given* facts are stored; deduced ones are found again. Facts that contradict each other are invalid.†
    - *Later facts* get the numbers 31 to 62 and 64 up; 63 never stands for a listed fact. The names that c = 63 excludes
      stay these 31. So a name has one encoding in each release: by its number if it is listed, and by c = 63 otherwise.
    - *A fact with c = 63 stays the user's own for good.* If a later release adds a fact of the same name to its list, it reads an
      old file as before: the symbol has the user's fact, and Bela deduces nothing from it and never calls it contradictory.
- **nargs**: `uint` 0 for any number of arguments. Otherwise the count of allowed numbers plus 1, then those numbers
  as `uint`, strictly increasing, and below 2^64. (So 1 is invalid.)
- **binary number**: `integer` m, `integer` e, for the value m·2^e. m is odd and has at most *precision* bits. Zero is
  m = e = 0.
- **matrix entries**: dense: rows × columns `ref`s, row by row. Sparse: a `uint` count, then for each stored entry,
  row by row, a `uint` gap and a `ref`. The gap is the number of cells between the previous stored entry and this one,
  for the first entry the number of cells before it. Cells not stored are `Integer(0)`, and a stored entry is never
  `Integer(0)` (it may be a `Float` zero).
- **domain**: a `uint` d, then

| d | Domain | After d | A coefficient is |
|---|---|---|---|
| 0, 1 | ZZ, QQ | | `integer`; `integer` numerator and `integer` denominator ≥ 1, no common factor†; zero is 0/1 |
| 2, 3 | ZZ_I, QQ_I | | two of the coefficients of ZZ or QQ: real part, imaginary part |
| 4, 5 | | reserved for EX and EXRAW | A reader of version 1 refuses them, as it does all numbers from 11 |
| 6, 7 | RR, CC | `uint` precision, at least 1 | a binary number of that precision; two of them, real part first |
| 8 | GF | `integer` modulus ≥ 2, `flag` symmetric | `integer` r from 0 to modulus − 1, also when symmetric |
| 9 | polynomial ring | `ref` to the ground domain, `string` order (`lex`, `grlex`, or `grevlex`, [below](#monomial-orders)), counted `ref`s to the generators (at least one, all different, and none of them a generator of the ground domain or of one inside it) | terms, over the ground domain and these generators |
| 10 | fraction field | as for 9; the ground domain is ZZ, QQ, ZZ_I, or QQ_I | two times terms: numerator, denominator. The denominator is not zero, and the fraction is reduced (below)† |

<a id="monomial-orders"></a>**Monomial orders.** They compare two terms by their exponents (a1, a2, ...) and (b1, b2, ...), in the order of the generators:

- `lex`: the first exponent that differs decides; the term with the larger one is higher.
- `grlex`: the term with the larger sum of exponents is higher; if the sums are equal, `lex` decides.
- `grevlex`: the term with the larger sum of exponents is higher; if the sums are equal, the *last* exponent that differs
  decides, and the term with the *smaller* one is higher.

The terms in a file are always in the order of `lex`. The order of a ring or field says how its elements are shown, and which
coefficient is the leading one.

**GF.** The flag says how a residue is shown, and what it becomes as an `Integer`: r if the flag is 0. If it is 1, r when
2·r ≤ modulus, and r − modulus otherwise. So 2 modulo 4 is 2, 3 modulo 4 is −1, and 1 modulo 2 is 1.

**Reduced** means for a fraction of numbers that numerator and denominator have no common factor other than ±1, and
that the denominator is positive. For an element of a fraction field: numerator and denominator have no common
polynomial factor but constants; and, with the *leading coefficient* being that of the
highest term in the order of the field,
  - over ZZ and QQ: all coefficients of both are whole numbers without a common factor other than ±1, and the leading
    coefficient of the denominator is positive;
  - over ZZ_I and QQ_I: the same with Gaussian integers, whose units are ±1 and ±i. The leading coefficient a + bi of
    the denominator has a > 0 and b ≥ 0.

A fraction that is not reduced has a clear value, and a reader may accept it, but it does not equal the reduced one
in Bela. **Fraction fields over other domains** are not in version 1, since it is not settled there which fraction is the
reduced one. A ring over a fraction field is allowed.

Algebraic fields are not in version 1 of this table. Nor are rings and
fields over RR or CC, at any depth: their elements remember the order in which their terms were made, which Python
does not show, and later sums round by it.
- **terms**: a `uint` count, then for each term one `uint` exponent per generator and a coefficient. In strictly
  decreasing lexicographic order of the exponents, whatever the order of the ring. No coefficient is zero (0, 0/1,
  both parts zero, no terms, or a numerator without terms). The zero polynomial has no terms.
  Exponents are `uint`, so one of 2^64 or more cannot be stored.

### Worked example
`x**2 + Rational(1, 2)` with `x = Symbol("x", real=True)`: 61 bytes. Its `.args` are
`(1/2, x**2)`.

```
89 42 45 4C 41 0D 0A 1A   magic
45 58 50 52               tag EXPR
01 00 00 00               version 1
00 01 04                  needs Bela 0.1.4
02                        2 class rows:
03 50 6F 77 01 00           "Pow", revision 1, order 0
03 41 64 64 01 01           "Add", revision 1, order 1 (standard)
05                        5 nodes:
02 02 01 02 02              0: Rational, numerator 1, denominator 2
05 01 78 01 39              1: Symbol "x", 1 fact: 57 = 2*28 + 1, real is true
01 02 02                    2: Integer 2
40 02 01 02                 3: class 0 (Pow), 2 arguments: nodes 1 and 2
41 02 00 03                 4: class 1 (Add), 2 arguments: nodes 0 and 3
00 04                     a single value: node 4
00                        no extras
5B A9 15 C8               CRC-32
```

### Canonical form
A **writer** produces exactly one encoding of a value: nodes in the order in which a depth-first walk from the values
finishes them, taking the `ref`s of each node in the order of its layout; each value once; class rows in order of
first use. It writes the arguments of a sum in the order of `.args`, and the elements of a set in an order that
depends only on their content. Another writer may use any order for them.

When two occurrences are one node:

- lists, dicts, sets, and mutable matrices: if they are the same object;
- everything else: if the content is the same. So two *equal* symbols with different given facts stay two, which one
  expression can hold side by side.

A **reader** does not check the walk order, the order of sets, or whether two nodes have the same content. Such a file
has a clear meaning, but writing the value again can give other bytes. The rule behind everything else: refusing
something can be relaxed later, while accepting it can never be taken back.

## Limits

What goes beyond a limit is not damaged, but Bela refuses to read or write it. **A writer has to stay inside, and
another reader may accept more.** Bela may raise a limit later, and never lowers one.

| What | Limit |
|---|---|
| Rows, and columns, of a matrix | 2^24 each |
| Cells of sparse matrices, zeros included, and coefficients of `Poly`, zeros included, together | 2^24 |
| Precision of a `Float`, RR, or CC | 2^22 bits |
| Exponent e of a binary number | less than 2^65,536, without its sign |
| Generators of a `Poly` | 1,000 |
| Rings and fraction fields inside each other | 8 |
| Python containers inside each other | 1,000 |
| Containers in keys and in elements of sets, written out, together | 2^22 |
| Walked nodes | 2^22 |
| `Subs`, and generators that are functions | [below](#what-a-subs-may-hold) |

- **Coefficients of a `Poly`** are counted as in nested lists: the highest exponent of the first generator plus 1, plus
  the same for the other generators within each exponent that occurs. `x**2*y + y**3 - 2` in x and y has 3 + 2 + 4 = 9.
  Coefficients inside a coefficient do not count.
- **Written out**: a container has the size 1 plus the sizes of its items, and everything else has the size 1. Add up the
  sizes of all keys and all elements of sets and frozensets that are larger than 1.
- **Walked nodes**: what a `Subs` and a generator count is below. For each `Sum`, `Product`, `Integral`, `NonElementaryIntegral`, and `RootSum`, count the different
  nodes below it. A node below two of them counts twice.

Bela looks for common factors in fractions as long as the products of the bits of numerator and denominator add up to at
most 2^40 in a file, and for elements of fraction fields in coefficients of at most 4 KB. So an unreduced fraction of a million digits
can pass without Bela noticing it.

Bela also refuses a file with more than 1,000 different expressions that meet in one place of its internal hash table.
This is no rule of the format, and the hash can change: such a file has to be made on purpose, and no writer needs to think
of it.

## What a `Subs` may hold

A `Subs` is stored as it is, and comes back with exactly its three arguments. But Bela calls two `Subs` equal when they
differ only in the names of their variables. To find equal ones, it replaces the variables in the body, which evaluates the
sums, products, powers, and functions around them, and writes out the points. The result is a key inside Bela. It is not
in the file, it never changes the arguments, and another reader need not compute anything.

A body made to be slow, such as that of `Subs(((2 + x - y)**100000)**n, x, y)`, would make that endless. So Bela
estimates the work first, and refuses the file if it could be large. It then says that the file needs a newer
release. The estimate only ever gets more
generous: **no Bela refuses a `Subs` that an earlier release wrote.** Another program that writes files can rely on a
simpler rule. A `Subs` is always accepted if:

- it has at most 100 variables, and at most 8 `Subs` with a variable of the outer one are inside each other;
- everything in the body that has a variable somewhere below it is an applied undefined function, a `Tuple`, a `Derivative` whose
  counts are symbols or `Integer`s below 2^16, or another `Subs`;
- the points that are not symbols have together at most 50 nodes when they are written out. These are symbols;
  `Integer`s and `Rational`s whose numbers are below 2^16 without their signs; applied undefined functions; sums and products; powers with an
  `Integer` from −4 to 4 as exponent and without another power below them; and the functions `exp`, `log`, `Abs`, `sin`, `cos`, `tan`, `sinh`,
  `cosh`, `tanh`, `asin`, `acos`, and `atan` with a symbol somewhere in their argument;
- names in the points have at most 100 bytes.

Such a `Subs` counts as at most 120,000 walked nodes, plus, for each node below it, 1 and the number of its arguments.

This is what differentiation makes: `Subs(Derivative(f(_xi, ...), _xi), _xi, g(x))`. The variable is a direct argument of
the function, so the other arguments can be anything. Bela accepts much more than this rule; the exact estimate is in `crates/bela-serialization/src/renaming.rs`.

**A generator** of a `Poly`, a ring, or a fraction field is a symbol, an applied undefined function, or a function of the engine other than
`exp`, `exp_polar`, `Abs`, `sign`, `KroneckerDelta`, and `Piecewise`. The same estimate is made for the arguments of such a
function. It is always accepted if it is one of the functions named above (but not `exp` and `Abs`) and its argument obeys the rule for points; it
counts as at most 100,000 walked nodes. Any other generator is refused, and so is one whose estimate is too large. Both errors say that the
file needs a newer release, since a later one may accept it.

## How the format grows

- **A new class** is a new row in the list of classes, with the release that
  reads it. The version stays 1. An older Bela names the class and the release
  that it needs. A file can come from another program that names too old a
  release in `needs`; then Bela says only what it cannot read.
- **A class with other arguments or another meaning** gets a new revision, and
  files with the old one stay readable.
- **New facts, domains, or kinds of nodes** are added in the free numbers.
  The domains 4 and 5 are reserved.
- **New data beside the values** is an extra.
- **Anything else** is a new version. Only [the fixed parts](#the-fixed-parts) are
  the same there.
- Rows and numbers are never changed, removed, or used again. Names that start
  with `user:` are reserved for classes of the user's own.

Before a class is added, a test has to show that everything that its objects can
hold comes back in a new process, or is computed again.
