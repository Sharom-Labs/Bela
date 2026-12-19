"""The exceptions of the holonomic module (class shells; the Rust
algorithms raise them)."""


class BaseHolonomicError(Exception):
    def new(self, *args):
        raise NotImplementedError("abstract base class")


class NotPowerSeriesError(BaseHolonomicError):
    def __init__(self, holonomic, x0):
        self.holonomic = holonomic
        self.x0 = x0

    def __str__(self):
        return f"A Power Series does not exists for {self.holonomic} about {self.x0}."


class NotHolonomicError(BaseHolonomicError):
    def __init__(self, m):
        self.m = m

    def __str__(self):
        return self.m


class SingularityError(BaseHolonomicError):
    def __init__(self, holonomic, x0):
        self.holonomic = holonomic
        self.x0 = x0

    def __str__(self):
        return f"{self.holonomic} has a singularity at {self.x0}."


class NotHyperSeriesError(BaseHolonomicError):
    def __init__(self, holonomic, x0):
        self.holonomic = holonomic
        self.x0 = x0

    def __str__(self):
        return (
            f"Power series expansion of {self.holonomic} about {self.x0} "
            "is not hypergeometric"
        )
