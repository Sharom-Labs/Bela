# Boolean Xor simplification opens a closed interval endpoint

SymPy 1.14 changes the truth value of a defined Boolean expression:

```python
y = Symbol('y')
f = Xor(0 >= -y, True, y > -1)
f.subs(y, -1)                  # True
simplify(f).subs(y, -1)        # False
# simplify(f): (y >= 0) | (y < -1)
```

Independently of either implementation, `Xor(A, True, B)` means `A == B`.
At y=-1, both `A = (y>=0)` and `B = (y>-1)` are false, so the result is
true. For real y, the complete region is `y>=0 or y<=-1`: both endpoints
are included. sympy-Bela already preserves the closed endpoint. The shrinker
found this integer witness from the original floating nested-Xor backlog
input `1794743903:230`; that original also has a direct defined
counterexample at its 103-bit Float boundary, with both values of its
outer Boolean variable.

`XOR_ENDPOINT_CORRECTIONS` records the full exact reviewed 1.14 and native
outcomes for just the minimized and original inputs. Drift fails closed;
no arbitrary XOR output is rewritten. Regressions independently evaluate
the Boolean truth table at and around the integer endpoints, retain the
complete original Float expression and outputs, and verify that original
and native-simplified truth agree at and around its Float boundary. No
copied upstream test is changed, so `TEST_EDITS` is unchanged. This is an
additional verified defect, not an upstream-master adoption or a new
native engine fix.

The seed-877 historical original `:478` has the two thresholds
`A = (y >= -epsilon)` and `B = (y > 1-b)`, where `epsilon` is the
60-digit Float `1e-20` and `b` is the stored Float offset in `y+b > 1`.
Both offsets (`b = Float('3.14159', 30) + 4` or `+ 2`) give an exact
dyadic boundary `1-b < -epsilon`. At `x=False, y=1-b`, both `A` and `B`
are false, so the original outer XOR is true. The reference changes
`y <= 1-b` to `y < 1-b`, giving false. Both Bela interfaces preserve
the closed edge in both replays.
