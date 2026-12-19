use super::*;
#[test]
fn aliases_own_the_state_and_copies_are_distinct() {
    let a = Shared::new("counter", 0_usize);
    let object = a.object();
    let b = object.typed::<usize>().unwrap();
    assert!(a.object().is(&b.object()));
    assert!(object.typed::<String>().is_none());
    drop(a);
    *b.lock().unwrap() += 1;
    assert_eq!(*object.typed::<usize>().unwrap().lock().unwrap(), 1);
    assert!(!b.object().is(&Shared::new("counter", 1_usize).object()));
}
#[test]
fn aliases_are_synchronized_across_threads() {
    let state = Shared::new("counter", 0_usize);
    let threads: Vec<_> = (0..2)
        .map(|_| {
            let alias = state.clone();
            std::thread::spawn(move || {
                for _ in 0..100 {
                    *alias.lock().unwrap() += 1;
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    assert_eq!(*state.lock().unwrap(), 200);
}
