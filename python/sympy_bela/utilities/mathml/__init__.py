"""SymPy's ``sympy.utilities.mathml``: MathML headers and XSLT
transforms with ``lxml`` (Python plumbing).

SymPy ships three third-party stylesheets in ``sympy/utilities/mathml/data``
(``mmlctop.xsl``, ``simple_mmlctop.xsl``, ``mmltex.xsl``; copyright the
Symbolic Computation Laboratory and Vasil Yaroshevich). bela doesn't
vendor them: ``apply_xsl`` (and ``c2p``) take them from this package's
``data`` directory when present, and otherwise raise ``FileNotFoundError``;
any other stylesheet path works.
"""

import sys as _sys
from pathlib import Path

import sympy_bela._sympy_bela as _r
from sympy_bela.utilities.decorator import doctest_depends_on

__doctest_requires__ = {("apply_xsl", "c2p"): ["lxml"]}

_BUNDLED = {"simple_mmlctop.xsl", "mmlctop.xsl", "mmltex.xsl"}


add_mathml_headers = _r._native_function("add_mathml_headers", _sys.modules[__name__])


def _read_xsl(xsl):
    name = xsl.removeprefix("mathml/data/")
    if name in _BUNDLED:
        path = Path(__file__).parent / "data" / name
        if not path.exists():
            raise FileNotFoundError(
                f"the stylesheet {name} that SymPy bundles is not shipped with "
                "bela; pass the path of a copy instead"
            )
        return path.read_bytes()
    return Path(xsl).read_bytes()


@doctest_depends_on(modules=("lxml",))
def apply_xsl(mml, xsl):
    """The MathML string ``mml`` transformed by the stylesheet ``xsl`` (a
    path, or one of SymPy's ``'mathml/data/...'`` names)."""
    from lxml import etree

    parser = etree.XMLParser(resolve_entities=False)
    transform = etree.XSLT(
        etree.XML(_read_xsl(xsl), parser=parser),
        access_control=etree.XSLTAccessControl.DENY_ALL,
    )
    return str(transform(etree.XML(mml, parser=parser)))


@doctest_depends_on(modules=("lxml",))
def c2p(mml, simple=False):
    """Content MathML to presentation MathML."""
    if not mml.startswith("<math"):
        mml = add_mathml_headers(mml)
    if simple:
        return apply_xsl(mml, "mathml/data/simple_mmlctop.xsl")
    return apply_xsl(mml, "mathml/data/mmlctop.xsl")
