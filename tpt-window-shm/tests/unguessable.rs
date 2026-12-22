// SPDX-License-Identifier: MIT OR Apache-2.0
//! Names from `unguessable_name` keep the prefix, carry 128 random bits, and work for a mapping.
#![cfg(windows)]

use std::collections::HashSet;

use tpt_window_shm::{SharedMemory, unguessable_name};

#[test]
fn name_has_prefix_and_128_random_bits_in_hex() {
    let name = unguessable_name("tpt-test").expect("name");
    let suffix = name.strip_prefix("tpt-test-").expect("prefix kept");
    assert_eq!(suffix.len(), 32, "128 bits as 32 hex digits: {name}");
    assert!(
        suffix
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
}

#[test]
fn names_differ_across_calls() {
    let names: HashSet<String> = (0..200)
        .map(|_| unguessable_name("tpt-test").expect("name"))
        .collect();
    assert_eq!(names.len(), 200, "200 generated names should all differ");
}

#[test]
fn generated_name_creates_and_opens_a_mapping() {
    let name = unguessable_name("tpt-test-map").expect("name");
    let _owner = SharedMemory::create(&name, 4096).expect("create");
    assert!(SharedMemory::open(&name, 4096).is_ok());
}
