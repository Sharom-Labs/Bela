"""Python DOM types used when a SymPy MathML printer is instantiated."""

from xml.dom.minidom import Document, Text

__all__ = ["Document", "Text"]


class _RawText(Text):
    """A text node written as it is (not escaped)."""

    __module__ = "sympy_bela.printing.mathml"

    def writexml(self, writer, indent="", addindent="", newl=""):
        if self.data:
            writer.write(f"{indent}{self.data}{newl}")
