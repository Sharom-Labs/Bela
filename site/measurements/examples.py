"""Run the examples of the page in SymPy and in Bela.

    python examples.py sympy > examples-sympy.txt
    python examples.py bela > examples-bela.txt
"""

import resource
import subprocess
import sys

LIMIT = 5  # seconds of processor time for a call

PREPARE = """
x, y, a, b, t = symbols('x y a b t')
p = symbols('p', positive=True)
A, B = symbols('A B', commutative=False)
f, u = Function('f'), Function('u')
"""

CALLS = """
solveset(Abs(Abs(x) - 1) - 5, x, S.Reals)
solve([sqrt(x + y) + 2, x - y], [x, y])
integrate((x**p - 1)/log(x), (x, 0, 1))
integrate(1/(2 + I*cos(x)), (x, 0, 2*pi))
integrate(1/(x*(x**2 + 1)), (x, -oo, 0))
factor(A*B - B*A + 1/A)
resultant(x, x**3 + 1, x)
solve(exp(x) - 10*x, x)
solveset(x**3 - 3*x + 1 > Abs(x), x, S.Reals)
limit(Ei(x)**(1/x), x, oo)
Triangle((0, 0), (0, 2), (6, 0)).inradius
nroots(x**2 - Rational(1, 10**40))
pdsolve(u(x, y).diff(x) + u(x, y).diff(y), u(x, y), ics={u(x, 0): sin(x)})
integrate(log(x)/(x**2 + 1), x)
integrate(1/(1 + sqrt(x) + sqrt(x + 1)), x)
integrate(sqrt(1 + sqrt(x + 1)), x)
integrate(sqrt(tan(x)), x)
dsolve(f(x)*f(x).diff(x, 2) - f(x).diff(x)**2 - 1, f(x))
dsolve(f(x).diff(x, 2) + 2*f(x)*f(x).diff(x), f(x), ics={f(0): 0, f(x).diff(x).subs(x, 0): 1})
dsolve(f(x).diff(x, 2) - 2*x*f(x).diff(x) + 8*f(x), f(x))
pdsolve(u(x, t).diff(t, 2) - 4*u(x, t).diff(x, 2), u(x, t))
cyclic(5)
cyclic(6)
""".strip().splitlines()

CHILD = """
import sys, time
if {library!r} == 'bela':
    import sympy_bela.auto
from sympy import *
{prepare}
def cyclic(n):
    v = symbols('v:%d' % n)
    system = [sum(prod(v[(i + j) % n] for j in range(d)) for i in range(n))
              for d in range(1, n)] + [prod(v) - 1]
    return '%d polynomials' % len(groebner(system, *v, order='grevlex').exprs)
start = time.process_time()
try:
    result = {call}
except Exception as error:
    result = type(error).__name__ + ': ' + str(error)
print(result)
print('%.4f s' % (time.process_time() - start), file=sys.stderr)
"""


def limit():
    resource.setrlimit(resource.RLIMIT_CPU, (LIMIT + 1, LIMIT + 2))


for call in CALLS:
    code = CHILD.format(library=sys.argv[1], prepare=PREPARE, call=call)
    run = subprocess.run([sys.executable, "-c", code], capture_output=True,
                         text=True, preexec_fn=limit)
    print(">>>", call)
    if run.returncode < 0:
        print(f"(no answer after {LIMIT} s of processor time)")
    else:
        print(run.stdout.strip() or run.stderr.strip().splitlines()[-1])
        print("#", run.stderr.strip().splitlines()[-1])
