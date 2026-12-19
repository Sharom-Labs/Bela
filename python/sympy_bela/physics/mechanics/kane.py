"""Kane-method state shell; all equation algorithms are native."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.sympy import zeros  # noqa: F401 - live source binding

from .method import _Methods

__all__ = ["KanesMethod"]

_init = _r._native_function("_slim_ph6_kane_init")
_property = _r._native_function("_slim_ph6_kane_property")


class KanesMethod(_Methods):
    def __init__(
        self,
        frame,
        q_ind,
        u_ind,
        kd_eqs=None,
        q_dependent=None,
        configuration_constraints=None,
        u_dependent=None,
        velocity_constraints=None,
        acceleration_constraints=None,
        u_auxiliary=None,
        bodies=None,
        forcelist=None,
        explicit_kinematics=True,
        kd_eqs_solver="LU",
        constraint_solver="LU",
    ):
        _init(
            self,
            (
                frame,
                q_ind,
                u_ind,
                kd_eqs,
                q_dependent,
                configuration_constraints,
                u_dependent,
                velocity_constraints,
                acceleration_constraints,
                u_auxiliary,
                bodies,
                forcelist,
                explicit_kinematics,
                kd_eqs_solver,
                constraint_solver,
            ),
        )

    @property
    def auxiliary_eqs(self):
        return _property(self, "auxiliary_eqs")

    @property
    def mass_matrix_kin(self):
        return _property(self, "mass_matrix_kin")

    @property
    def forcing_kin(self):
        return _property(self, "forcing_kin")

    @property
    def mass_matrix(self):
        return _property(self, "mass_matrix")

    @property
    def forcing(self):
        return _property(self, "forcing")

    @property
    def mass_matrix_full(self):
        return _property(self, "mass_matrix_full")

    @property
    def forcing_full(self):
        return _property(self, "forcing_full")

    @property
    def q(self):
        return self._q

    @property
    def u(self):
        return self._u

    @property
    def bodylist(self):
        return self._bodylist

    @property
    def forcelist(self):
        return self._forcelist

    @property
    def bodies(self):
        return self._bodylist

    @property
    def loads(self):
        return self._forcelist


_r._native_install(KanesMethod, "KanesMethod")
