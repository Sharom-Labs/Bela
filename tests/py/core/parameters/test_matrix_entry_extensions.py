"""New entry plans must preserve values, classes, settings and caller fallback.

One fresh interpreter avoids unrelated tensor state disabling captured regions.
Run with four CPU slots: the child uses up to four native workers.
"""

import os
import subprocess
import sys
from pathlib import Path


def test_fresh_matrix_entry_extensions():
    root = Path(__file__).resolve().parents[4]
    code = r"""
import json
import sympy_bela.sympy as s
from sympy_bela import _parallel
from sympy_bela._engine import set_num_threads
from sympy_bela.sympy.core.cache import clear_cache
from sympy_bela.sympy.core.parameters import evaluate, distribute
from contextlib import nullcontext
x,y=s.symbols('x y')

def build(kind='evalf', cls=s.ImmutableMatrix, n=6):
    if kind=='evalf':
        data=[sum((s.sin((k+j+1)*x+s.Rational(j,13))+s.cos(j*y))/(k+j+2)
                  for j in range(1,13))+s.exp(x/(k+2)) for k in range(n*n)]
    else:
        data=[s.Derivative(sum(s.sin((j+1)*x+y+k)/(j+1) for j in range(16))**4,
                           x,2,evaluate=False) for k in range(n*n)]
    return cls(n,n,data)

def outcome(fn, threads):
    clear_cache()
    start=_parallel._par_regions_run()
    with set_num_threads(threads):
        try:
            result=fn()
            value=('ok',type(result).__name__,s.srepr(result))
        except Exception as e:
            value=(type(e).__name__,str(e))
    return value,_parallel._par_regions_run()-start

rows=[]
for cls in (s.ImmutableMatrix,s.Matrix,s.ImmutableSparseMatrix,s.SparseMatrix):
    for kind in ('evalf','doit'):
        m=build(kind,cls)
        f=(lambda:m.evalf(40,subs={x:s.Rational(1,7),y:s.Rational(2,9)})) if kind=='evalf' else m.doit
        a,ar=outcome(f,1); b,br=outcome(f,4)
        assert a[0]=='ok' and a==b,(cls,kind,a,b)
        assert ar==0 and (br>=1 if kind=='evalf' else br==0),(cls,kind,ar,br)
        rows.append((cls.__name__,kind,br))

m=build()
# These wide batches cross 4,000 but not 20,000 input nodes: the newly
# calibrated floor must enable the existing native jobs as well.
for f in (m.expand, lambda:m.evalf(40)):
    a,ar=outcome(f,1);b,br=outcome(f,4)
    assert a[0]=='ok' and a==b and ar==0 and br>=1,(a,b,ar,br)

# Derivative argument hardening retains the existing large native plans.
large=build(n=12)
for f in (lambda:large.diff(x), lambda:large.diff(s.Tuple(x,2))):
    a,ar=outcome(f,1);b,br=outcome(f,4)
    assert a[0]=='ok' and a==b and ar==0 and br>=1,(a,b,ar,br)

# A host tuple can have a sympify converter; retain its serial path.
a,_=outcome(lambda:m.diff((x,2)),1);b,br=outcome(lambda:m.diff((x,2)),4)
assert a[0]=='ok' and a==b and br==0,(a,b,br)

for name,cm in [('evaluate',lambda:evaluate(False)),('distribute',lambda:distribute(False))]:
    with cm():
        f=lambda:m.evalf(40,subs={x:s.Rational(1,7),y:0.25},chop=True,strict=False)
        a,_=outcome(f,1);b,_=outcome(f,4)
        assert a==b,(name,a,b)

# Plain float/int substitutions, tolerances and precision errors must agree.
for opts in ({'subs':{x:0.125,y:2}}, {'subs':{x:0,y:0},'chop':True},
             {'subs':{},'strict':True}, {'subs':{x:'invalid +'},'chop':False}):
    for precision in (1,0,-5,30):
        a,_=outcome(lambda:m.evalf(precision,**opts),1)
        b,_=outcome(lambda:m.evalf(precision,**opts),4)
        assert a==b,(opts,precision,a,b)

# Arbitrary integral/limit strategies are outside the elementary-doit plan.
other=s.ImmutableMatrix(6,6,[s.Integral(e,x) for e in m])
a,_=outcome(other.doit,1);b,br=outcome(other.doit,4)
assert a==b and br==0,br

# Even an ordinary Python float may use a converter: keep its serial path.
a,_=outcome(lambda:m.evalf(40,subs={x:0.125,y:2}),1)
b,br=outcome(lambda:m.evalf(40,subs={x:0.125,y:2}),4)
assert a==b and br==0,br

# Custom mappings/values must not be inspected speculatively by the planner.
calls=[]
class Mapping(dict):
    def items(self):
        calls.append('items')
        return super().items()
rule=Mapping({x:s.Rational(1,7),y:s.Rational(2,9)})
calls.clear(); a,_=outcome(lambda:m.evalf(40,subs=rule),1); serial=list(calls)
calls.clear(); b,br=outcome(lambda:m.evalf(40,subs=rule),4)
assert a==b and calls==serial and br==0,(calls,serial,br)
# A subclass literally named 'dict' must not spoof the exact-builtin check.
Spoof=type('dict',(Mapping,),{})
rule=Spoof(rule)
calls.clear(); a,_=outcome(lambda:m.evalf(40,subs=rule),1); serial=list(calls)
calls.clear(); b,br=outcome(lambda:m.evalf(40,subs=rule),4)
assert a==b and calls==serial and br==0,(calls,serial,br)

# Float sympification may call a stateful converter once per serial entry.
from sympy_bela.sympy.core.sympify import converter
sentinel=object(); old=converter.get(float,sentinel)
converted=[]
def convert_float(value):
    converted.append(value)
    return s.Rational(len(converted),37)
try:
    converter[float]=convert_float
    converted.clear();a,_=outcome(lambda:m.evalf(40,subs={x:0.125,y:1}),1); serial=list(converted)
    converted.clear();b,br=outcome(lambda:m.evalf(40,subs={x:0.125,y:1}),4)
    assert a==b and converted==serial and br==0,(converted,serial,br)
finally:
    if old is sentinel: converter.pop(float,None)
    else: converter[float]=old

# Derivative argument conversion is per-entry and must not be hoisted.
class Variable: pass
converted=[]
def convert_variable(value):
    converted.append(threading.get_ident())
    return x
import threading
converter[Variable]=convert_variable
try:
    var=Variable()
    converted.clear();a,_=outcome(lambda:m.diff(var),1);serial=list(converted)
    converted.clear();b,br=outcome(lambda:m.diff(var),4)
    assert serial and a==b and converted==serial and br==0,(a,b,converted,serial,br)
finally:
    converter.pop(Variable,None)

# Native callback-bearing entries and operands stay on the caller.
import threading
caller=threading.get_ident()
class F(s.Function):
    def _eval_evalf(self,prec):
        assert threading.get_ident()==caller
        return s.Float(2,prec)
    def doit(self,**hints):
        assert threading.get_ident()==caller
        return x+1
host=s.ImmutableMatrix(6,6,[e+F(x) for e in m])
for f in (lambda:host.evalf(40,subs={x:1,y:2}),host.doit,
          lambda:m.evalf(40,subs={x:F(y),y:1})):
    a,_=outcome(f,1);b,br=outcome(f,4)
    assert a==b and br==0,(a,b,br)

# Tiny matrices and large repeated-entry matrices never launch these new plans.
for cls in (s.ImmutableMatrix,s.Matrix):
    for n in (1,2,3):
        for kind in ('evalf','doit'):
            small=build(kind,cls,n)
            f=(lambda:small.evalf(40,subs={x:1,y:2})) if kind=='evalf' else small.doit
            a,_=outcome(f,1);b,br=outcome(f,4)
            assert a==b and br==0,(n,kind,br)
repeated=s.ImmutableMatrix(20,20,[m[0]]*400)
a,_=outcome(lambda:repeated.evalf(40,subs={x:1,y:2}),1)
b,br=outcome(lambda:repeated.evalf(40,subs={x:1,y:2}),4)
assert a==b and br==0
print(json.dumps(rows))
print('PASS: classes, settings, errors, host fallback, small and duplicate matrices')
"""
    env = dict(os.environ, PYTHONHASHSEED="0", BELA_THREADS="1")
    result = subprocess.run(
        [sys.executable, "-c", code],
        cwd=root,
        env=env,
        capture_output=True,
        text=True,
        check=False,
        timeout=240,
    )
    assert result.returncode == 0, result.stdout + result.stderr
    assert "PASS:" in result.stdout
