// SPDX-License-Identifier: MIT OR Apache-2.0
//! A mapping made by `SharedMemory::create` carries the owner-only DACL: it reads back as a
//! protected DACL with exactly one allow entry.
#![cfg(windows)]

use std::ptr::null_mut;

use tpt_window_shm::SharedMemory;
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, GetSecurityInfo, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::DACL_SECURITY_INFORMATION;
use windows_sys::Win32::System::Memory::{FILE_MAP_READ, OpenFileMappingW};

/// READ_CONTROL (winnt.h), needed to read a kernel object's security. Written out here so the
/// crate does not need the Storage feature only for a test.
const READ_CONTROL: u32 = 0x0002_0000;

#[test]
fn created_mapping_has_owner_only_dacl() {
    let name = format!("tpt-owner-only-test-{}", std::process::id());
    let _mem = SharedMemory::create(&name, 4096).expect("create");

    let wide: Vec<u16> = format!(r"Local\{name}")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: the name is NUL-terminated and outlives the call. Opening needs READ_CONTROL,
    // which the owner has under the DACL being tested.
    let handle = unsafe { OpenFileMappingW(READ_CONTROL | FILE_MAP_READ, 0, wide.as_ptr()) };
    assert!(
        !handle.is_null(),
        "could not open the mapping for reading its security"
    );

    let mut sd = null_mut();
    // SAFETY: `handle` is a valid kernel object handle; only the DACL is requested, and the
    // returned descriptor is freed below.
    let status = unsafe {
        GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            &mut sd,
        )
    };
    assert_eq!(status, 0, "GetSecurityInfo failed: {status}");

    let mut text = null_mut();
    // SAFETY: `sd` came from GetSecurityInfo. The string is freed with LocalFree below.
    let ok = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            sd,
            1,
            DACL_SECURITY_INFORMATION,
            &mut text,
            null_mut(),
        )
    };
    assert_ne!(ok, 0, "could not convert the descriptor to text");

    let sddl = {
        let mut len = 0;
        // SAFETY: the converted string is NUL-terminated.
        while unsafe { *text.add(len) } != 0 {
            len += 1;
        }
        let units = unsafe { std::slice::from_raw_parts(text, len) };
        String::from_utf16_lossy(units)
    };
    unsafe {
        LocalFree(text.cast());
        LocalFree(sd);
        CloseHandle(handle);
    }

    assert!(sddl.starts_with("D:P"), "DACL is not protected: {sddl}");
    assert_eq!(
        sddl.matches("(A;").count(),
        1,
        "expected exactly one allow entry: {sddl}"
    );
    // The kernel stores GA as the specific rights it stands for, so check the trustee only.
    assert!(
        sddl.contains(";;;OW)"),
        "expected the owner as the trustee: {sddl}"
    );
}
