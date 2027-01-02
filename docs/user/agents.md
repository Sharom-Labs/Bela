# Use sympy-Bela from Python

For a calculation that uses Bela only in the current module, import its
compatibility API explicitly:

```python
from sympy_bela.sympy import integrate, symbols

x = symbols("x")
print(integrate(x**2, (x, 0, 3)))
```
```text
9
```

For applications whose dependencies import `sympy`, use
`import sympy_bela.auto` before any such import. When checking an answer,
prefer a mathematical witness such as substituting a root into its
original equation or differentiating a candidate antiderivative.
