"""Use bela for subsequent SymPy imports in this process.

Import this before anything imports SymPy. Missing compatibility modules
raise ``ImportError``; installed SymPy modules are never used as a fallback.

A successful import sets ``BELA_AUTO=1`` in this process. Python children
that inherit it and start with site initialization (including spawn and
forkserver workers started afterward) redirect the first SymPy import to
bela without loading its extension during interpreter startup. Remove ``BELA_AUTO`` from a child's environment to use real
SymPy, or set it before starting Python to opt in from startup.
"""

import os as _os

from sympy_bela._sympy_alias import install_auto as _install_auto

_install_auto()
_os.environ["BELA_AUTO"] = "1"
del _install_auto, _os
