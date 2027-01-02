# Investigated cases without a confirmed difference

- `Mul._eval_real_imag` tests `(t.is_complex or t.is_infinite) is False`
  with Python's `or`, so `None or False` counts as False. In the observed
  case, `(I*sinh((-1)**(1/6))).is_extended_real`,
  the resulting False is correct (the value is `-0.671 + 0.859i`). sympy-Bela
  copies the expression as written.
- `(-atan(oo*(-8 + I))).is_extended_negative` is True in SymPy. Read as a
  limit along the ray, `atan` tends to `-pi/2` there, which would make the
  answer False. But SymPy defines no value for a directed infinity like
  `oo*(-8 + I)`, so this is not proven wrong.
