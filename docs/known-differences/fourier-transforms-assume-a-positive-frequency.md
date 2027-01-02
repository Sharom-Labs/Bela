# Fourier transforms can assume a positive frequency

With a real `k`, SymPy 1.14.0 gives `pi*exp(-2*pi*k)` for
`fourier_transform(1/(x**2 + 1), x, k)`. The transform is
`pi*exp(-2*pi*Abs(k))`. The integral itself comes with the condition
`0 < k`, which the transform drops.

sympy-Bela finds the transform for a positive and for a negative frequency. It
keeps one formula if that is right for both, and otherwise writes `Abs(k)` or
a `Piecewise` on the sign of `k`.
