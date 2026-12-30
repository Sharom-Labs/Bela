# The file format of `to_bytes`

`sympy_bela.to_bytes` writes this format, and `sympy_bela.from_bytes` reads it.
[Saving expressions](user/saving.md) says how to use them. This page is for
people who want to read or write such files with another program, and for
changes to Bela itself.

## What stays the same

- Every Bela reads every file that an earlier release wrote. The exception is a
  class that Bela itself has removed: the error names it.
- Nothing is evaluated on reading, with the small exception of `Subs` (below).
- Reading never runs code from a file, never imports a module that a file names,
  and never recurses into the file. A bad file is an error.
- The same value gives the same bytes on every machine with the same release.
  A later release may write other bytes for it. The exception is a sum or product
  of undefined functions with the same name and different assumptions: their
  order is that in which the program made them.

## Writing your own reader

This page and the list of classes are all that you need; no part of Bela's code is.
A reader without a computer algebra system can stop at the node table: it is the
whole value. In order:

1. Check the magic, the tag, the version, and the checksum. For another version,
   stop: its layout is unknown.
2. Read the class table, the nodes, the values, and the extras. For a kind, a
   class name, a revision, a domain, or a fact that you don't know, stop, and
   name it with the release in `needs`.
3. Check that nothing is left, and the rules for what a `ref` may point to.
4. Make each node into an object of yours, in the order of the file. Don't
   evaluate: `sin(0)` in a file is the held `sin(0)`, and `2**3` is a power.

The [limits](#limits) and the rules for [`Subs`](#what-a-subs-may-hold) protect
Bela from files made to be slow. Every file that Bela writes obeys them. Your
reader may accept files that break only those, but your writer has to obey them,
or Bela refuses the file. Be ready for deep nesting: a file of a few kilobytes
can hold an expression thousands of levels deep, so don't recurse, and a shared
node can occur 2^1000 times when an expression is written out.

Example files with what they hold are in
`crates/bela-serialization/tests/files/releases/`, in a text file for each
release: a name, the file in hexadecimal, and the value written out, with tabs
between them. Every later Bela reads all of them. In the text, a class is
followed by its `.args` in their order, assumptions are those given, and an
explicit matrix lists its cells row by row. A list, dict, set, or mutable
matrix that occurs again is `#1=...` the first time and `#1` after that. The
terms of a `Poly` show their coefficients as expressions, the elements of a set
are sorted by their text, strings are as Python's `repr` shows them, and
`nargs=Naturals0` is any number of arguments. These texts were written from the
values before they were stored, not from the files.

## Layout

This page and the [list of classes](file-format-classes.md) are the specification. **Whatever they do not allow is invalid,** and a reader must
refuse it. A few rules are marked † because checking them can be too expensive, or needs Bela: breaking them is just
as invalid, but a reader may fail to notice.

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
| needs | 3 `uint`: the oldest Bela release that can read this file, such as 0, 2, 0. For error messages only: a reader neither checks it nor refuses because of it |
| class table | counted class rows: `string` name, `uint` revision, `flag` order |
| node table | counted nodes, at least one, children before parents, numbered from 0 |
| values | `uint` 0, then the number of a node: a single value. Or `uint` 1, then counted pairs of a `string` name and the number of a node: named values, at least one, names not empty and all different |
| extras | counted extras (0 in version 1): `string` name (not empty, all different), `flag` must-understand, `uint` length, that many bytes. An extra may refer only to nodes that the values use |
| checksum | 4 bytes, little-endian: CRC-32 of everything before it, as in zlib and PNG: reflected polynomial `EDB88320`, start value and final XOR `FFFFFFFF` |

Nothing may follow the checksum. A reader skips an extra that it does not know, but refuses the file if that extra is
must-understand. Every node is used by a later node or a value, and every class row by a node. No two class rows are
alike.

**Class rows.** Name and revision are in the list of classes. *Revision* counts, from 1, the changes to the argument list of
the class or to the *meaning* of an argument. *Order* is 1 for an `Add` or `Mul` whose arguments are in Bela's
standard order, as in every evaluated sum, and 0 for every other row. (`MatAdd` and `MatMul` have 0, although their
Python classes derive from `Add` and `Mul`.) So `x + y` and `Add(y, x, evaluate=False)` use two rows named `Add`.

- Order 1 says: "this is the sum or product of these arguments, in the reader's standard order". The reader sorts,
  whatever order the file has. Only the order of the noncommutative factors of a `Mul` among themselves has a meaning.
- Order 0 says: "in exactly this order". If it is the reader's standard order, the result is the same as with order 1.
  A writer uses 1 then.†

So the mark can never be false in a way that changes the value.

### Nodes
Each node starts with a `uint` kind. Kinds from 64 up are applications of class row (kind − 64): counted `ref`s, the
arguments as the list of classes describes them. Kinds below 64 have their own layout. The objects are those of SymPy with these names:

| Kind | Object | After the kind |
|---|---|---|
| 1 | `Integer` | `integer` |
| 2 | `Rational` | `integer` numerator, `integer` denominator ≥ 2, no common factor† |
| 3 | `Float` | `uint` precision in bits (1 to 2^32 − 1), then a binary number (below) |
| 4 | `Symbol`, no assumptions | `string` name |
| 5 | `Symbol` | `string` name, facts (at least one) |
| 6 | `Dummy` | `string` name, `integer` `dummy_index` (may be negative), facts |
| 7 | `Wild` | `string` name, facts, counted `ref`s to class arguments (`exclude`: the order counts, repeats are allowed) |
| 8 | undefined function `f` | `string` name, facts, nargs |
| 9 | `f(x, ...)` | counted `ref`s: first the function, a node of kind 8, then the arguments. The count includes the function |
| 10 | `Str` | `string` |
| 11 | `WildFunction` | `string` name, nargs |
| 12 | explicit matrix | `uint` flavor (0 immutable dense, 1 mutable dense, 2 immutable sparse, 3 mutable sparse), `uint` rows, `uint` columns, entries |
| 13 | `Poly` | `flag` 1 for `PurePoly`, counted `ref`s to the generators (1 to 1,000, all different), `ref` to a domain, terms |
| 14 | polynomial domain | below |
| 16, 17, 18 | Python `None`, `False`, `True` | |
| 19 | Python `int` | `integer` |
| 20, 21 | Python `float`, `complex` | one double; two doubles, real part first |
| 22 | Python `str` | `string` |
| 23, 24 | `tuple`, `list` | counted `ref`s |
| 25 | `dict` | `uint` count, then for each item the `ref`s of its key and its value, in the dict's order |
| 26, 27 | `set`, `frozenset` | counted `ref`s, in any order |

All other kinds are free for later and invalid now.

**What a `ref` may point to.**

- *Class arguments* are kinds 1 to 7, 9 to 11, 12 with flavor 0 or 2, 13, and classes (64 and up). Where the list of
  classes enforces a number or a narrower kind, that counts. Arguments of kind 9 and of classes, matrix entries, generators,
  and expression coefficients are class arguments.
- Kind 14 is used only by kinds 13 and 14, and is never a value.
- Items of Python containers, and values, are anything but kind 14.
- The key of a dict and the element of a set must be hashable: not a list, dict, set, or mutable matrix, nor a tuple
  or frozenset that holds one, at any depth.
- No two keys of a dict, and no two elements of a set, are the same node, or equal in Python† (such as `1`, `True`,
  and `Integer(1)`).

**The parts in the table:**

- **facts**: a counted list, in the order given. Each is a `uint` 2·c + v, where v is 1 for true. c is the position
  (from 0) in this list, which is only ever added to at the end: algebraic, antihermitian, commutative, complex,
  composite, even, extended_negative, extended_nonnegative, extended_nonpositive, extended_nonzero, extended_positive,
  extended_real, finite, hermitian, imaginary, infinite, integer, irrational, negative, noninteger, nonnegative,
  nonpositive, nonzero, odd, polar, positive, prime, rational, real, transcendental, zero. Kinds 5 and 6 may also have
  facts of the user's own (`below_fermi=True`), after all listed ones: c = 63, and then the `string` name, which is
  none of these 31 names. No fact occurs twice, with whatever values. Only *given* facts are stored; deduced ones are
  found again. Facts that contradict each other are invalid.†
- **nargs**: `uint` 0 for any number of arguments. Otherwise the count of allowed numbers plus 1, then those numbers
  as `uint`, strictly increasing. (So 1 is invalid.)
- **binary number**: `integer` m, `integer` e, for the value m·2^e. m is odd and has at most *precision* bits. Zero is
  m = e = 0.
- **matrix entries**: dense: rows × columns `ref`s, row by row. Sparse: a `uint` count, then for each stored entry,
  row by row, a `uint` gap and a `ref`. The gap is the number of cells between the previous stored entry and this one,
  for the first entry the number of cells before it. Cells not stored are `Integer(0)`, and a stored entry is never
  `Integer(0)` (it may be a `Float` zero).
- **domain**: a `uint` d, then

| d | Domain | After d | A coefficient is |
|---|---|---|---|
| 0, 1 | ZZ, QQ | | `integer`; `integer` numerator and `integer` denominator ≥ 1, no common factor† |
| 2, 3 | ZZ_I, QQ_I | | two of the coefficients of ZZ or QQ: real part, imaginary part |
| 4, 5 | EX, EXRAW | | a `ref` to the expression |
| 6, 7 | RR, CC | `uint` precision, 1 to 2^32 − 1 | a binary number of that precision; two of them, real part first |
| 8 | GF | `integer` modulus ≥ 2, `flag` symmetric | `integer` from 0 to modulus − 1, also when symmetric |
| 9 | polynomial ring | `ref` to the ground domain, `string` order (`lex`, `grlex`, or `grevlex`), counted `ref`s to the generators (at least one, all different) | terms, over the ground domain and these generators |
| 10 | fraction field | as for 9 | two times terms: numerator, denominator. The denominator is not zero, and the fraction is reduced as Bela reduces it† |

At most 8 domains of kind 9 or 10 are nested. Algebraic fields are not in version 1 of this table. Nor are rings and
fields over RR or CC, at any depth: their elements remember the order in which their terms were made, which Python
does not show, and later sums round by it.
- **terms**: a `uint` count, then for each term one `uint` exponent per generator and a coefficient. In strictly
  decreasing lexicographic order of the exponents, whatever the order of the ring. No coefficient is zero (0, 0/1,
  both parts zero, `Integer(0)`, no terms, or a numerator without terms). The zero polynomial has no terms.

### Worked example
`x**2 + Rational(1, 2)` with `x = Symbol("x", real=True)`: 61 bytes. Its `.args` are
`(1/2, x**2)`.

```
89 42 45 4C 41 0D 0A 1A   magic
45 58 50 52               tag EXPR
01 00 00 00               version 1
00 02 00                  needs Bela 0.2.0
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
36 31 FC 03               CRC-32
```

### Canonical form
A **writer** produces exactly one encoding of a value: nodes in the order in which a depth-first walk from the values
finishes them, taking the `ref`s of each node in the order of its layout; each value once; class rows in order of
first use. It writes the arguments of a sum in the order of `.args`, and the elements of a set in the order of a
digest of their content.

When two occurrences are one node:

- lists, dicts, sets, and mutable matrices: if they are the same object;
- everything else: if type and content are the same to the last detail. Floats are compared by their bits; `1`,
  `True`, `1.0`, and `Integer(1)` stay apart; and so do two *equal* symbols with different given facts, which one
  expression can hold side by side.

A **reader** does not check the walk order, the order of sets, or whether two nodes have the same content. Such a file
has a clear meaning, but writing the value again can give other bytes. The rule behind everything else: refusing
something can be relaxed later, while accepting it can never be taken back.

## Limits

A reader refuses files beyond these limits, and a writer doesn't write them.
They may be raised later, never lowered. The two limits for hash tables stop files made to be slow; no other file
reaches them.

| What | Limit |
|---|---|
| Cells of sparse matrices, zeros included, and coefficients of `Poly`, zeros included, together | 2^24 |
| Nodes that the engine walks to make `Sum`, `Product`, `Integral`, `NonElementaryIntegral`, `RootSum`, `Subs`, and the generators of `Poly` and its rings and fields, together | 2^22 |
| Nodes that share a slot of a hash table with about as many slots as the file has nodes | 1,000 |
| Expressions whose full hash is that of an unequal one before them | 1,000 |
| Generators of a `Poly` | 1,000 |
| Polynomial domains inside each other | 8 |
| Python containers inside each other | 1,000 |
| `Subs` inside each other that have a variable of the outer one | 8 |
| Numbers that are checked for a common factor (a larger fraction that is not reduced goes unnoticed) | 4 KB each |

The coefficients of a `Poly` are counted as the engine keeps them: the highest
exponent of the first generator plus 1, plus the same for the other generators
within each exponent that occurs. The walked nodes count each shared node once
for each `Sum` and so on that contains it. A node of a `Subs` that evaluates counts as many times as
the next section says.

The generators of a `Poly`, and those of its rings and fields, are symbols,
applied undefined functions, or functions of the engine other than `exp`,
`exp_polar`, `Abs`, `sign`, `KroneckerDelta`, and `Piecewise`, with arguments
that pass the measure of the next section.

## What a `Subs` may hold

The body is the first argument of a `Subs`. A node of the body is *renamed* if it is one of the
variables or has a renamed argument. A renamed node must be:

- a variable, an applied undefined function, a `Tuple`, or a `Derivative`: they do not look at their arguments. The
  counts of a `Derivative` are *measured*, though;
- another `Subs`, whose variables may differ. At most 8 are inside each other that way;
- a sum, product, power, or function of the engine: it is measured, with all of its arguments.

What is measured is everything below that evaluation can look at: numbers, constants, sums, products, powers,
functions, and the parameter lists of `hyper`. It ends at symbols, applied undefined functions, `Derivative`, and
`Subs`. Any other class there is refused. The measure is an upper bound, in whole numbers, for the bits of every
number in the result, the terms of the sums when all is multiplied out (also with each symbol split into a real and
an imaginary part, where the engine does that), the precision of the `Float`s, and the number of arguments. The rules:

- All measures of one `Subs` are at most 65,536 together, and no symbol gets a power above 4,096 when nested powers
  are multiplied.
- The *elementary* functions (`exp`, `log`, the trigonometric and hyperbolic ones and their inverses, `sinc`, `erf`,
  `erfc`, `erfi`, `Abs`, `sign`, `re`, `im`, `arg`, `conjugate`, `Min`, and `Max`) get `Float`s of at most 4,096 bits.
- The others get numbers of at most 7 bits and `Float`s of at most 64 bits, and those that can take long get less: 4
  or 3 bits. The parameters of `hyper` have at most 1,024 bits. `jacobi` is refused.
- A function without symbols in it is computed numerically, for its sign and its place in a sum. If it is not
  elementary, it has one argument, or is one of `besselj`, `bessely`, `beta`, `binomial`, `expint`, `FallingFactorial`,
  `harmonic`, `Heaviside`, `hyper`, `KroneckerDelta`, `lowergamma`, `Mod`, `polygamma`, `RisingFactorial`, and
  `uppergamma`; its numbers have at most 4 bits.
- The engine names a point of up to 1,000 nodes by its text. Its numbers, sums, products, and powers are measured,
  and its functions without symbols follow the rules above. Any other class with arguments is refused there if it has no
  symbols, or only such as also occur in its arguments after the first: an integral, or a `Piecewise` with a constant
  piece.
- At most 100 variables.

A measured node counts as 256 walked nodes, a function that is not elementary as 1,024 to 196,608, and `Min` and `Max`
as 1,024 times the square of the number of their arguments.

This refuses `Subs(((2 + x - y)**100000)**n, x, y)`, and some harmless ones, such as `Subs((x + 1)**100000, x, 0)`.
What differentiation makes is `Subs(Derivative(f(_xi, ...), _xi), _xi, g(x))`: the variable is a direct argument of
the function, so for an undefined `f` everything passes, whatever the other arguments are. For a function of the
engine, its other arguments are measured. The bounds may be raised later, never lowered.

A file that breaks only this rule is not damaged: Bela says that it needs a newer release. For another writer, the
derivatives of undefined functions above are always accepted.
How Bela adds up the measure is in `crates/bela-serialization/src/renaming.rs`; no reader needs it.

## How the format grows

- **A new class** is a new row in the list of classes, with the release that
  reads it. The version stays 1. An older Bela names the class and the release
  that it needs.
- **A class with other arguments or another meaning** gets a new revision, and
  files with the old one stay readable.
- **New assumptions, domains, or kinds of nodes** are added in the free numbers.
  Domains 4 and 5 are described here, but no release writes or reads them yet.
- **New data beside the values** is an extra.
- Rows and numbers are never changed, removed, or used again. Names that start
  with `user:` are reserved for classes of the user's own.

Before a class is added, a test has to show that everything that its objects can
hold comes back in a new process, or is computed again.
