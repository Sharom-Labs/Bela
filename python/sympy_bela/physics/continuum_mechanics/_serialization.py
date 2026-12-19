"""Python-only compatibility for pre-A7 Beam pickle state.

The live owner has ordinary fields. Legacy records are flattened only while
restoring a serialized state, never consulted by a property or normal read.
"""

import copy
import pickle
import sys
import types


def _attributes(state):
    if isinstance(state, tuple) and len(state) == 2:
        return state
    return state, None


def _upgrade(attributes, record_type=None):
    if record_type is None or not issubclass(type(attributes), dict):
        return attributes
    # Scan exact wire keys without a new hash/equality lookup on ordinary user
    # state. The caller retains the actual legacy codec class, not its name.
    record = None
    for key, value in dict.items(attributes):
        if type(key) is str and key == "_shared_state":
            record = value
            break
    if type(record) is not record_type:
        return attributes
    attributes = dict.copy(attributes)
    del attributes["_shared_state"]
    # The record's actual reducer publishes its field names; get() retains each
    # restored origin so aliases with user state stay in the same pickle memo.
    _, (_, fields) = record.__reduce__()
    for name, _ in fields:
        attributes["ild_variable" if name == "_ild_variable" else name] = record.get(
            name
        )
    return attributes


def restore_legacy(self, state, record_type=None):
    has_slots = issubclass(type(state), tuple) and tuple.__len__(state) == 2
    if has_slots:
        attributes, slots = tuple.__getitem__(state, 0), tuple.__getitem__(state, 1)
    else:
        attributes, slots = state, None
    if attributes is not None:
        if not issubclass(type(attributes), dict):
            raise pickle.UnpicklingError("state is not a dictionary")
        attributes = _upgrade(attributes, record_type)
        target = self.__dict__
        for name, value in dict.items(attributes):
            if type(name) is str:
                name = sys.intern(name)
            target[name] = value
    if has_slots:
        if not issubclass(type(slots), dict):
            raise pickle.UnpicklingError("slot state is not a dictionary")
        for name, value in dict.items(slots):
            setattr(self, name, value)


def _reduction(self, deep=False):
    reducer = copy.dispatch_table.get(type(self))
    if reducer is not None:
        return reducer(self)
    reducer = getattr(self, "__reduce_ex__", None)
    if reducer is not None:
        return reducer(4)
    reducer = getattr(self, "__reduce__", None)
    if reducer is not None:
        return reducer()
    adjective = "deep" if deep else "shallow"
    raise copy.Error(f"un({adjective})copyable object of type {type(self)!s}")


def _reconstruct(self, memo, reduction, legacy_setter, record_type):
    if isinstance(reduction, str):
        return self
    # Let the real standard helper validate an unsupported reduction arity,
    # retaining its exception type/message rather than inventing diagnostics.
    reduction = tuple(reduction)
    if not 2 <= len(reduction) <= 5:
        return copy._reconstruct(self, memo, *reduction)
    func, args, *remaining = reduction
    state, listiter, dictiter = (remaining + [None] * 3)[:3]
    result = copy._reconstruct(self, memo, func, args)
    deep = memo is not None
    if state is not None:
        if deep:
            state = copy.deepcopy(state, memo)
        # Standard reconstruction probes __setstate__ once when absent, twice
        # when present. Our compatibility hook must remain absent in effect for
        # normal copying; an actual user hook keeps the standard second lookup.
        try:
            setter = result.__setstate__
        except AttributeError:
            setter = None
            present = False
        else:
            present = True
        own = (
            type(setter) is types.MethodType
            and setter.__func__ is legacy_setter
            and setter.__self__ is result
        )
        if present and not own:
            result.__setstate__(state)
        else:
            attributes, slots = _attributes(state)
            attributes = _upgrade(attributes, record_type)
            if attributes is not None:
                result.__dict__.update(attributes)
            if slots is not None:
                for name, value in slots.items():
                    setattr(result, name, value)
    if listiter is not None:
        for item in listiter:
            result.append(copy.deepcopy(item, memo) if deep else item)
    if dictiter is not None:
        for key, value in dictiter:
            if deep:
                key = copy.deepcopy(key, memo)
                value = copy.deepcopy(value, memo)
            result[key] = value
    return result


def copy_view(self, legacy_setter, record_type=None):
    return _reconstruct(self, None, _reduction(self), legacy_setter, record_type)


def deepcopy_view(self, memo, legacy_setter, record_type=None):
    return _reconstruct(
        self, memo, _reduction(self, deep=True), legacy_setter, record_type
    )
