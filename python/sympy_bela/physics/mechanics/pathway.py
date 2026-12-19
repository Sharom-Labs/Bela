"""Immutable pathway class shells; all geometry and loads are native."""

import sys as _sys
from abc import ABC, abstractmethod, update_abstractmethods

from sympy_bela import _sympy_bela as _r

__all__ = ["LinearPathway", "ObstacleSetPathway", "PathwayBase", "WrappingPathway"]

_path_attachments = _r._native_function("_slim_ph5_path_attachments")
_path_geometry = _r._native_function("_slim_ph5_path_geometry")
_path_measure = _r._native_function("_slim_ph5_path_measure")


class PathwayBase(ABC):
    def __init__(self, *attachments):
        self.attachments = attachments

    @property
    def attachments(self):
        return self._attachments

    @attachments.setter
    def attachments(self, attachments):
        _path_attachments(self, attachments, False)

    @property
    @abstractmethod
    def length(self):
        pass

    @property
    @abstractmethod
    def extension_velocity(self):
        pass


_r._native_install(PathwayBase, "PathwayBase")
abstractmethod(PathwayBase.to_loads)
update_abstractmethods(PathwayBase)


class LinearPathway(PathwayBase):
    def __init__(self, *attachments):
        super().__init__(*attachments)

    @property
    def length(self):
        return _path_measure(self, "length", "linear")

    @property
    def extension_velocity(self):
        return _path_measure(self, "velocity", "linear")

    def to_loads(self, force):
        pass  # Replaced by the shared method descriptor below.


class ObstacleSetPathway(PathwayBase):
    def __init__(self, *attachments):
        super().__init__(*attachments)

    @property
    def attachments(self):
        return self._attachments

    @attachments.setter
    def attachments(self, attachments):
        _path_attachments(self, attachments, True)

    @property
    def length(self):
        return _path_measure(self, "length", "obstacle")

    @property
    def extension_velocity(self):
        return _path_measure(self, "velocity", "obstacle")

    def to_loads(self, force):
        pass  # Replaced by the shared method descriptor below.


class WrappingPathway(PathwayBase):
    def __init__(self, attachment_1, attachment_2, geometry):
        super().__init__(attachment_1, attachment_2)
        self.geometry = geometry

    @property
    def geometry(self):
        return self._geometry

    @geometry.setter
    def geometry(self, geometry):
        _path_geometry(self, geometry)

    @property
    def length(self):
        return _path_measure(self, "length", "wrapping")

    @property
    def extension_velocity(self):
        return _path_measure(self, "velocity", "wrapping")

    def to_loads(self, force):
        pass  # Replaced by the shared method descriptor below.

    def __repr__(self):
        pass  # Replaced by the shared method descriptor below.


for _class in (LinearPathway, ObstacleSetPathway, WrappingPathway):
    _r._native_install(_class, _class.__name__)
    update_abstractmethods(_class)
del _class

_point_pair_relative_position = _r._native_function(
    "_point_pair_relative_position", _sys.modules[__name__]
)
_point_pair_length = _r._native_function("_point_pair_length", _sys.modules[__name__])
_point_pair_extension_velocity = _r._native_function(
    "_point_pair_extension_velocity", _sys.modules[__name__]
)
