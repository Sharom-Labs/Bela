# Square-root denesting attempts to order nonreal radicands

SymPy 1.14 raises `TypeError` in `sqrtdenest(sqrt(I + sqrt(5 + 2*sqrt(6))))`
and `sqrtdenest(sqrt(1 + I*sqrt(2 + sqrt(3))))`. Both radicands have a
nonzero imaginary part. Their principal roots exist and are the roots
with positive real part; the real-order comparison made during recursive
surd denesting doesn't apply.

sympy-Bela keeps the outer square root rather than picking an unproved branch
or raising an ordering error. It can still denest a real square root
inside it: `sqrt(5 + 2*sqrt(6))` becomes `sqrt(2) + sqrt(3)`. Simple exact
complex roots such as `sqrt(3 + 4*I) = 2 + I` still evaluate.

Replay input: [nested complex radical](../../tests/py/fuzz/document_seeds/sqrtdenest-orders-nonreal-nested-radicands.json).
