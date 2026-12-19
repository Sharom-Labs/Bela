"""Scalar deep-stage sibling maps: fresh pool, ordering and host-state fallback."""

import os
import subprocess
import sys

CODE = r"""
import threading
import sympy_bela.sympy as s
from sympy_bela import _parallel
from sympy_bela._engine import set_num_threads, get_num_threads
from sympy_bela.sympy.core.cache import clear_cache
from sympy_bela.sympy.core.parameters import evaluate, distribute

assert get_num_threads() == 1

def build(n=12, degree=8, shared=False, dummies=False):
    terms=[]
    for j in range(n):
        z=(s.Dummy if dummies else s.Symbol)(f"subexpr_z{0 if shared else j}", positive=True)
        p=sum((k+j+1)*z**k for k in range(degree+1))
        g=sum(z**k for k in range(5))
        terms.append(s.atan(s.expand(p*g)/s.expand((z+j+2)*g)))
    return s.Add(*terms)

def outcome(e, threads, **opts):
    clear_cache()
    before=_parallel._par_regions_run()
    with set_num_threads(threads):
        d0=s.Dummy().dummy_index
        try:
            r=s.simplify(e, **opts)
            value=('ok', type(r).__name__, s.srepr(r))
        except Exception as exc:
            value=('error', type(exc).__name__, str(exc))
        delta=s.Dummy().dummy_index-d0
    return value, _parallel._par_regions_run()-before, delta

e=build()
for opts in ({}, {'ratio':s.oo,'doit':False,'rational':True}, {'inverse':True,'ratio':1.0}):
    a,ar,ad=outcome(e,1,**opts);b,br,bd=outcome(e,4,**opts)
    assert a[0]=='ok' and a==b,(opts,a,b)
    assert ar==0 and br>=1,(opts,ar,br)
    assert ad==bd,(opts,ad,bd)

# Pre-existing Dummies can leave the worker unchanged; newly allocated public
# indices after the call must still match the serial delta.
d=build(dummies=True)
a,_,ad=outcome(d,1);b,br,bd=outcome(d,4)
assert a==b and ad==bd and br>=1,(a,b,ad,bd,br)

for cm in (evaluate, distribute):
    with cm(False):
        a,_,ad=outcome(e,1);b,_,bd=outcome(e,4)
        assert a==b and ad==bd,(cm,a,b,ad,bd)

for small in (build(n=1),build(n=3),sum(s.atan(s.Symbol(f'small{i}')+i) for i in range(12))):
    a,ar,ad=outcome(small,1);b,br,bd=outcome(small,4)
    assert a==b and ar==br==0 and ad==bd,(a,b,ar,br)
shared=build(shared=True)
a,_,_=outcome(shared,1);b,br,_=outcome(shared,4)
assert a==b and br==0
nested=s.Add(*(s.atan(s.log(t.args[0])) for t in e.args))
a,_,_=outcome(nested,1);b,br,_=outcome(nested,4)
assert a==b and br==0

# Measures are never moved, even when marked pure; keep their exact trace.
caller=threading.get_ident()
for pure in (False, True):
    traces=[]
    for threads in (1,4):
        trace=[]
        def measure(expr):
            assert threading.get_ident()==caller
            trace.append(s.srepr(expr))
            return s.count_ops(expr)
        if pure:
            measure.__bela_pure__=True
        r,regions,_=outcome(e,threads,measure=measure)
        assert regions==0
        traces.append((r,trace))
    assert traces[0]==traces[1],pure

# User functions can observe every simplify call; retain caller-thread order.
trace=[]
class Observed(s.Function):
    def _eval_simplify(self, **kwargs):
        assert threading.get_ident()==caller
        trace.append(s.srepr(self))
        return self
host=s.Add(*(Observed(t.args[0]) for t in e.args))
trace.clear();a,_,_=outcome(host,1);ta=list(trace)
trace.clear();b,br,_=outcome(host,4)
assert a==b and ta==trace and br==0,(a,b,ta,trace,br)
for opts in ({'ratio':None},{'measure':None}):
    a,_,_=outcome(e,1,**opts);b,br,_=outcome(e,4,**opts)
    assert a==b and br==0,(opts,a,b,br)
print('PASS: scalar sibling regions, exact outputs, settings, Dummy counters and host traces')
"""


def test_fresh_scalar_simplify_subexpr():
    env = {k: v for k, v in os.environ.items() if k != "BELA_THREADS"}
    result = subprocess.run(
        [sys.executable, "-c", CODE],
        env=env,
        text=True,
        capture_output=True,
        check=False,
        timeout=180,
    )
    assert result.returncode == 0, result.stdout + result.stderr
    assert "PASS:" in result.stdout
