# Particle initializer: cold-call `super()` error on Python 3.14

With SymPy 1.14 and CPython 3.14.0, the first invalid borrowed call to
`Particle.__init__(None, 1)` reports `super() takes at most 2 arguments (3 given)`.
Repeating the identical call reports the actual receiver-validation failure:
`super(type, obj): obj (instance of NoneType) is not an instance or subtype of type (Particle).`

Reproduce in a fresh interpreter:

```python
from sympy.physics.mechanics import Particle

for _ in range(4):
    try:
        Particle.__init__(None, 1)
    except TypeError as error:
        print(error)
```

There are no explicit arguments to `super()` in this source method; its caller
always supplies the same receiver and name. The first message is a cold-call
interpreter artifact, not different initializer semantics. sympy-Bela consistently
uses the subsequent receiver-validation error. The exact reference correction
for this single fixture checks the cold-call message before substituting the
stable result; other inputs and errors remain live-reference checked.

Three-backend replay seed: `tests/py/fuzz/document_seeds/particle-super-none-cold-call.json`.
