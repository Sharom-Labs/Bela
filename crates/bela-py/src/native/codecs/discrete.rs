//! Mechanical Python views of descriptor-selected N6 data.
use super::PyCodec;
use bela_native::free_groups;
use bela_native::ops::combinatorics::objects;

pub(super) static GROUP: PyCodec = PyCodec {
    descriptor: free_groups::GROUP.descriptor(),
    encode: |host, _, value| {
        let data = free_groups::GROUP
            .retain(&value)
            .expect("free-group codec token");
        super::super::free_groups::wrap(host.python(), None, data).map(|object| object.unbind())
    },
};
pub(super) static WORD: PyCodec = PyCodec {
    descriptor: free_groups::WORD.descriptor(),
    encode: |host, _, value| {
        let data = free_groups::WORD
            .retain(&value)
            .expect("free-word codec token");
        super::super::free_groups::word(host.python(), data).map(|object| object.unbind())
    },
};
pub(super) static OBJECT: PyCodec = PyCodec {
    descriptor: objects::OBJECT.descriptor(),
    encode: |host, _, value| {
        let data = objects::OBJECT
            .get(&value)
            .expect("combinatorics codec token");
        super::super::combinatorics::to_py(host.python(), data).map(|object| object.unbind())
    },
};
