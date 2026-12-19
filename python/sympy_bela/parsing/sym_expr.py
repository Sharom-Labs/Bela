"""SymPy's expression container for the optional C and Fortran parsers.

bela does not ship either parser. Importing this module and constructing
an empty container work without those backends.
"""

from sympy_bela.printing import ccode, fcode, pycode


class SymPyExpression:
    """Hold a list of parsed expressions and render them as source code."""

    def __init__(self, source_code=None, mode=None):
        if not (mode or source_code):
            self._expr = []
        elif not mode:
            raise ValueError("Please specify a mode for conversion")
        elif not source_code:
            raise ValueError("Source code not present")
        else:
            self._require_parser(
                mode, "Parser for specified language is not implemented"
            )

    @staticmethod
    def _require_parser(mode, unknown_language):
        match mode.lower():
            case "c":
                raise ImportError("Clang is not installed, cannot parse C code")
            case "f":
                raise ImportError(
                    "LFortran is not installed, cannot parse Fortran code"
                )
            case _:
                raise NotImplementedError(unknown_language)

    def convert_to_expr(self, src_code, mode):
        """Request C or Fortran parsing; their backends are not available."""
        self._require_parser(
            mode, "Parser for specified language has not been implemented"
        )

    def return_expr(self):
        """Return the expression list."""
        return self._expr

    def convert_to_python(self):
        """Return one Python source string per expression."""
        return [pycode(expr) for expr in self._expr]

    def convert_to_c(self):
        """Return one C source string per expression."""
        return [ccode(expr) for expr in self._expr]

    def convert_to_fortran(self):
        """Return one Fortran source string per expression."""
        return [fcode(expr) for expr in self._expr]
