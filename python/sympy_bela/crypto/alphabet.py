"""The cipher alphabets and the warning of a non-invertible cipher."""

import string
import warnings

__all__ = ["NonInvertibleCipherWarning", "bifid5", "bifid6", "bifid10"]


class NonInvertibleCipherWarning(RuntimeWarning):
    """A warning raised if the cipher is not invertible."""

    def __init__(self, msg):
        self.fullMessage = msg

    def __str__(self):
        return "\n\t" + self.fullMessage

    def warn(self, stacklevel=3):
        warnings.warn(self, stacklevel=stacklevel)


bifid5 = string.ascii_uppercase.replace("J", "")
bifid6 = string.ascii_uppercase + string.digits
bifid10 = string.printable
