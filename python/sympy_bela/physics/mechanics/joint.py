"""Mechanics joint class hierarchy; all kinematics live in Rust."""

from abc import ABC, abstractmethod
from abc import update_abstractmethods as _update_abstractmethods

from sympy_bela import _sympy_bela as _r

_joint_init = _r._native_function("_slim_ph5_joint_init")
_joint_leaf_init = _r._native_function("_slim_ph5_joint_leaf_init")
_joint_leaf_property = _r._native_function("_slim_ph5_joint_leaf_property")

__all__ = [
    "CylindricalJoint",
    "Joint",
    "PinJoint",
    "PlanarJoint",
    "PrismaticJoint",
    "SphericalJoint",
    "WeldJoint",
]


class Joint(ABC):
    def __init__(
        self,
        name,
        parent,
        child,
        coordinates=None,
        speeds=None,
        parent_point=None,
        child_point=None,
        parent_interframe=None,
        child_interframe=None,
        parent_axis=None,
        child_axis=None,
        parent_joint_pos=None,
        child_joint_pos=None,
    ):
        _joint_init(
            self,
            (
                name,
                parent,
                child,
                coordinates,
                speeds,
                parent_point,
                child_point,
                parent_interframe,
                child_interframe,
                parent_axis,
                child_axis,
                parent_joint_pos,
                child_joint_pos,
            ),
        )

    def __str__(self):
        pass  # Installed from the shared operation table.

    def __repr__(self):
        return self.__str__()

    @property
    def name(self):
        return self._name

    @property
    def parent(self):
        return self._parent

    @property
    def child(self):
        return self._child

    @property
    def coordinates(self):
        return self._coordinates

    @property
    def speeds(self):
        return self._speeds

    @property
    def kdes(self):
        return self._kdes

    @property
    def parent_axis(self):
        return self._parent_axis

    @property
    def child_axis(self):
        return self._child_axis

    @property
    def parent_point(self):
        return self._parent_point

    @property
    def child_point(self):
        return self._child_point

    @property
    def parent_interframe(self):
        return self._parent_interframe

    @property
    def child_interframe(self):
        return self._child_interframe

    @abstractmethod
    def _generate_coordinates(self, coordinates):
        pass

    @abstractmethod
    def _generate_speeds(self, speeds):
        pass

    @abstractmethod
    def _orient_frames(self):
        pass

    @abstractmethod
    def _set_angular_velocity(self):
        pass

    @abstractmethod
    def _set_linear_velocity(self):
        pass

    @staticmethod
    def _to_vector(matrix, frame):
        pass  # Installed from the shared operation table.

    @staticmethod
    def _axis(ax, *frames):
        pass  # Installed from the shared operation table.

    @staticmethod
    def _choose_rotation_axis(frame, axis):
        pass  # Installed from the shared operation table.

    @staticmethod
    def _create_aligned_interframe(frame, align_axis, frame_axis=None, frame_name=None):
        pass  # Installed from the shared operation table.

    def _generate_kdes(self):
        pass  # Installed from the shared operation table.

    def _locate_joint_pos(self, body, joint_pos, body_frame=None):
        pass  # Installed from the shared operation table.

    def _locate_joint_frame(self, body, interframe, body_frame=None):
        pass  # Installed from the shared operation table.

    def _fill_coordinate_list(
        self, coordinates, n_coords, label="q", offset=0, number_single=False
    ):
        pass  # Installed from the shared operation table.


class PinJoint(Joint):
    def __init__(
        self,
        name,
        parent,
        child,
        coordinates=None,
        speeds=None,
        parent_point=None,
        child_point=None,
        parent_interframe=None,
        child_interframe=None,
        parent_axis=None,
        child_axis=None,
        joint_axis=None,
        parent_joint_pos=None,
        child_joint_pos=None,
    ):
        _joint_leaf_init(
            self,
            "PinJoint",
            (
                name,
                parent,
                child,
                coordinates,
                speeds,
                parent_point,
                child_point,
                parent_interframe,
                child_interframe,
                parent_axis,
                child_axis,
                joint_axis,
                parent_joint_pos,
                child_joint_pos,
            ),
        )

    def __str__(self):
        pass  # Installed from the shared operation table.

    @property
    def joint_axis(self):
        return self._joint_axis

    def _generate_coordinates(self, coordinate):
        pass  # Installed from the shared operation table.

    def _generate_speeds(self, speed):
        pass  # Installed from the shared operation table.

    def _orient_frames(self):
        pass  # Installed from the shared operation table.

    def _set_angular_velocity(self):
        pass  # Installed from the shared operation table.

    def _set_linear_velocity(self):
        pass  # Installed from the shared operation table.


class PrismaticJoint(Joint):
    def __init__(
        self,
        name,
        parent,
        child,
        coordinates=None,
        speeds=None,
        parent_point=None,
        child_point=None,
        parent_interframe=None,
        child_interframe=None,
        parent_axis=None,
        child_axis=None,
        joint_axis=None,
        parent_joint_pos=None,
        child_joint_pos=None,
    ):
        _joint_leaf_init(
            self,
            "PrismaticJoint",
            (
                name,
                parent,
                child,
                coordinates,
                speeds,
                parent_point,
                child_point,
                parent_interframe,
                child_interframe,
                parent_axis,
                child_axis,
                joint_axis,
                parent_joint_pos,
                child_joint_pos,
            ),
        )

    def __str__(self):
        pass  # Installed from the shared operation table.

    @property
    def joint_axis(self):
        return self._joint_axis

    def _generate_coordinates(self, coordinate):
        pass  # Installed from the shared operation table.

    def _generate_speeds(self, speed):
        pass  # Installed from the shared operation table.

    def _orient_frames(self):
        pass  # Installed from the shared operation table.

    def _set_angular_velocity(self):
        pass  # Installed from the shared operation table.

    def _set_linear_velocity(self):
        pass  # Installed from the shared operation table.


class CylindricalJoint(Joint):
    def __init__(
        self,
        name,
        parent,
        child,
        rotation_coordinate=None,
        translation_coordinate=None,
        rotation_speed=None,
        translation_speed=None,
        parent_point=None,
        child_point=None,
        parent_interframe=None,
        child_interframe=None,
        joint_axis=None,
    ):
        _joint_leaf_init(
            self,
            "CylindricalJoint",
            (
                name,
                parent,
                child,
                rotation_coordinate,
                translation_coordinate,
                rotation_speed,
                translation_speed,
                parent_point,
                child_point,
                parent_interframe,
                child_interframe,
                joint_axis,
            ),
        )

    def __str__(self):
        pass  # Installed from the shared operation table.

    @property
    def joint_axis(self):
        return self._joint_axis

    @property
    def rotation_coordinate(self):
        return _joint_leaf_property(self, "rotation_coordinate")

    @property
    def translation_coordinate(self):
        return _joint_leaf_property(self, "translation_coordinate")

    @property
    def rotation_speed(self):
        return _joint_leaf_property(self, "rotation_speed")

    @property
    def translation_speed(self):
        return _joint_leaf_property(self, "translation_speed")

    def _generate_coordinates(self, coordinates):
        pass  # Installed from the shared operation table.

    def _generate_speeds(self, speeds):
        pass  # Installed from the shared operation table.

    def _orient_frames(self):
        pass  # Installed from the shared operation table.

    def _set_angular_velocity(self):
        pass  # Installed from the shared operation table.

    def _set_linear_velocity(self):
        pass  # Installed from the shared operation table.


class PlanarJoint(Joint):
    def __init__(
        self,
        name,
        parent,
        child,
        rotation_coordinate=None,
        planar_coordinates=None,
        rotation_speed=None,
        planar_speeds=None,
        parent_point=None,
        child_point=None,
        parent_interframe=None,
        child_interframe=None,
    ):
        _joint_leaf_init(
            self,
            "PlanarJoint",
            (
                name,
                parent,
                child,
                rotation_coordinate,
                planar_coordinates,
                rotation_speed,
                planar_speeds,
                parent_point,
                child_point,
                parent_interframe,
                child_interframe,
            ),
        )

    def __str__(self):
        pass  # Installed from the shared operation table.

    @property
    def rotation_coordinate(self):
        return _joint_leaf_property(self, "rotation_coordinate")

    @property
    def planar_coordinates(self):
        return _joint_leaf_property(self, "planar_coordinates")

    @property
    def rotation_speed(self):
        return _joint_leaf_property(self, "rotation_speed")

    @property
    def planar_speeds(self):
        return _joint_leaf_property(self, "planar_speeds")

    @property
    def rotation_axis(self):
        return _joint_leaf_property(self, "rotation_axis")

    @property
    def planar_vectors(self):
        return _joint_leaf_property(self, "planar_vectors")

    def _generate_coordinates(self, coordinates):
        pass  # Installed from the shared operation table.

    def _generate_speeds(self, speeds):
        pass  # Installed from the shared operation table.

    def _orient_frames(self):
        pass  # Installed from the shared operation table.

    def _set_angular_velocity(self):
        pass  # Installed from the shared operation table.

    def _set_linear_velocity(self):
        pass  # Installed from the shared operation table.


class SphericalJoint(Joint):
    def __init__(
        self,
        name,
        parent,
        child,
        coordinates=None,
        speeds=None,
        parent_point=None,
        child_point=None,
        parent_interframe=None,
        child_interframe=None,
        rot_type="BODY",
        amounts=None,
        rot_order=123,
    ):
        _joint_leaf_init(
            self,
            "SphericalJoint",
            (
                name,
                parent,
                child,
                coordinates,
                speeds,
                parent_point,
                child_point,
                parent_interframe,
                child_interframe,
                rot_type,
                amounts,
                rot_order,
            ),
        )

    def __str__(self):
        pass  # Installed from the shared operation table.

    def _generate_coordinates(self, coordinates):
        pass  # Installed from the shared operation table.

    def _generate_speeds(self, speeds):
        pass  # Installed from the shared operation table.

    def _orient_frames(self):
        pass  # Installed from the shared operation table.

    def _set_angular_velocity(self):
        pass  # Installed from the shared operation table.

    def _set_linear_velocity(self):
        pass  # Installed from the shared operation table.


class WeldJoint(Joint):
    def __init__(
        self,
        name,
        parent,
        child,
        parent_point=None,
        child_point=None,
        parent_interframe=None,
        child_interframe=None,
    ):
        _joint_leaf_init(
            self,
            "WeldJoint",
            (
                name,
                parent,
                child,
                parent_point,
                child_point,
                parent_interframe,
                child_interframe,
            ),
        )

    def __str__(self):
        pass  # Installed from the shared operation table.

    def _generate_coordinates(self, coordinate):
        pass  # Installed from the shared operation table.

    def _generate_speeds(self, speed):
        pass  # Installed from the shared operation table.

    def _orient_frames(self):
        pass  # Installed from the shared operation table.

    def _set_angular_velocity(self):
        pass  # Installed from the shared operation table.

    def _set_linear_velocity(self):
        pass  # Installed from the shared operation table.


for _class in (
    Joint,
    PinJoint,
    PrismaticJoint,
    CylindricalJoint,
    PlanarJoint,
    SphericalJoint,
    WeldJoint,
):
    _r._native_install(_class, _class.__name__)
    if _class is Joint:
        for _name in (
            "_generate_coordinates",
            "_generate_speeds",
            "_orient_frames",
            "_set_angular_velocity",
            "_set_linear_velocity",
        ):
            abstractmethod(getattr(_class, _name))
        del _name
    _update_abstractmethods(_class)
del _class
