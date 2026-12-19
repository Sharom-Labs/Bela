//! Source documentation for PO4 public descriptors, captured verbatim from SymPy 1.14.0.
//! Cold shared-table metadata; private transport wires keep their own documentation.

#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
/// `sympy.polys.agca.modules.SubModulePolyRing._syzygies`.
pub const SYZYGIES: Option<&str> = Some(r###"Compute syzygies. See [SCA, algorithm 2.5.4]."###);

/// `sympy.polys.agca.modules.SubModulePolyRing._groebner_vec`.
pub const GROEBNER: Option<&str> = Some(r###"Returns a standard basis in element form."###);

/// `sympy.polys.numberfields.basis.nilradical_mod_p`.
pub const NILRADICAL: Option<&str> = Some(
    r###"
Compute the nilradical mod *p* for a given order *H*, and prime *p*.

Explanation
===========

This is the ideal $I$ in $H/pH$ consisting of all elements some positive
power of which is zero in this quotient ring, i.e. is a multiple of *p*.

Parameters
==========

H : :py:class:`~.Submodule`
    The given order.
p : int
    The rational prime.
q : int, optional
    If known, the smallest power of *p* that is $>=$ the dimension of *H*.
    If not provided, we compute it here.

Returns
=======

:py:class:`~.Module` representing the nilradical mod *p* in *H*.

References
==========

.. [1] Cohen, H. *A Course in Computational Algebraic Number Theory*.
(See Lemma 6.1.6.)

"###,
);

/// `sympy.polys.numberfields.primes.PrimeIdeal`.
pub const NEW: Option<&str> = Some(
    r###"
A prime ideal in a ring of algebraic integers.
"###,
);

/// `sympy.polys.numberfields.primes.PrimeIdeal.repr`.
pub const REPR: Option<&str> = Some(
    r###"
Print a representation of this prime ideal.

Examples
========

>>> from sympy import cyclotomic_poly, QQ
>>> from sympy.abc import x, zeta
>>> T = cyclotomic_poly(7, x)
>>> K = QQ.algebraic_field((T, zeta))
>>> P = K.primes_above(11)
>>> print(P[0].repr())
[ (11, x**3 + 5*x**2 + 4*x - 1) e=1, f=3 ]
>>> print(P[0].repr(field_gen=zeta))
[ (11, zeta**3 + 5*zeta**2 + 4*zeta - 1) e=1, f=3 ]
>>> print(P[0].repr(field_gen=zeta, just_gens=True))
(11, zeta**3 + 5*zeta**2 + 4*zeta - 1)

Parameters
==========

field_gen : :py:class:`~.Symbol`, ``None``, optional (default=None)
    The symbol to use for the generator of the field. This will appear
    in our representation of ``self.alpha``. If ``None``, we use the
    variable of the defining polynomial of ``self.ZK``.
just_gens : bool, optional (default=False)
    If ``True``, just print the "(p, alpha)" part, showing "just the
    generators" of the prime ideal. Otherwise, print a string of the
    form "[ (p, alpha) e=..., f=... ]", giving the ramification index
    and inertia degree, along with the generators.

"###,
);

/// `sympy.polys.numberfields.primes.PrimeIdeal.as_submodule`.
pub const AS_SUBMODULE: Option<&str> = Some(
    r###"
Represent this prime ideal as a :py:class:`~.Submodule`.

Explanation
===========

The :py:class:`~.PrimeIdeal` class serves to bundle information about
a prime ideal, such as its inertia degree, ramification index, and
two-generator representation, as well as to offer helpful methods like
:py:meth:`~.PrimeIdeal.valuation` and
:py:meth:`~.PrimeIdeal.test_factor`.

However, in order to be added and multiplied by other ideals or
rational numbers, it must first be converted into a
:py:class:`~.Submodule`, which is a class that supports these
operations.

In many cases, the user need not perform this conversion deliberately,
since it is automatically performed by the arithmetic operator methods
:py:meth:`~.PrimeIdeal.__add__` and :py:meth:`~.PrimeIdeal.__mul__`.

Raising a :py:class:`~.PrimeIdeal` to a non-negative integer power is
also supported.

Examples
========

>>> from sympy import Poly, cyclotomic_poly, prime_decomp
>>> T = Poly(cyclotomic_poly(7))
>>> P0 = prime_decomp(7, T)[0]
>>> print(P0**6 == 7*P0.ZK)
True

Note that, on both sides of the equation above, we had a
:py:class:`~.Submodule`. In the next equation we recall that adding
ideals yields their GCD. This time, we need a deliberate conversion
to :py:class:`~.Submodule` on the right:

>>> print(P0 + 7*P0.ZK == P0.as_submodule())
True

Returns
=======

:py:class:`~.Submodule`
    Will be equal to ``self.p * self.ZK + self.alpha * self.ZK``.

See Also
========

__add__
__mul__

"###,
);

/// `sympy.polys.numberfields.primes.PrimeIdeal.test_factor`.
pub const TEST_FACTOR: Option<&str> = Some(
    r###"
Compute a test factor for this prime ideal.

Explanation
===========

Write $\mathfrak{p}$ for this prime ideal, $p$ for the rational prime
it divides. Then, for computing $\mathfrak{p}$-adic valuations it is
useful to have a number $\beta \in \mathbb{Z}_K$ such that
$p/\mathfrak{p} = p \mathbb{Z}_K + \beta \mathbb{Z}_K$.

Essentially, this is the same as the number $\Psi$ (or the "reagent")
from Kummer's 1847 paper (*Ueber die Zerlegung...*, Crelle vol. 35) in
which ideal divisors were invented.
"###,
);

/// `sympy.polys.numberfields.primes.PrimeIdeal.valuation`.
pub const VALUATION: Option<&str> = Some(
    r###"
Compute the $\mathfrak{p}$-adic valuation of integral ideal I at this
prime ideal.

Parameters
==========

I : :py:class:`~.Submodule`

See Also
========

prime_valuation

"###,
);

/// `sympy.polys.numberfields.primes.PrimeIdeal.reduce_element`.
pub const REDUCE_ELEMENT: Option<&str> = Some(
    r###"
Reduce a :py:class:`~.PowerBasisElement` to a "small representative"
modulo this prime ideal.

Parameters
==========

elt : :py:class:`~.PowerBasisElement`
    The element to be reduced.

Returns
=======

:py:class:`~.PowerBasisElement`
    The reduced element.

See Also
========

reduce_ANP
reduce_alg_num
.Submodule.reduce_element

"###,
);

/// `sympy.polys.numberfields.primes.PrimeIdeal.reduce_ANP`.
pub const REDUCE_ANP: Option<&str> = Some(
    r###"
Reduce an :py:class:`~.ANP` to a "small representative" modulo this
prime ideal.

Parameters
==========

elt : :py:class:`~.ANP`
    The element to be reduced.

Returns
=======

:py:class:`~.ANP`
    The reduced element.

See Also
========

reduce_element
reduce_alg_num
.Submodule.reduce_element

"###,
);

/// `sympy.polys.numberfields.primes.PrimeIdeal.reduce_alg_num`.
pub const REDUCE_ALG_NUM: Option<&str> = Some(
    r###"
Reduce an :py:class:`~.AlgebraicNumber` to a "small representative"
modulo this prime ideal.

Parameters
==========

elt : :py:class:`~.AlgebraicNumber`
    The element to be reduced.

Returns
=======

:py:class:`~.AlgebraicNumber`
    The reduced element.

See Also
========

reduce_element
reduce_ANP
.Submodule.reduce_element

"###,
);

/// `sympy.polys.numberfields.primes._check_formal_conditions_for_maximal_order`.
pub const CHECK: Option<&str> = Some(
    r###"
Several functions in this module accept an argument which is to be a
:py:class:`~.Submodule` representing the maximal order in a number field,
such as returned by the :py:func:`~sympy.polys.numberfields.basis.round_two`
algorithm.

We do not attempt to check that the given ``Submodule`` actually represents
a maximal order, but we do check a basic set of formal conditions that the
``Submodule`` must satisfy, at a minimum. The purpose is to catch an
obviously ill-formed argument.
"###,
);

/// `sympy.polys.numberfields.primes._two_elt_rep`.
pub const TWO: Option<&str> = Some(
    r###"
Given a set of *ZK*-generators of a prime ideal, compute a set of just two
*ZK*-generators for the same ideal, one of which is *p* itself.

Parameters
==========

gens : list of :py:class:`PowerBasisElement`
    Generators for the prime ideal over *ZK*, the ring of integers of the
    field $K$.

ZK : :py:class:`~.Submodule`
    The maximal order in $K$.

p : int
    The rational prime divided by the prime ideal.

f : int, optional
    The inertia degree of the prime ideal, if known.

Np : int, optional
    The norm $p^f$ of the prime ideal, if known.
    NOTE: There is no reason to supply both *f* and *Np*. Either one will
    save us from having to compute the norm *Np* ourselves. If both are known,
    *Np* is preferred since it saves one exponentiation.

Returns
=======

:py:class:`~.PowerBasisElement` representing a single algebraic integer
alpha such that the prime ideal is equal to ``p*ZK + alpha*ZK``.

References
==========

.. [1] Cohen, H. *A Course in Computational Algebraic Number Theory.*
(See Algorithm 4.7.10.)

"###,
);

/// `sympy.polys.numberfields.utilities.is_int`.
pub const IS_INT: Option<&str> = Some(
    r###"
Test whether an argument is of an acceptable type to be used as an integer.

Explanation
===========

Returns ``True`` on any argument of type ``int`` or :ref:`ZZ`.

See Also
========

is_rat

"###,
);

/// `sympy.polys.numberfields.utilities.supplement_a_subspace`.
pub const SUPPLEMENT: Option<&str> = Some(
    r###"
Extend a basis for a subspace to a basis for the whole space.

Explanation
===========

Given an $n \times r$ matrix *M* of rank $r$ (so $r \leq n$), this function
computes an invertible $n \times n$ matrix $B$ such that the first $r$
columns of $B$ equal *M*.

This operation can be interpreted as a way of extending a basis for a
subspace, to give a basis for the whole space.

To be precise, suppose you have an $n$-dimensional vector space $V$, with
basis $\{v_1, v_2, \ldots, v_n\}$, and an $r$-dimensional subspace $W$ of
$V$, spanned by a basis $\{w_1, w_2, \ldots, w_r\}$, where the $w_j$ are
given as linear combinations of the $v_i$. If the columns of *M* represent
the $w_j$ as such linear combinations, then the columns of the matrix $B$
computed by this function give a new basis $\{u_1, u_2, \ldots, u_n\}$ for
$V$, again relative to the $\{v_i\}$ basis, and such that $u_j = w_j$
for $1 \leq j \leq r$.

Examples
========

Note: The function works in terms of columns, so in these examples we
print matrix transposes in order to make the columns easier to inspect.

>>> from sympy.polys.matrices import DM
>>> from sympy import QQ, FF
>>> from sympy.polys.numberfields.utilities import supplement_a_subspace
>>> M = DM([[1, 7, 0], [2, 3, 4]], QQ).transpose()
>>> print(supplement_a_subspace(M).to_Matrix().transpose())
Matrix([[1, 7, 0], [2, 3, 4], [1, 0, 0]])

>>> M2 = M.convert_to(FF(7))
>>> print(M2.to_Matrix().transpose())
Matrix([[1, 0, 0], [2, 3, -3]])
>>> print(supplement_a_subspace(M2).to_Matrix().transpose())
Matrix([[1, 0, 0], [2, 3, -3], [0, 1, 0]])

Parameters
==========

M : :py:class:`~.DomainMatrix`
    The columns give the basis for the subspace.

Returns
=======

:py:class:`~.DomainMatrix`
    This matrix is invertible and its first $r$ columns equal *M*.

Raises
======

DMRankError
    If *M* was not of maximal rank.

References
==========

.. [1] Cohen, H. *A Course in Computational Algebraic Number Theory*
   (See Sec. 2.3.2.)

"###,
);
