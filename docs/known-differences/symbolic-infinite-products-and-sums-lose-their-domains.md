# Symbolic infinite products and sums lose their domains

With unrestricted `a`, pinned SymPy 1.14.0 evaluates `product(a, (k, 1,
oo))` as `a**oo`. This is not the limit of the finite products in general:
for instance at `a=-1` the partial products alternate, and for
`|a|<1` they tend to zero even for nonreal `a`. The symbolic power can
specialize to complex infinity on oscillatory fibers.

For `summation(1/(k*(k+a)), (k,1,oo))`, a formula obtained by partial
fractions divides by `a` and inherits poles at negative integers. At
`a=0` the sum is the convergent Basel series `pi**2/6`; at `a=-1` its
first term is undefined. The generic formula must not stand in for both
fibers. sympy-Bela preserves the original sum or product when the symbolic
parameter prevents a valid unconditional evaluation. The pinned suite
witnesses are in `just/reference/sympy_adoptions.py`.

Audit 20 evaluates the certifiable branches. Integer partial products
tend to zero for modulus less than one, to one for base one, and to
positive infinity for a real base greater than one. Other fibers keep
the product rather than returning `zoo`. The sum uses the digamma
series with a separate Basel branch at shift zero, and keeps the sum
held on negative integer shifts with a lattice pole.
