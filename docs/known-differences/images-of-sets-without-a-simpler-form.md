# Images of sets without a simpler form

`imageset(x, sqrt(x), Interval(-1, 4))` has complex elements. SymPy 1.14.0
tries to order the values at the ends and raises
`ValueError: The argument 'I' is not comparable.` sympy-Bela returns the `ImageSet`.

`imageset(Lambda(n, 2), S.Naturals)` raises `ValueError: step cannot be 0` in
SymPy for an integer `n`. The image is `{2}`.
