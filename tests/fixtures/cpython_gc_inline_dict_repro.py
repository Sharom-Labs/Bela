"""CPython 3.13 / 3.14.0: the cyclic GC clears the attribute values of an
object's materialized ``__dict__`` while the dict is still in use.

An instance of a plain class stores its attributes inline in the object;
``obj.__dict__`` materializes a dict that shares those inline values. The
dict's ``tp_traverse`` doesn't report values the object owns (the object
does), so the collector finds the object and its attribute values
unreachable even though the dict, which still refers to them, is reachable:
it clears them (the list is emptied) and they survive only as cleared
husks.

Expected (3.12.12, 3.14.7, 3.15.0a7): 3.x {'lst': [1, 2, 3], 'self': <C>}
Buggy (3.13.3, 3.14.0):               3.x {'lst': [], 'self': <C>}

bela kept such dicts (in a native map, invisible to the GC) as the
attributes of a node, so a later object of an equal node got cleared
attributes. Run: python -I tests/fixtures/cpython_gc_inline_dict_repro.py
"""

import gc
import sys


class C:
    pass


a = C()
d = a.__dict__  # materialized: shares a's inline values
a.lst = [1, 2, 3]
a.self = a  # a cycle through the attributes
del a
gc.collect()
print(sys.version.split()[0], dict(d))
