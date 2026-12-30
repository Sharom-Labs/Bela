"""Variables of SageMath, symbols of Bela, and what is assumed about them."""

import operator
from contextlib import contextmanager

import sage.all as sage
from sage.structure.element import Expression

from sympy_bela import sympy as bela
from sympy_bela.sage._errors import ConversionError

# The words of `assume(x, "word")` that Bela knows by the same name.
_WORDS = frozenset(
    ("integer", "even", "odd", "rational", "irrational", "real", "imaginary")
)
_WHOLE = ("integer", "even", "odd")
_MIRRORED = {
    operator.lt: operator.gt,
    operator.le: operator.ge,
    operator.gt: operator.lt,
    operator.ge: operator.le,
    operator.eq: operator.eq,
    operator.ne: operator.ne,
}
RELATIONS = frozenset(_MIRRORED)


def is_expression(obj):
    return isinstance(obj, Expression)


def is_variable(obj):
    return is_expression(obj) and obj.is_symbol()


def variable(name):
    """SageMath's variable of this name."""
    try:
        made = sage.SR.var(name)
    except ValueError:
        made = None
    if not is_variable(made) or str(made) != name:
        raise ConversionError(f"SageMath has no variable with the name {name!r}")
    return made


def _sign_fact(relation, bound):
    """What `x relation bound` says about the sign of x."""
    if relation is operator.ne:
        return {"zero": False} if bound.is_zero else {}
    facts = {"real": True}
    if relation is operator.eq:
        if bound.is_positive:
            facts["positive"] = True
        elif bound.is_negative:
            facts["negative"] = True
    elif relation in (operator.gt, operator.ge):
        if bound.is_positive or (bound.is_zero and relation is operator.gt):
            facts["positive"] = True
        elif bound.is_zero:
            facts["nonnegative"] = True
    elif bound.is_negative or (bound.is_zero and relation is operator.lt):
        facts["negative"] = True
    elif bound.is_zero:
        facts["nonpositive"] = True
    return facts


def step_facts(start, end):
    """What is known about the variable of a sum or a product.

    `assume(k > 0)` is about another `k` than that of a sum from -3 to 3. The
    variable is an integer if an endpoint is one. An endpoint that isn't known
    is taken for one.
    """
    for end_ in (start, end):
        if not end_.is_infinite:
            return {} if end_.is_integer is False else {"integer": True}
    return {"integer": True}


def approach_facts(point, facts):
    """What a variable keeps of `facts` that comes close to a point.

    Only at infinity, it can stay an integer.
    """
    if not point.is_infinite:
        return {}
    return {word: True for word in _WHOLE if facts.get(word)}


class Assumptions:
    """The assumptions of the session that concern a single variable.

    `facts` has the keywords of `Symbol` for each name. `bounds` has the
    relations with a real number, as pairs of an operator and the number, and
    `sizes` those of the absolute value.
    """

    def __init__(self):
        self.facts = {}
        self.bounds = {}
        self.sizes = {}
        for item in sage.assumptions():
            if is_expression(item):
                self._relation(item)
            else:
                self._declaration(item)

    def _declaration(self, item):
        name, _, word = str(item).partition(" is ")
        if word in _WORDS:
            self.facts.setdefault(name, {})[word] = True

    def _relation(self, item):
        relation = item.operator()
        if relation not in RELATIONS:
            return
        left, right = item.operands()
        if right.variables() and not left.variables():
            left, right, relation = right, left, _MIRRORED[relation]
        if right.variables() or len(left.variables()) != 1:
            return
        [subject] = left.variables()
        size = not is_variable(left)
        if size and not (left - subject.abs()).is_zero():
            return
        from sympy_bela.sage._to_bela import Converter

        try:
            bound = Converter({}).convert(right)
        except (ConversionError, TypeError):
            return
        if not bound.is_extended_real:
            return
        name = str(subject)
        if size:
            self.sizes.setdefault(name, []).append((relation, bound))
            return
        self.facts.setdefault(name, {}).update(_sign_fact(relation, bound))
        self.bounds.setdefault(name, []).append((relation, bound))


class Names:
    """The symbols of one computation, in both directions."""

    def __init__(self, facts=None):
        self._facts = facts or {}
        self._bound = {}
        self._scopes = [{}]
        self._symbols = {}
        self._variables = {}
        self._functions = {}
        self._fresh = {}

    def symbol(self, variable_, extra=None):
        """Bela's symbol for a variable. The first call decides its facts."""
        name = str(variable_)
        inner = self._scopes[-1].get(name)
        if inner is not None:
            return inner
        symbol = self._symbols.get(name)
        if symbol is None:
            facts = dict(self._facts.get(name, {}))
            facts.update(extra or {})
            try:
                symbol = bela.Symbol(name, **facts)
            except Exception as error:
                raise ValueError(
                    f"the assumptions about {name} contradict each other"
                ) from error
            self._symbols[name] = symbol
            self._variables[name] = variable_
        return symbol

    def facts(self, variable_):
        """What is assumed about a variable."""
        return self._facts.get(str(variable_), {})

    @contextmanager
    def binding(self, variable_, facts):
        """The symbol of a bound variable, which `symbol` gives meanwhile.

        Nothing but `facts` is known about it.
        """
        name = str(variable_)
        symbol = bela.Symbol(name, **facts)
        self._bound[symbol] = variable_
        self._scopes.append(self._scopes[-1] | {name: symbol})
        try:
            yield symbol
        finally:
            self._scopes.pop()

    def function(self, function_):
        name = function_.name()
        known = self._functions.setdefault(name, function_)
        if known != function_:
            raise ConversionError(f"two different functions have the name {name}")
        return bela.Function(name)

    def function_back(self, name):
        found = self._functions.get(name)
        if found is None:
            found = self._functions[name] = sage.function(name)
        return found

    def variable(self, symbol):
        """The variable for a symbol, a new one for each `Dummy`."""
        if isinstance(symbol, bela.Dummy):
            if symbol not in self._fresh:
                self._fresh[symbol] = self.fresh(symbol.name.strip("_"))
            return self._fresh[symbol]
        if symbol in self._bound:
            return self._bound[symbol]
        name = symbol.name
        if self._symbols.setdefault(name, symbol) != symbol:
            raise ConversionError(
                f"two different symbols have the name {name}, "
                "and SageMath has only one variable of a name"
            )
        if name not in self._variables:
            self._variables[name] = variable(name)
        return self._variables[name]

    def unused(self, symbol):
        """A variable for a polynomial whose roots are meant.

        SageMath counts it among the variables of the whole expression, so it
        must be none that means something there.
        """
        preferred = symbol.name if symbol.is_Symbol else "x"
        for name in (preferred, "x", "t", "z", "w"):
            if name not in self._symbols and name.isidentifier():
                return variable(name)
        return self.fresh("x")

    def is_free(self, symbol):
        """Whether the symbol stands only for a variable that is not bound."""
        return symbol not in self._bound and self._symbols.get(symbol.name) == symbol

    def fresh(self, stem="k"):
        """A variable that nothing in this session has used so far."""
        if not (stem.isidentifier() and stem.isascii()):
            stem = "x"
        assumed = {str(v) for a in sage.assumptions() for v in _variables_of(a)}
        while True:
            _COUNTERS[stem] = number = _COUNTERS.get(stem, 0) + 1
            name = f"{stem}_{number}"
            if name not in self._symbols and name not in assumed:
                break
        return sage.SR.var(name)


_COUNTERS = {}


def _variables_of(assumption):
    if is_expression(assumption):
        return assumption.variables()
    return (str(assumption).partition(" is ")[0],)
