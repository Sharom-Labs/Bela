"""Binding glue for native local functions; captures stay visible to Python GC."""

import keyword
from types import CellType, CodeType, FunctionType

# Cache code, never functions, globals, defaults, or captured runtime objects.
_TEMPLATES = {}


def bind(operation, captures, names, defaults, name, qualname, module, capture_names,
         self_captures=(), cell_captures=False):
    key = (tuple(names), len(defaults), name, qualname, tuple(capture_names), cell_captures)
    template = _TEMPLATES.get(key)
    if template is None:
        definition_name = name
        if name == "<lambda>":
            definition_name = "_native_lambda"
            while definition_name in (*names, *capture_names):
                definition_name += "_"
        identifiers = [
            definition_name,
            *(value.lstrip("*") for value in names),
            *capture_names,
        ]
        if any(
            not value.isidentifier() or keyword.iskeyword(value)
            for value in identifiers
        ):
            raise ValueError("invalid native function identifier")
        invoke = "_native_operation"
        while invoke in identifiers:
            invoke += "_"
        first_default = len(names) - len(defaults)
        parameters = []
        default_keys = []
        for index, parameter in enumerate(names):
            if index >= first_default:
                default_key = f"_default_{index}"
                while default_key in identifiers:
                    default_key += "_"
                default_keys.append(default_key)
                parameter += "=" + default_key
            parameters.append(parameter)
        cell_environment = "_native_cells"
        while cell_environment in (*identifiers, invoke):
            cell_environment += "_"
        environment = "(" + ", ".join(capture_names) + ",)" if capture_names else "()"
        freevars = ""
        if cell_captures:
            # Retain real closure metadata, but leave all cell-load timing to Rust.
            freevars = "        if False:\n            return " + environment + "\n"
            environment = cell_environment
        source = (
            "def _factory(" + ", ".join(capture_names) + "):\n"
            "    def " + definition_name + "(" + ", ".join(parameters) + "):\n"
            + freevars
            + "        return "
            + invoke
            + "("
            + environment
            + ", "
            + ", ".join(names)
            + ")\n"
            "    return " + definition_name + "\n"
        )
        namespace = {}
        exec(source, namespace)  # noqa: S102 - fixed template, validated identifiers
        factory = namespace["_factory"].__code__
        # Preserve the source code metadata without copying the inner code on
        # every binding. Each factory call still makes fresh closure cells.
        constants = tuple(
            value.replace(co_name=name, co_qualname=qualname)
            if isinstance(value, CodeType)
            else value
            for value in factory.co_consts
        )
        factory = factory.replace(co_consts=constants)
        code = next(value for value in constants if isinstance(value, CodeType))
        indices = tuple(capture_names.index(value) for value in code.co_freevars)
        template = (factory, code, indices, invoke, tuple(default_keys), cell_environment)
        if len(_TEMPLATES) >= 512:
            _TEMPLATES.clear()
        _TEMPLATES[key] = template
    factory, code, indices, invoke, default_keys, cell_environment = template
    namespace = {invoke: operation, "__builtins__": __builtins__}
    namespace.update(zip(default_keys, defaults, strict=True))
    captures = tuple(captures)
    if len(captures) != len(capture_names):
        # Keep Python's original factory argument errors for invalid transport.
        return FunctionType(factory, namespace)(*captures)
    cells = tuple(CellType(captures[index]) for index in indices) if indices else None
    function = FunctionType(code, namespace, name, tuple(defaults) or None, cells)
    if cell_captures:
        namespace[cell_environment] = tuple(cells[indices.index(index)] for index in range(len(captures)))
    function.__module__ = module
    # Real Python cells make the recursive edge visible to cyclic GC. Native
    # functions retain a marker instead, resolving it to the current callable
    # only for the duration of a call.
    for capture_index in self_captures:
        cells[indices.index(capture_index)].cell_contents = function
    return function
