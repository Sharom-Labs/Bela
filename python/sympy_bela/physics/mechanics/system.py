"""Mechanics system state shells; algorithms live in Rust."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.physics.mechanics.functions import find_dynamicsymbols  # noqa: F401 - live source global
from sympy_bela.physics.vector import dynamicsymbols  # noqa: F401 - live source global

__all__ = ["SymbolicSystem", "System"]
_system_reset_call = _r._native_function("_slim_ph6_system_reset_call")
_system_init = _r._native_function("_slim_ph6_system_init")
_system_newtonian = _r._native_function("_slim_ph6_system_newtonian")
_system_property = _r._native_function("_slim_ph6_system_property")
_system_objects = _r._native_function("_slim_ph6_system_objects")
_system_check = _r._native_function("_slim_ph6_system_check")
_system_coordinates = _r._native_function("_slim_ph6_system_coordinates")
_system_expressions = _r._native_function("_slim_ph6_system_expressions")
_system_set = _r._native_function("_slim_ph6_system_set")
_system_add = _r._native_function("_slim_ph6_system_add")
_system_gravity = _r._native_function("_slim_ph6_system_gravity")
_system_form = _r._native_function("_slim_ph6_system_form")
_system_validate = _r._native_function("_slim_ph6_system_validate")


_symsys_init = _r._native_function("_slim_ph6_symsys_init")
_symsys_property = _r._native_function("_slim_ph6_symsys_property")


class SymbolicSystem:
    def __init__(
        self,
        coord_states,
        right_hand_side,
        speeds=None,
        mass_matrix=None,
        coordinate_derivatives=None,
        alg_con=None,
        output_eqns={},  # noqa: B006 - source API shares this default dict
        coord_idxs=None,
        speed_idxs=None,
        bodies=None,
        loads=None,
    ):
        _symsys_init(
            self,
            (
                coord_states,
                right_hand_side,
                speeds,
                mass_matrix,
                coordinate_derivatives,
                alg_con,
                output_eqns,
                coord_idxs,
                speed_idxs,
                bodies,
                loads,
            ),
        )

    @property
    def coordinates(self):
        return _symsys_property(self, "coordinates")

    @property
    def speeds(self):
        return _symsys_property(self, "speeds")

    @property
    def dyn_implicit_mat(self):
        return _symsys_property(self, "dyn_implicit_mat")

    @property
    def dyn_implicit_rhs(self):
        return _symsys_property(self, "dyn_implicit_rhs")

    @property
    def comb_implicit_mat(self):
        return _symsys_property(self, "comb_implicit_mat")

    @property
    def comb_implicit_rhs(self):
        return _symsys_property(self, "comb_implicit_rhs")

    @property
    def comb_explicit_rhs(self):
        return _symsys_property(self, "comb_explicit_rhs")

    @property
    def kin_explicit_rhs(self):
        return _symsys_property(self, "kin_explicit_rhs")

    @property
    def bodies(self):
        return _symsys_property(self, "bodies")

    @property
    def loads(self):
        return _symsys_property(self, "loads")

    @property
    def states(self):
        return self._states

    @property
    def alg_con(self):
        return self._alg_con


from functools import wraps

from .kane import KanesMethod
from .method import _Methods


def _reset_eom_method(method):
    @wraps(method)
    def wrapper(self, *args, **kwargs):
        return _system_reset_call(self, method, args, kwargs)

    return wrapper


class System(_Methods):
    def __init__(self, frame=None, fixed_point=None):
        _system_init(self, frame, fixed_point)

    @property
    def fixed_point(self):
        return self._fixed_point

    @property
    def frame(self):
        return self._frame

    @property
    def x(self):
        return self._frame.x

    @property
    def y(self):
        return self._frame.y

    @property
    def z(self):
        return self._frame.z

    @property
    def bodies(self):
        return _system_property(self, "bodies")

    @bodies.setter
    @_reset_eom_method
    def bodies(self, bodies):
        _system_set(self, "bodies", bodies)

    @property
    def joints(self):
        return _system_property(self, "joints")

    @joints.setter
    @_reset_eom_method
    def joints(self, joints):
        _system_set(self, "joints", joints)

    @property
    def loads(self):
        return _system_property(self, "loads")

    @loads.setter
    @_reset_eom_method
    def loads(self, loads):
        _system_set(self, "loads", loads)

    @property
    def actuators(self):
        return _system_property(self, "actuators")

    @actuators.setter
    @_reset_eom_method
    def actuators(self, actuators):
        _system_set(self, "actuators", actuators)

    @property
    def q(self):
        return _system_property(self, "q")

    @property
    def u(self):
        return _system_property(self, "u")

    @property
    def q_ind(self):
        return self._q_ind

    @q_ind.setter
    @_reset_eom_method
    def q_ind(self, q_ind):
        _system_set(self, "q_ind", q_ind)

    @property
    def q_dep(self):
        return self._q_dep

    @q_dep.setter
    @_reset_eom_method
    def q_dep(self, q_dep):
        _system_set(self, "q_dep", q_dep)

    @property
    def u_ind(self):
        return self._u_ind

    @u_ind.setter
    @_reset_eom_method
    def u_ind(self, u_ind):
        _system_set(self, "u_ind", u_ind)

    @property
    def u_dep(self):
        return self._u_dep

    @u_dep.setter
    @_reset_eom_method
    def u_dep(self, u_dep):
        _system_set(self, "u_dep", u_dep)

    @property
    def u_aux(self):
        return self._u_aux

    @u_aux.setter
    @_reset_eom_method
    def u_aux(self, u_aux):
        _system_set(self, "u_aux", u_aux)

    @property
    def kdes(self):
        return self._kdes

    @kdes.setter
    @_reset_eom_method
    def kdes(self, kdes):
        _system_set(self, "kdes", kdes)

    @property
    def holonomic_constraints(self):
        return self._hol_coneqs

    @holonomic_constraints.setter
    @_reset_eom_method
    def holonomic_constraints(self, constraints):
        _system_set(self, "holonomic_constraints", constraints)

    @property
    def nonholonomic_constraints(self):
        return self._nonhol_coneqs

    @nonholonomic_constraints.setter
    @_reset_eom_method
    def nonholonomic_constraints(self, constraints):
        _system_set(self, "nonholonomic_constraints", constraints)

    @property
    def velocity_constraints(self):
        return _system_property(self, "velocity_constraints")

    @velocity_constraints.setter
    @_reset_eom_method
    def velocity_constraints(self, constraints):
        _system_set(self, "velocity_constraints", constraints)

    @property
    def eom_method(self):
        return self._eom_method

    def _parse_coordinates(
        self,
        new_coords,
        independent,
        old_coords_ind,
        old_coords_dep,
        coord_type="coordinates",
    ):
        return _system_coordinates(
            self, new_coords, independent, old_coords_ind, old_coords_dep, coord_type
        )

    @_reset_eom_method
    def add_coordinates(self, *coordinates, independent=True):
        _system_add(self, "coordinates", coordinates, independent)

    @_reset_eom_method
    def add_speeds(self, *speeds, independent=True):
        _system_add(self, "speeds", speeds, independent)

    @_reset_eom_method
    def add_auxiliary_speeds(self, *speeds):
        _system_add(self, "auxiliary_speeds", speeds, True)

    @_reset_eom_method
    def add_kdes(self, *kdes):
        _system_add(self, "kdes", kdes, True)

    @_reset_eom_method
    def add_holonomic_constraints(self, *constraints):
        _system_add(self, "holonomic_constraints", constraints, True)

    @_reset_eom_method
    def add_nonholonomic_constraints(self, *constraints):
        _system_add(self, "nonholonomic_constraints", constraints, True)

    @_reset_eom_method
    def add_bodies(self, *bodies):
        _system_add(self, "bodies", bodies, True)

    @_reset_eom_method
    def add_loads(self, *loads):
        _system_add(self, "loads", loads, True)

    @_reset_eom_method
    def apply_uniform_gravity(self, acceleration):
        _system_gravity(self, acceleration)

    @_reset_eom_method
    def add_actuators(self, *actuators):
        _system_add(self, "actuators", actuators, True)

    @_reset_eom_method
    def add_joints(self, *joints):
        _system_add(self, "joints", joints, True)

    def _form_eoms(self):
        return self.form_eoms()

    def form_eoms(self, eom_method=KanesMethod, **kwargs):
        return _system_form(self, eom_method, kwargs)

    @property
    def mass_matrix(self):
        return self.eom_method.mass_matrix

    @property
    def mass_matrix_full(self):
        return self.eom_method.mass_matrix_full

    @property
    def forcing(self):
        return self.eom_method.forcing

    @property
    def forcing_full(self):
        return self.eom_method.forcing_full

    def validate_system(self, eom_method=KanesMethod, check_duplicates=False):
        _system_validate(self, eom_method, check_duplicates)


_r._native_install(System, "System")
_r._native_install(SymbolicSystem, "SymbolicSystem")
