//! Damaged files with a right checksum: refused, or read as something that
//! can be written, but never a panic.

use bela_core::Context;

use crate::checksum::crc32;

#[test]
fn damage_is_refused_or_gives_a_value() {
    let bytes = |hex: &str| -> Vec<u8> {
        let digit = |i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
        (0..hex.len()).step_by(2).map(digit).collect()
    };
    let files: Vec<Vec<u8>> = include_str!("../tests/files/model.txt")
        .lines()
        .map(|line| bytes(line.split_once('\t').unwrap().1))
        .collect();
    let mut state = 5u64;
    let mut random = |n: usize| {
        // The generator of Knuth's MMIX.
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % n
    };
    let context = Context::new();
    let mut read = 0;
    for _ in 0..20_000 {
        let mut file = files[random(files.len())].clone();
        let end = file.len() - 4;
        for _ in 0..=random(3) {
            file[16 + random(end - 16)] = random(256) as u8;
        }
        let checksum = crc32(&file[..end]).to_le_bytes();
        file[end..].copy_from_slice(&checksum);
        if let Ok(values) = crate::read(&context, &file) {
            read += 1;
            let again = crate::write(&values).expect("what is read can be written");
            assert!(crate::read(&context, &again).is_ok());
        }
    }
    assert!((500..10_000).contains(&read), "{read}");
}
