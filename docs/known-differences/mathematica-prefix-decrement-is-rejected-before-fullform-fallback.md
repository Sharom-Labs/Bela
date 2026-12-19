# Mathematica prefix decrement is rejected before FullForm fallback

Wolfram's [PreDecrement definition](https://reference.wolfram.com/language/ref/PreDecrement.html)
and [operator-input table](https://reference.wolfram.com/language/tutorial/OperatorInputForms.html)
define `--expr` as `PreDecrement[expr]`. This is one prefix operator, **not**
two arithmetic negations. The operator table places postfix decrement above
prefix decrement, and prefix decrement above factorial and power.

SymPy 1.14's `parse_mathematica` documents preservation of untranslated
Mathematica constructs as undefined-function FullForm trees. Its explicit
spelling works, but the corresponding standard-input spelling fails:

```python
parse_mathematica("PreDecrement[x]")  # PreDecrement(x)
parse_mathematica("--x")             # KeyError: '--'
```

The omission is in its precedence table: only postfix `Decrement` exists.
Matching that internal `KeyError` would not repair the missing syntax.
The regression instead requires prefix input to have exactly the same tree
and expression as the documented explicit spelling. This is **symbolic
preservation**, just like existing postfix `Decrement`, not execution of
assignments or mutation of the parser's symbol environment.

`PREDECREMENT_CORRECTIONS` pins the complete old exception class/message and
literal corrected srepr for twelve reviewed texts (eleven legacy findings
plus a minimal `--1` control). Corrected values are captured solely from
SymPy's independently defined explicit FullForm spellings, not from native
results. Drift fails closed; unreviewed inputs get no correction. Controls
cover prefix/postfix roles, factorial/power/call binding, nested prefixes,
spaced arithmetic negation and pending postfix bases. No copied upstream
test is edited; `TEST_EDITS` is unchanged. The eleven original backlog
inputs match complete independently defined FullForm outcomes at three
hash seeds. All 29 regressions, including derivative/call-head binding
controls, pass; all twelve expression fixtures fail on the frozen baseline.
