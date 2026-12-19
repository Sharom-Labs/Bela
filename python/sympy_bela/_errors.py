"""Errors of the native API that say "couldn't do it" or name a domain
violation, as the design document names them. Each is a ``ValueError``, so
code that caught the plain error before keeps working. The engine raises
them with the message and, where there is one, the partial result."""


class _WithPartialResult(ValueError):
    def __init__(self, message="", partial_result=None):
        super().__init__(message)
        self.partial_result = partial_result


class SolutionNotFound(_WithPartialResult):
    """A search or solver could not produce an answer (for example
    ``find_root`` could not certify a root, or proved there is none).
    ``partial_result`` holds the best enclosure found, or None."""


class NotCertified(_WithPartialResult):
    """``numeric()`` could not certify the requested digits.
    ``partial_result`` holds a value with the digits that were certified (or
    a bound on its size), or None when nothing was computed."""


class UndecidableComparison(ValueError):
    """A comparison could not be decided: the enclosures of two certified
    numbers overlap."""


class OutsideDomainError(ValueError):
    """A function was evaluated outside its ``domain``."""
