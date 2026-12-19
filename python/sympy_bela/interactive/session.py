"""Tools for setting up interactive sessions."""

import os
import sys

from sympy_bela.interactive.printing import init_printing

preexec_source = """\
from sympy_bela.sympy import *
x, y, z, t = symbols('x y z t')
k, m, n = symbols('k m n', integer=True)
f, g, h = symbols('f g h', cls=Function)
init_printing()
"""

verbose_message = """\
These commands were executed:
%(source)s
Documentation can be found at https://docs.sympy.org/%(version)s
"""

no_ipython = """\
Could not locate IPython. Having IPython installed is greatly recommended.
See http://ipython.scipy.org for more details. If you use Debian/Ubuntu,
just install the 'ipython' package and start isympy again.
"""


def _make_message(ipython=True, quiet=False, source=None):
    """Create a banner for an interactive session."""
    from sympy_bela import __version__

    if quiet:
        return ""
    python_version = ".".join(map(str, sys.version_info[:3]))
    shell_name = "IPython" if ipython else "Python"
    info = ["ground types: python"]
    cache = os.getenv("SYMPY_USE_CACHE")
    if cache is not None and cache.lower() == "no":
        info.append("cache: off")
    from sympy_bela.utilities.misc import ARCH as arch

    message = (
        f"{shell_name} console for SymPy {__version__} "
        f"(Python {python_version}-{arch}) ({', '.join(info)})\n"
    )

    if source is None:
        source = preexec_source
    _source = ""
    for line in source.split("\n")[:-1]:
        _source += "\n" if not line else ">>> " + line + "\n"
    doc_version = "dev" if "dev" in __version__ else f"{__version__}/"
    message += "\n" + verbose_message % {"source": _source, "version": doc_version}
    return message


def int_to_Integer(s):
    """Wrap integer literals with Integer.

    >>> from sympy_bela.interactive.session import int_to_Integer
    >>> int_to_Integer("1 + 2.2 + 0x3 + 40")
    'Integer (1 )+2.2 +Integer (0x3 )+Integer (40 )'
    """
    from io import StringIO
    from tokenize import NAME, NUMBER, OP, generate_tokens, untokenize

    def _is_int(num):
        return not ("." in num or "j" in num.lower() or "e" in num.lower())

    result = []
    for toknum, tokval, _, _, _ in generate_tokens(StringIO(s).readline):
        if toknum == NUMBER and _is_int(tokval):
            result.extend([(NAME, "Integer"), (OP, "("), (NUMBER, tokval), (OP, ")")])
        else:
            result.append((toknum, tokval))
    return untokenize(result)


def enable_automatic_int_sympification(shell):
    """Allow IPython to automatically convert integer literals to Integer."""
    import ast

    old_run_cell = shell.run_cell

    def my_run_cell(cell, *args, **kwargs):
        # Check for syntax errors first so they show the original input.
        try:
            ast.parse(cell)
        except SyntaxError:
            pass
        else:
            cell = int_to_Integer(cell)
        return old_run_cell(cell, *args, **kwargs)

    shell.run_cell = my_run_cell


def enable_automatic_symbols(shell):
    """Allow IPython to automatically create symbols (``isympy -a``)."""
    import re

    re_nameerror = re.compile(
        "name '(?P<symbol>[A-Za-z_][A-Za-z0-9_]*)' is not defined"
    )

    def _handler(self, etype, value, tb, tb_offset=None):
        """Handle NameError by defining the symbol and rerunning the cell."""
        if etype is NameError and tb.tb_next and not tb.tb_next.tb_next:
            match = re_nameerror.match(str(value))
            if match is not None:
                symbol = match.group("symbol")
                self.run_cell(f"{symbol} = Symbol('{symbol}')", store_history=False)
                try:
                    code = self.user_ns["In"][-1]
                except (KeyError, IndexError):
                    pass
                else:
                    self.run_cell(code, store_history=False)
                    return
                finally:
                    self.run_cell(f"del {symbol}", store_history=False)
        stb = self.InteractiveTB.structured_traceback(
            etype, value, tb, tb_offset=tb_offset
        )
        self._showtraceback(etype, value, stb)
        return

    shell.set_custom_exc((NameError,), _handler)


def init_ipython_session(
    shell=None,
    argv=[],  # noqa: B006
    auto_symbols=False,
    auto_int_to_Integer=False,
):
    """Construct a new IPython session."""
    if not shell:
        from IPython.terminal import ipapp

        app = ipapp.TerminalIPythonApp()
        app.display_banner = False
        app.initialize(list(argv))
        shell = app.shell
    if auto_symbols:
        enable_automatic_symbols(shell)
    if auto_int_to_Integer:
        enable_automatic_int_sympification(shell)
    return shell


def init_python_session():
    """Construct a new Python session."""
    from code import InteractiveConsole

    class SymPyConsole(InteractiveConsole):
        """An interactive console with readline support."""

        def __init__(self):
            ns_locals = {}
            InteractiveConsole.__init__(self, locals=ns_locals)
            try:
                import readline
                import rlcompleter
            except ImportError:
                return
            import atexit

            readline.set_completer(rlcompleter.Completer(ns_locals).complete)
            readline.parse_and_bind("tab: complete")
            if hasattr(readline, "read_history_file"):
                history = os.path.join(os.path.expanduser("~"), ".sympy-history")
                try:
                    readline.read_history_file(history)
                except OSError:
                    pass
                atexit.register(readline.write_history_file, history)

    return SymPyConsole()


def init_session(
    ipython=None,
    pretty_print=True,
    order=None,
    use_unicode=None,
    use_latex=None,
    quiet=False,
    auto_symbols=False,
    auto_int_to_Integer=False,
    str_printer=None,
    pretty_printer=None,
    latex_printer=None,
    argv=[],  # noqa: B006
):
    """Initialize an embedded IPython or Python session."""
    in_ipython = False
    ip = None
    if ipython is not False:
        try:
            import IPython  # noqa: F401
        except ImportError:
            if ipython is True:
                raise RuntimeError("IPython is not available on this system") from None
        else:
            try:
                from IPython import get_ipython

                ip = get_ipython()
            except ImportError:
                ip = None
        in_ipython = bool(ip)
        if ipython is None:
            ipython = in_ipython

    if ipython is False:
        ip = init_python_session()
        mainloop = ip.interact
    else:
        ip = init_ipython_session(
            ip,
            argv=argv,
            auto_symbols=auto_symbols,
            auto_int_to_Integer=auto_int_to_Integer,
        )
        # runsource is gone; run_cell's second arg is store_history.
        ip.runsource = lambda src, symbol="exec": ip.run_cell(src, False)
        try:
            ip.enable_pylab(import_all=False)
        except Exception:  # noqa: BLE001, S110 - matplotlib or display may be missing
            pass
        if not in_ipython:
            mainloop = ip.mainloop

    if auto_symbols and not ipython:
        raise RuntimeError(
            "automatic construction of symbols is possible only in IPython 0.11 or above"
        )
    if auto_int_to_Integer and not ipython:
        raise RuntimeError(
            "automatic int to Integer transformation is possible only in IPython 0.11 or above"
        )

    ip.runsource(preexec_source, symbol="exec")
    init_printing(
        pretty_print=pretty_print,
        order=order,
        use_unicode=use_unicode,
        use_latex=use_latex,
        ip=ip,
        str_printer=str_printer,
        pretty_printer=pretty_printer,
        latex_printer=latex_printer,
    )

    message = _make_message(ipython, quiet, preexec_source)
    print(message)
    if not in_ipython:
        mainloop()
        sys.exit("Exiting ...")
    else:
        import atexit

        atexit.register(lambda: print("Exiting ...\n"))
