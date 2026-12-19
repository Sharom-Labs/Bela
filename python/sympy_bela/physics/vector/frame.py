"""Native reference-frame and coordinate-symbol class shells."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.symbol import Symbol

__all__ = ["CoordinateSym", "ReferenceFrame"]


class CoordinateSym(Symbol):
    def __new__(cls, name, frame, index):
        return _r._coordinate_new(cls, name, frame, index)

    @property
    def frame(self):
        return self._id[0]

    def __hash__(self):
        return _r._coordinate_hash(self)

    def __reduce_ex__(self, protocol):
        return _r._coordinate_reduce(self, protocol)

    def __getnewargs_ex__(self):
        return (self.name, *self._id), {}


class ReferenceFrame:
    _count = 0

    def __init__(self, name, indices=None, latexs=None, variables=None):
        _r._frame_init(self, name, indices, latexs, variables)

    def __getitem__(self, ind):
        return _r._frame_item(self, ind)

    def __iter__(self):
        return iter((self.x, self.y, self.z))

    def _dict_list(self, other, num):
        return _r._frame_path(self, other, num)

    def _dcm(self, parent, parent_orient):
        return _r._frame_store_dcm(self, parent, parent_orient)

    def partial_velocity(self, frame, *gen_speeds):
        return _r._frame_partial(self, frame, gen_speeds)

    def _rot(self, axis, angle):
        return _r._frame_rot(axis, angle)

    def _parse_consecutive_rotations(self, angles, rotation_order):
        return _r._frame_parse(self, angles, rotation_order)

    def _w_diff_dcm(self, otherframe):
        return _r._frame_w_diff(self, otherframe)

    def orient_explicit(self, parent, dcm):
        return _r._frame_explicit(self, parent, dcm, True)

    def orient_dcm(self, parent, dcm):
        return _r._frame_explicit(self, parent, dcm, False)

    def orient_body_fixed(self, parent, angles, rotation_order):
        return _r._frame_consecutive(self, parent, angles, rotation_order, False)

    def orient_space_fixed(self, parent, angles, rotation_order):
        return _r._frame_consecutive(self, parent, angles, rotation_order, True)

    def orient_quaternion(self, parent, numbers):
        return _r._frame_quaternion(self, parent, numbers)

    def orient_axis(self, parent, axis, angle):
        return _r._frame_axis(self, parent, axis, angle)

    def orient(self, parent, rot_type, amounts, rot_order=""):
        return _r._frame_orient(self, parent, rot_type, amounts, rot_order)

    def orientnew(
        self,
        newname,
        rot_type,
        amounts,
        rot_order="",
        variables=None,
        indices=None,
        latexs=None,
    ):
        return _r._frame_orient_new(
            self, newname, rot_type, amounts, rot_order, variables, indices, latexs
        )

    def variable_map(self, otherframe):
        return _r._frame_variable_map(self, otherframe)

    def set_ang_vel(self, otherframe, value):
        return _r._frame_angular(self, otherframe, "set_vel", value)

    def set_ang_acc(self, otherframe, value):
        return _r._frame_angular(self, otherframe, "set_acc", value)

    def ang_vel_in(self, otherframe):
        return _r._frame_angular(self, otherframe, "vel", None)

    def ang_acc_in(self, otherframe):
        return _r._frame_angular(self, otherframe, "acc", None)

    def dcm(self, otherframe):
        return _r._frame_dcm(self, otherframe)

    @property
    def xx(self):
        return self.x.outer(self.x)

    @property
    def xy(self):
        return self.x.outer(self.y)

    @property
    def xz(self):
        return self.x.outer(self.z)

    @property
    def yx(self):
        return self.y.outer(self.x)

    @property
    def yy(self):
        return self.y.outer(self.y)

    @property
    def yz(self):
        return self.y.outer(self.z)

    @property
    def zx(self):
        return self.z.outer(self.x)

    @property
    def zy(self):
        return self.z.outer(self.y)

    @property
    def zz(self):
        return self.z.outer(self.z)

    @property
    def u(self):
        return self.xx + self.yy + self.zz

    @property
    def x(self):
        return self._x

    @property
    def y(self):
        return self._y

    @property
    def z(self):
        return self._z


_r._native_install(ReferenceFrame, "ReferenceFrame")
ReferenceFrame.__repr__ = ReferenceFrame.__str__


def _check_frame(other):
    return _r._frame_check(other)
