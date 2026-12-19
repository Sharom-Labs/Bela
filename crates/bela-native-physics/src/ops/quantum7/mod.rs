//! Class-returning quantum shapes. Module fields are metadata, never math callbacks.
use crate::op::pos;
use crate::{Op, Ty, Value};

macro_rules! class_getters {
    ($($id:ident, $module:literal, $class:literal, $method:literal, $target:literal;)*) => {$ (
        pub static $id: Op = Op::method(concat!($class, ".", $method),
            concat!($module, ".", $class, ".", $method), $class,
            &[pos("cls", Ty::Any)], Ty::Any,
            |c, _| c.host.module_value($module, $target,
                Value::Class(concat!($module, ".", $target).into())))
            .classmethod();
    )*};
}
class_getters! {
    GET_0, "sympy.physics.quantum.boson", "BosonCoherentBra", "dual_class", "BosonCoherentKet";
    GET_1, "sympy.physics.quantum.boson", "BosonCoherentKet", "dual_class", "BosonCoherentBra";
    GET_2, "sympy.physics.quantum.boson", "BosonFockBra", "dual_class", "BosonFockKet";
    GET_3, "sympy.physics.quantum.boson", "BosonFockKet", "dual_class", "BosonFockBra";
    GET_4, "sympy.physics.quantum.cartesian", "PositionBra3D", "dual_class", "PositionKet3D";
    GET_5, "sympy.physics.quantum.cartesian", "PositionKet3D", "dual_class", "PositionBra3D";
    GET_6, "sympy.physics.quantum.cartesian", "PxBra", "dual_class", "PxKet";
    GET_7, "sympy.physics.quantum.cartesian", "PxKet", "dual_class", "PxBra";
    GET_8, "sympy.physics.quantum.cartesian", "XBra", "dual_class", "XKet";
    GET_9, "sympy.physics.quantum.cartesian", "XKet", "dual_class", "XBra";
    GET_10, "sympy.physics.quantum.fermion", "FermionFockBra", "dual_class", "FermionFockKet";
    GET_11, "sympy.physics.quantum.fermion", "FermionFockKet", "dual_class", "FermionFockBra";
    GET_12, "sympy.physics.quantum.pauli", "SigmaZBra", "dual_class", "SigmaZKet";
    GET_13, "sympy.physics.quantum.pauli", "SigmaZKet", "dual_class", "SigmaZBra";
    GET_14, "sympy.physics.quantum.piab", "PIABBra", "dual_class", "PIABKet";
    GET_15, "sympy.physics.quantum.piab", "PIABKet", "dual_class", "PIABBra";
    GET_16, "sympy.physics.quantum.qubit", "IntQubit", "dual_class", "IntQubitBra";
    GET_17, "sympy.physics.quantum.qubit", "IntQubitBra", "dual_class", "IntQubit";
    GET_18, "sympy.physics.quantum.qubit", "Qubit", "dual_class", "QubitBra";
    GET_19, "sympy.physics.quantum.qubit", "QubitBra", "dual_class", "Qubit";
    GET_20, "sympy.physics.quantum.sho1d", "SHOBra", "dual_class", "SHOKet";
    GET_21, "sympy.physics.quantum.sho1d", "SHOKet", "dual_class", "SHOBra";
    GET_22, "sympy.physics.quantum.spin", "JxBra", "coupled_class", "JxBraCoupled";
    GET_23, "sympy.physics.quantum.spin", "JxBra", "dual_class", "JxKet";
    GET_24, "sympy.physics.quantum.spin", "JxBraCoupled", "dual_class", "JxKetCoupled";
    GET_25, "sympy.physics.quantum.spin", "JxBraCoupled", "uncoupled_class", "JxBra";
    GET_26, "sympy.physics.quantum.spin", "JxKet", "coupled_class", "JxKetCoupled";
    GET_27, "sympy.physics.quantum.spin", "JxKet", "dual_class", "JxBra";
    GET_28, "sympy.physics.quantum.spin", "JxKetCoupled", "dual_class", "JxBraCoupled";
    GET_29, "sympy.physics.quantum.spin", "JxKetCoupled", "uncoupled_class", "JxKet";
    GET_30, "sympy.physics.quantum.spin", "JyBra", "coupled_class", "JyBraCoupled";
    GET_31, "sympy.physics.quantum.spin", "JyBra", "dual_class", "JyKet";
    GET_32, "sympy.physics.quantum.spin", "JyBraCoupled", "dual_class", "JyKetCoupled";
    GET_33, "sympy.physics.quantum.spin", "JyBraCoupled", "uncoupled_class", "JyBra";
    GET_34, "sympy.physics.quantum.spin", "JyKet", "coupled_class", "JyKetCoupled";
    GET_35, "sympy.physics.quantum.spin", "JyKet", "dual_class", "JyBra";
    GET_36, "sympy.physics.quantum.spin", "JyKetCoupled", "dual_class", "JyBraCoupled";
    GET_37, "sympy.physics.quantum.spin", "JyKetCoupled", "uncoupled_class", "JyKet";
    GET_38, "sympy.physics.quantum.spin", "JzBra", "coupled_class", "JzBraCoupled";
    GET_39, "sympy.physics.quantum.spin", "JzBra", "dual_class", "JzKet";
    GET_40, "sympy.physics.quantum.spin", "JzBraCoupled", "dual_class", "JzKetCoupled";
    GET_41, "sympy.physics.quantum.spin", "JzBraCoupled", "uncoupled_class", "JzBra";
    GET_42, "sympy.physics.quantum.spin", "JzKet", "coupled_class", "JzKetCoupled";
    GET_43, "sympy.physics.quantum.spin", "JzKet", "dual_class", "JzBra";
    GET_44, "sympy.physics.quantum.spin", "JzKetCoupled", "dual_class", "JzBraCoupled";
    GET_45, "sympy.physics.quantum.spin", "JzKetCoupled", "uncoupled_class", "JzKet";
    GET_46, "sympy.physics.quantum.state", "Bra", "dual_class", "Ket";
    GET_47, "sympy.physics.quantum.state", "BraBase", "dual_class", "KetBase";
    GET_48, "sympy.physics.quantum.state", "Ket", "dual_class", "Bra";
    GET_49, "sympy.physics.quantum.state", "KetBase", "dual_class", "BraBase";
    GET_50, "sympy.physics.quantum.state", "OrthogonalBra", "dual_class", "OrthogonalKet";
    GET_51, "sympy.physics.quantum.state", "OrthogonalKet", "dual_class", "OrthogonalBra";
    GET_52, "sympy.physics.quantum.state", "TimeDepBra", "dual_class", "TimeDepKet";
    GET_53, "sympy.physics.quantum.state", "TimeDepKet", "dual_class", "TimeDepBra";
}
