"""Tools for setting up printing in interactive sessions."""

import builtins
import sys
from io import BytesIO

from sympy_bela._print_helpers import Printable
from sympy_bela.printing.latex import latex as default_latex

# Used by the doctester to override the default for no_global.
NO_GLOBAL = False

PRINTING_HOOKS = ("_latex", "_sympystr", "_pretty", "_sympyrepr")
BUILTIN_TYPES = (list, tuple, set, frozenset)
# Printable is our own type, handled through its methods instead.
PRINTABLE_TYPES = [float, tuple, list, set, frozenset, dict, int]
# Printable classes that define __repr__ themselves in bela but inherit it
# in SymPy (tests/py/interactive/test_ipython_formatting.py keeps it whole).
REPR_OWNERS = (
    ("sympy.matrices.matrixbase", "MatrixBase"),
    ("sympy.physics.vector.vector", "Vector"),
    ("sympy.polys.fields", "FracField"),
    ("sympy.polys.fields", "FracElement"),
    ("sympy.polys.rings", "PolyRing"),
    ("sympy.polys.rings", "PolyElement"),
    ("sympy.polys.polytools", "Poly"),
    ("sympy.polys.polytools", "PurePoly"),
    ("sympy.tensor.array.mutable_ndim_array", "MutableNDimArray"),
)


def _init_python_printing(stringify_func, **settings):
    """Set up printing for the Python interpreter."""

    def _displayhook(arg):
        """Print with stringify_func, keeping ``_`` as in the default hook."""
        if arg is not None:
            builtins._ = None
            print(stringify_func(arg, **settings))
            builtins._ = arg

    sys.displayhook = _displayhook


def _make_can_print(print_builtin):
    """Return a predicate for objects our printers know how to display."""
    from sympy_bela.core import Basic

    def _can_print(o):
        try:
            if isinstance(o, BUILTIN_TYPES):
                # A custom subclass with its own str or repr prints itself.
                if type(o).__str__ not in (i.__str__ for i in BUILTIN_TYPES) or type(
                    o
                ).__repr__ not in (i.__repr__ for i in BUILTIN_TYPES):
                    return False
                return all(_can_print(i) for i in o)
            if isinstance(o, dict):
                return all(_can_print(i) and _can_print(o[i]) for i in o)
            if isinstance(o, bool):
                return False
            if isinstance(o, (Printable, Basic)):
                return True
            if any(hasattr(o, hook) for hook in PRINTING_HOOKS):
                return True
            return isinstance(o, (float, int)) and print_builtin
        except RecursionError:
            return False

    return _can_print


def _init_ipython_printing(
    ip,
    stringify_func,
    use_latex,
    euler,
    forecolor,
    backcolor,
    fontsize,
    latex_mode,
    print_builtin,
    latex_printer,
    scale,
    **settings,
):
    """Set up printing for IPython and Jupyter."""
    import IPython.lib.pretty

    try:
        from IPython.lib.latextools import latex_to_png
    except ImportError:
        latex_to_png = None

    if forecolor is None:
        color = ip.colors.lower()
        forecolor = {"lightbg": "Black", "linux": "White"}.get(color, "Gray")
    extra_preamble = f"\n\\special{{color {forecolor}}}" if use_latex == "svg" else ""
    resolution = round(150 * scale)
    dvioptions = (
        f"-T tight -D {resolution} -bg {backcolor} -fg {forecolor} -O 0cm,0cm".split()
    )
    dvioptions_svg = ["--no-fonts", f"--scale={150 / 72 * scale}"]
    latex = latex_printer or default_latex
    _can_print = _make_can_print(print_builtin)

    def _preview(o, output, options):
        from sympy_bela.printing.preview import preview

        exprbuffer = BytesIO()
        preview(
            o,
            output=output,
            viewer="BytesIO",
            euler=euler,
            outputbuffer=exprbuffer,
            extra_preamble=extra_preamble,
            dvioptions=options,
            fontsize=fontsize,
        )
        return exprbuffer.getvalue()

    def _matplotlib_wrapper(o):
        # mathtext can't render LaTeX environments such as array or matrix.
        if latex_to_png is None:
            return None
        try:
            try:
                return latex_to_png(o, color=forecolor, scale=scale)
            except TypeError:  # old IPython without color and scale
                return latex_to_png(o)
        except ValueError:
            return None

    def _latex_source(o, mode=latex_mode):
        s = latex(o, mode=mode, **settings)
        if mode == "plain":
            s = f"$\\displaystyle {s}$"
        return s

    def _print_plain(arg, p, cycle):
        """IPython text/plain printer."""
        if _can_print(arg):
            p.text(stringify_func(arg))
        else:
            p.text(IPython.lib.pretty.pretty(arg))

    def _print_latex_png(o):
        """Render with external LaTeX, falling back to matplotlib."""
        if _can_print(o):
            s = _latex_source(o)
            try:
                return _preview(s, "png", dvioptions)
            except (RuntimeError, ImportError):
                if latex_mode != "inline":
                    s = latex(o, mode="inline", **settings)
                return _matplotlib_wrapper(s)
        return None

    def _print_latex_svg(o):
        """Render with external LaTeX to SVG."""
        if _can_print(o):
            try:
                return _preview(_latex_source(o), "svg", dvioptions_svg).decode("utf-8")
            except (RuntimeError, ImportError):
                return None
        return None

    def _print_latex_matplotlib(o):
        """Render with matplotlib's mathtext."""
        if _can_print(o):
            return _matplotlib_wrapper(latex(o, mode="inline", **settings))
        return None

    def _print_latex_text(o):
        """LaTeX source for MathJax."""
        if _can_print(o):
            return _latex_source(o)
        return None

    formatters = ip.display_formatter.formatters
    plaintext_formatter = formatters["text/plain"]
    # IPython stops its MRO walk at a class-owned __repr__. Native Basic
    # supplies that before Printable, unlike SymPy's pure-Python hierarchy.
    from sympy_bela.core import Basic

    for cls in [*PRINTABLE_TYPES, Basic, Printable]:
        plaintext_formatter.for_type(cls, _print_plain)
    # The same walk stops at these bela classes' own __repr__ (SymPy's
    # inherit Printable's); by name, so not-yet-imported modules count too.
    for module, name in REPR_OWNERS:
        plaintext_formatter.for_type_by_name(module, name, _print_plain)

    def _install(mime, attr, printer):
        formatter = formatters[mime]
        for cls in PRINTABLE_TYPES:
            if printer is None:
                formatter.type_printers.pop(cls, None)
            else:
                formatter.for_type(cls, printer)
        setattr(Printable, attr, printer or Printable._repr_disabled)

    _install(
        "image/svg+xml", "_repr_svg_", _print_latex_svg if use_latex == "svg" else None
    )
    png = {True: _print_latex_png, "png": _print_latex_png}
    png["matplotlib"] = _print_latex_matplotlib
    _install("image/png", "_repr_png_", png.get(use_latex))
    mathjax = use_latex in (True, "mathjax")
    _install("text/latex", "_repr_latex_", _print_latex_text if mathjax else None)


def _is_ipython(shell):
    """Is a shell instance an IPython shell?"""
    if "IPython" not in sys.modules:
        return False
    try:
        from IPython.core.interactiveshell import InteractiveShell
    except ImportError:
        return False
    return isinstance(shell, InteractiveShell)


def _in_ipython_frontend(ip):
    """True in the qtconsole or notebook (not a terminal console)."""
    try:
        from code import InteractiveConsole

        from IPython.terminal.interactiveshell import TerminalInteractiveShell
    except ImportError:
        return False
    return not isinstance(
        ip, (InteractiveConsole, TerminalInteractiveShell)
    ) and "ipython-console" not in "".join(sys.argv)


def init_printing(
    pretty_print=True,
    order=None,
    use_unicode=None,
    use_latex=None,
    wrap_line=None,
    num_columns=None,
    no_global=False,
    ip=None,
    euler=False,
    forecolor=None,
    backcolor="Transparent",
    fontsize="10pt",
    latex_mode="plain",
    print_builtin=True,
    str_printer=None,
    pretty_printer=None,
    latex_printer=None,
    scale=1.0,
    **settings,
):
    """Initialize the pretty-printer used by the interactive shell."""
    from sympy_bela.printing.printer import Printer

    if pretty_print:
        if pretty_printer is not None:
            stringify_func = pretty_printer
        else:
            from sympy_bela.printing import pretty as stringify_func
    elif str_printer is not None:
        stringify_func = str_printer
    else:
        from sympy_bela.printing import sstrrepr as stringify_func

    # Even if ip is not passed, double check that we're not in IPython.
    in_ipython = False
    if ip is None:
        try:
            ip = get_ipython()
        except NameError:
            pass
        else:
            in_ipython = ip is not None
    if ip and not in_ipython:
        in_ipython = _is_ipython(ip)

    if in_ipython and pretty_print and _in_ipython_frontend(ip):
        if use_unicode is None:
            use_unicode = True
        if use_latex is None:
            use_latex = True

    if not NO_GLOBAL and not no_global:
        Printer.set_global_settings(
            order=order,
            use_unicode=use_unicode,
            wrap_line=wrap_line,
            num_columns=num_columns,
        )
    else:
        _stringify_func = stringify_func
        if pretty_print:

            def stringify_func(expr, **settings):
                return _stringify_func(
                    expr,
                    order=order,
                    use_unicode=use_unicode,
                    wrap_line=wrap_line,
                    num_columns=num_columns,
                    **settings,
                )
        else:

            def stringify_func(expr, **settings):
                return _stringify_func(expr, order=order, **settings)

    if in_ipython:
        settings.pop("mode", None)  # IPython printing can't set the mode
        _init_ipython_printing(
            ip,
            stringify_func,
            use_latex,
            euler,
            forecolor,
            backcolor,
            fontsize,
            latex_mode,
            print_builtin,
            latex_printer,
            scale,
            **settings,
        )
    else:
        _init_python_printing(stringify_func, **settings)
