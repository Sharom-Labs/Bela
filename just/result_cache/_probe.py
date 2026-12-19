"""In-process probe: would a result cache keyed on the input pay off?

Wraps the public entry points of `sympy_bela.sympy` and `sympy_bela` (module
functions, and the public methods of `Basic`, `MatrixBase` and the classes
they mix in) and records one row per call made from user code. A depth
counter and the caller's file keep nested calls between our own entry points
out. The engine is not touched. Standard library only: this file is copied
into the real-world sandbox.

Per call: the function, a complete key (the structural identity of every
argument via `srepr`, including symbol assumptions, Dummy indices, keyword
arguments, the content of mutable matrices at call time, and the context in
force: `evaluate`/`distribute`/`exp_is_pow`, `global_assumptions`, native
assumption scopes, polys configuration, mpmath precision), the call's retired
instructions, and a hash of its result. Harness work (keys, hashes, sizes) is
measured and reported so it can be subtracted from the CAS totals.
"""

import hashlib
import re
import sys
import threading
import types

RECORD_FIELDS = (
    "fn",
    "cell",
    "line",
    "pass",
    "key",
    "why",
    "ins",
    "wall",
    "result",
    "nodes",
    "bytes",
    "pt",
    "from_diff",
)
NODE_CAP = 200_000
HOLD_CAP = 5_000_000  # nodes of results held for the retention check
FUNCTION_TYPES = {
    "builtin_function_or_method",
    "function",
    "native_function",
    "PolynomialMethod",
    "_PrintFunction",
}
SKIP_DESCRIPTORS = (staticmethod, classmethod, property)
POLYCONFIG = (
    "USE_COLLINS_RESULTANT",
    "USE_HEU_GCD",
    "USE_IRREDUCIBLE_IN_FACTOR",
    "USE_CYCLOTOMIC_FACTOR",
    "EEZ_RESTART_IF_NEEDED",
    "EEZ_NUMBER_OF_CONFIGS",
    "EEZ_NUMBER_OF_TRIES",
    "EEZ_MODULUS_STEP",
    "GF_IRRED_METHOD",
    "GF_FACTOR_METHOD",
    "GROEBNER",
)
DUMMY = re.compile(r"dummy_index=\d+")
INTEGRATE = {"integrate", ".integrate"}
DIFF = {"diff", ".diff"}


class Unkeyable(Exception):
    pass


def _digest(text):
    return hashlib.blake2b(
        text.encode("utf-8", "surrogatepass"), digest_size=10
    ).hexdigest()


class Probe:
    def __init__(self, read, clock, emit=None, excluded=None):
        # read() -> retired instructions; excluded() -> instructions the
        # caller's CAS attribution has set aside so far (imports, numpy and
        # plotting calls), so a call's cost counts CAS work only.
        self._raw = read
        self.excluded = excluded or (lambda: 0)
        self.clock = clock
        self.emit = emit
        self.depth = 0
        self.thread = threading.get_ident()
        self.rows = []
        self.summaries = {}
        self.seen = set()
        self.summarised = set()
        self.overhead = 0
        self.passthrough = 0
        self.cell = None
        self.pass_index = 0
        self.wrapped = {}  # id(original) -> (original, wrapper)
        self.prefixes = ()
        self.patched_modules = {}
        self.diff_results = set()
        self.calibration = 0.0
        self.held = {}  # key -> first result: what an unbounded cache would keep
        self.held_nodes = 0

    def read(self):
        return self._raw() - self.excluded()

    # Installation --------------------------------------------------------
    def install(self, namespaces=()):
        import sympy_bela
        import sympy_bela.sympy as dialect

        start = self.read()
        self.prefixes = tuple(
            p for p in {sympy_bela.__file__.rsplit("/", 1)[0], __file__} if p
        )
        self._srepr = dialect.srepr
        self._basic = dialect.Basic
        from sympy_bela.sympy import MatrixBase

        self._matrix = MatrixBase
        self._context_sources()
        for module, prefix in ((dialect, ""), (sympy_bela, "sympy_bela.")):
            for name in dir(module):  # the native root loads names lazily
                if name.startswith("_"):
                    continue
                try:
                    value = getattr(module, name)
                except Exception:  # noqa: BLE001, S112
                    continue
                if isinstance(value, (type, types.ModuleType)):
                    continue
                if type(value).__name__ in FUNCTION_TYPES and callable(value):
                    wrapper = self._wrap_function(value, prefix + name)
                    if module is sympy_bela:
                        setattr(sympy_bela, name, wrapper)
        roots = [self._basic, MatrixBase]
        native = getattr(sympy_bela, "Expression", None)
        if isinstance(native, type):
            roots.append(native)
        for cls in self._classes(roots):
            self._wrap_class(cls)
        self.patch_modules(namespaces)
        self._calibrate()
        self.overhead += self.read() - start

    def _classes(self, roots):
        seen, todo = [], list(roots)
        while todo:
            cls = todo.pop()
            if cls in seen:
                continue
            seen.append(cls)
            todo.extend(cls.__subclasses__())
            todo.extend(
                c
                for c in cls.__mro__
                if c is not object
                and str(getattr(c, "__module__", "")).startswith(("sympy_bela", "sympy"))
            )
        return seen

    def _wrap_function(self, func, name):
        if id(func) in self.wrapped:
            return self.wrapped[id(func)][1]
        probe = self

        def wrapper(*args, **kwargs):
            return probe.call(name, func, args, kwargs, sys._getframe(1))

        for attr in ("__name__", "__qualname__", "__doc__", "__module__"):
            try:
                setattr(wrapper, attr, getattr(func, attr))
            except (AttributeError, TypeError):
                pass
        wrapper.__wrapped__ = func
        wrapper.__bela_probe__ = True
        self.wrapped[id(func)] = (func, wrapper)
        return wrapper

    def _wrap_class(self, cls):
        owner_name = cls.__name__
        for name, value in list(vars(cls).items()):
            if name.startswith("_") or isinstance(value, (type, *SKIP_DESCRIPTORS)):
                continue
            if getattr(value, "__bela_probe__", False) or not callable(value):
                continue
            if not hasattr(value, "__get__"):
                continue
            if id(value) in self.wrapped:
                wrapper = self.wrapped[id(value)][1]
            else:
                probe, label, desc = self, f".{name}", value  # methods: ".name"

                def wrapper(
                    self_, *args, __label=label, __desc=desc, __probe=probe, **kwargs
                ):
                    bound = __desc.__get__(self_, type(self_))
                    return __probe.call(
                        __label,
                        bound,
                        (self_, *args),
                        kwargs,
                        sys._getframe(1),
                        method=True,
                    )

                wrapper.__name__ = name
                wrapper.__qualname__ = f"{owner_name}.{name}"
                wrapper.__doc__ = getattr(value, "__doc__", None)
                wrapper.__wrapped__ = value
                wrapper.__bela_probe__ = True
                self.wrapped[id(value)] = (value, wrapper)
            try:
                setattr(cls, name, wrapper)
            except (AttributeError, TypeError):
                pass

    def patch_modules(self, namespaces=()):
        """Point every loaded module (and the user's namespaces) at the
        wrappers; repeated at each cell for modules imported since."""
        start = self.read()
        targets = []
        for name, module in list(sys.modules.items()):
            if not isinstance(module, types.ModuleType):
                continue
            if self.patched_modules.get(name) is module:
                continue
            self.patched_modules[name] = module
            try:
                targets.append(vars(module))
            except TypeError:
                continue
        targets.extend(namespaces)
        for space in targets:
            for key, value in list(space.items()):
                entry = self.wrapped.get(id(value))
                if entry is not None and entry[0] is value:
                    try:
                        space[key] = entry[1]
                    except TypeError:
                        pass
        self.overhead += self.read() - start

    def _calibrate(self):
        """Instructions of one nested pass-through, to subtract later."""
        wrapper = self._wrap_function(len, "__calibration__")
        self.depth += 1
        try:
            n = 2000
            before = self.read()
            for _ in range(n):
                wrapper(())
            after = self.read()
        finally:
            self.depth -= 1
            del self.wrapped[id(len)]
        self.passthrough -= n
        if before is not None:
            loop = self.read()
            for _ in range(n):
                len(())
            bare = self.read() - loop
            self.calibration = max(0.0, (after - before - bare) / n)

    # Context -------------------------------------------------------------
    def _context_sources(self):
        mods = sys.modules
        self._flags = []
        native = mods.get("sympy_bela._sympy_bela")
        for flag in ("evaluate", "distribute", "exp_is_pow"):
            getter = getattr(native, f"_get_{flag}", None)
            if getter is not None:
                self._flags.append(getter)
        self._assume = getattr(
            mods.get("sympy_bela.assumptions.assume"), "global_assumptions", None
        )
        self._scopes = getattr(mods.get("sympy_bela._assuming"), "_SCOPES", None)
        query = getattr(mods.get("sympy_bela.polys.polyconfig"), "query", None)
        self._polyconfig = []
        for item in POLYCONFIG:
            try:
                query(item)
            except Exception:  # noqa: BLE001, S112 - not a setting of this engine
                continue
            self._polyconfig.append(item)
        self._query = query

    def context(self):
        parts = [repr(tuple(g() for g in self._flags))]
        if self._assume is not None and len(self._assume):
            parts.append("A" + repr(sorted(self._srepr(a) for a in self._assume)))
        if self._scopes is not None:
            scopes = [s for s in self._scopes.get() if getattr(s, "entered", False)]
            if scopes:
                parts.append("S" + repr([self.key_of(s.conditions) for s in scopes]))
        if self._polyconfig:
            parts.append("P" + repr([self._query(k) for k in self._polyconfig]))
        mp = getattr(sys.modules.get("mpmath"), "mp", None)
        if mp is not None:
            parts.append(f"mp{mp.prec}")
        return ";".join(parts)

    # Keys ----------------------------------------------------------------
    def key_of(self, value, depth=0):
        if depth > 50:
            raise Unkeyable("nesting")
        if isinstance(value, self._basic):
            text = self._srepr(value)
            if hasattr(value, "domain") and hasattr(value, "gens"):
                text += f"@{value.domain!r}"  # Poly's srepr omits its domain
            return f"{type(value).__qualname__}:{text}"
        if isinstance(value, self._matrix):
            return self._srepr(value)
        if value is None or isinstance(value, (bool, int, float, complex, str, bytes)):
            return f"{type(value).__name__}:{value!r}"
        if isinstance(value, (tuple, list)):
            inner = ",".join(self.key_of(v, depth + 1) for v in value)
            return f"{type(value).__name__}({inner})"
        if isinstance(value, dict):
            items = sorted(
                f"{self.key_of(k, depth + 1)}:{self.key_of(v, depth + 1)}"
                for k, v in value.items()
            )
            return "dict{" + ",".join(items) + "}"
        if isinstance(value, (set, frozenset)):
            return (
                f"{type(value).__name__}{{"
                + ",".join(sorted(self.key_of(v, depth + 1) for v in value))
                + "}"
            )
        if isinstance(value, type):
            if issubclass(value, self._basic):
                try:
                    return "class:" + self._srepr(value)
                except Exception:  # noqa: BLE001, S110
                    pass
            module = str(getattr(value, "__module__", ""))
            if module.startswith(("sympy_bela", "sympy", "builtins")):
                return f"class:{module}.{value.__qualname__}"
            raise Unkeyable("user-class")
        module = str(getattr(type(value), "__module__", ""))
        if getattr(value, "__bela_probe__", False):
            return "fn:" + str(getattr(value, "__qualname__", ""))
        if isinstance(value, (types.FunctionType, types.MethodType)):
            raise Unkeyable("function")
        if isinstance(value, types.BuiltinFunctionType):
            return f"fn:{getattr(value, '__module__', '')}.{value.__qualname__}"
        if type(value).__name__ == "Expression" and module.startswith("sympy_bela"):
            return "Expression:" + self._srepr(value)  # repr omits assumptions
        if module == "numpy" and type(value).__name__ == "ndarray":
            # Content key: dtype, shape and data (object arrays element-wise).
            if value.dtype == object:
                return (
                    f"ndarray{value.shape}("
                    + self.key_of(value.tolist(), depth + 1)
                    + ")"
                )
            return (
                f"ndarray{value.dtype}{value.shape}:"
                + hashlib.blake2b(value.tobytes(), digest_size=16).hexdigest()
            )
        numpy_scalar = module == "numpy" and getattr(value, "shape", None) == ()
        if module.startswith(("sympy_bela", "sympy")) or numpy_scalar:
            text = repr(value)
            if " at 0x" in text:
                raise Unkeyable(type(value).__name__)
            return f"{module}.{type(value).__qualname__}:{text}"
        raise Unkeyable(type(value).__name__)

    def summary(self, value, depth=0):
        """Shape of an argument without its content (Stack Overflow code is
        CC BY-SA, so reports carry shapes, never expressions)."""
        if isinstance(value, self._basic):
            return f"{type(value).__name__}<{self.nodes(value)}>"
        if isinstance(value, self._matrix):
            return f"{type(value).__name__}{value.shape}"
        if isinstance(value, (tuple, list)) and depth < 2:
            inner = ",".join(self.summary(v, depth + 1) for v in value[:4])
            return f"{type(value).__name__}[{inner}{',...' if len(value) > 4 else ''}]"
        return type(value).__name__

    def nodes(self, value, budget=NODE_CAP):
        count, todo = 0, [value]
        while todo and count < budget:
            item = todo.pop()
            count += 1
            if isinstance(item, self._basic):
                try:
                    todo.extend(item.args)
                except Exception:  # noqa: BLE001, S110
                    pass
            elif isinstance(item, (self._matrix, tuple, list, set, frozenset)):
                todo.extend(item)
            elif isinstance(item, dict):
                todo.extend(item.keys())
                todo.extend(item.values())
        return count

    # The wrapper -----------------------------------------------------------
    def _user_caller(self, frame):
        name = frame.f_code.co_filename
        return not name.startswith(self.prefixes)

    def call(self, name, func, args, kwargs, frame, method=False):
        if (
            self.depth
            or threading.get_ident() != self.thread
            or not self._user_caller(frame)
        ):
            self.passthrough += 1
            self.depth += 1
            try:
                return func(*args[1:], **kwargs) if method else func(*args, **kwargs)
            finally:
                self.depth -= 1
        self.depth += 1
        start = self.read()
        outer = self.passthrough
        why = key = None
        try:
            payload = self.key_of((args, kwargs))
            key = _digest(f"{name}|{payload}|{self.context()}")
        except Unkeyable as exc:
            why = str(exc)
        except Exception as exc:  # noqa: BLE001 - a key we cannot build is a finding
            why = f"key-error:{type(exc).__name__}"
        from_diff = False
        if name in INTEGRATE and args:
            try:
                from_diff = _digest(self.key_of(args[0])) in self.diff_results
            except Exception:  # noqa: BLE001, S110
                pass
        self.passthrough = passthrough = outer  # harness calls are overhead, not CAS
        wall0 = self.clock()
        ins0 = self.read()
        result = raised = None
        try:
            result = func(*args[1:], **kwargs) if method else func(*args, **kwargs)
            return result
        except BaseException as exc:
            raised = exc
            raise
        finally:
            ins1 = self.read()
            wall1 = self.clock()
            inner = self.passthrough - passthrough
            self._finish(
                name,
                args,
                kwargs,
                frame,
                key,
                why,
                result,
                raised,
                ins1 - ins0,
                wall1 - wall0,
                inner,
                from_diff,
            )
            self.passthrough = passthrough + inner
            self.overhead += (ins0 - start) + (self.read() - ins1)
            self.depth -= 1

    def _finish(
        self,
        name,
        args,
        kwargs,
        frame,
        key,
        why,
        result,
        raised,
        ins,
        wall,
        pt,
        from_diff,
    ):
        result_hash = nodes = size = None
        if raised is not None:
            result_hash = _digest(f"raise:{type(raised).__name__}:{str(raised)[:500]}")
        elif result is None:
            why = why or "returns-none"
        else:
            try:
                raw = self.key_of(result)
                result_hash = _digest(DUMMY.sub("dummy_index=?", raw))
                size = len(raw)
                nodes = self.nodes(result)
                if name in DIFF:
                    self.diff_results.add(_digest(raw))
            except Unkeyable as exc:
                why = why or f"result-{exc}"
            except Exception as exc:  # noqa: BLE001
                why = why or f"result-error:{type(exc).__name__}"
        if why is not None:
            key = None
        if key is not None:
            if key in self.seen and key not in self.summarised:
                self.summarised.add(key)
                try:
                    shape = ",".join(self.summary(a) for a in args)
                    if kwargs:
                        shape += ";" + ",".join(sorted(kwargs))
                except Exception:  # noqa: BLE001
                    shape = "?"
                self.summaries[key] = f"{name}({shape})"
            elif key not in self.seen and self.held_nodes + (nodes or 0) <= HOLD_CAP:
                self.held[key] = result
                self.held_nodes += nodes or 0
            self.seen.add(key)
        line = frame.f_lineno
        where = frame.f_code.co_filename
        self.rows.append(
            [
                name,
                self.cell if self.cell is not None else where,
                line,
                self.pass_index,
                key,
                why,
                ins,
                wall,
                result_hash,
                nodes,
                size,
                pt,
                from_diff,
            ]
        )

    # Retention -------------------------------------------------------------
    def retention(self, namespaces):
        """For each held result, the nodes no live user value shares: what the
        cache alone would keep alive. Live values are everything reachable
        from the user's namespaces (containers, matrices, expression trees,
        and instance attributes a few levels down), compared by structural
        hash. Keys are assumed to be content hashes, pinning no input."""
        start = self.read()
        self.depth += 1
        try:
            live, seen, todo = (
                set(),
                set(),
                [(v, 0) for space in namespaces for v in list(space.values())],
            )
            budget = 8_000_000
            while todo and budget:
                value, level = todo.pop()
                if id(value) in seen or isinstance(
                    value, (types.ModuleType, type, types.FunctionType)
                ):
                    continue
                seen.add(id(value))
                budget -= 1
                if isinstance(value, self._basic):
                    try:
                        live.add(hash(value))
                        todo.extend((a, level) for a in value.args)
                    except Exception:  # noqa: BLE001, S110
                        pass
                elif isinstance(value, (self._matrix, tuple, list, set, frozenset)):
                    todo.extend((a, level) for a in value)
                elif isinstance(value, dict):
                    todo.extend((a, level) for a in value)
                    todo.extend((a, level) for a in value.values())
                elif level < 4 and hasattr(value, "__dict__") and not callable(value):
                    try:
                        todo.extend((a, level + 1) for a in vars(value).values())
                    except TypeError:
                        pass
            out = {}
            for key, result in self.held.items():
                own, stack = 0, [result]
                while stack and own < NODE_CAP:
                    item = stack.pop()
                    if isinstance(item, self._basic):
                        try:
                            if hash(item) in live:
                                continue
                            stack.extend(item.args)
                        except Exception:  # noqa: BLE001, S110
                            pass
                    elif isinstance(item, (self._matrix, tuple, list, set, frozenset)):
                        stack.extend(item)
                    elif isinstance(item, dict):
                        stack.extend(item.keys())
                        stack.extend(item.values())
                    own += 1
                out[key] = own
            return {"own_nodes": out, "live_hashes": len(live), "truncated": not budget}
        finally:
            self.depth -= 1
            self.overhead += self.read() - start

    # Batches ---------------------------------------------------------------
    def take(self):
        """Rows and harness cost since the last call (for one cell or test)."""
        batch = {
            "rows": self.rows,
            "summaries": self.summaries,
            "overhead": self.overhead,
            "passthrough": self.passthrough,
            "calibration": self.calibration,
        }
        self.rows, self.summaries = [], {}
        self.overhead = 0
        self.passthrough = 0
        return batch
