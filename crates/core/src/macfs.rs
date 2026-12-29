// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! macOS: what [`crate::fs::RealFs`] asks the system directly: the name an item is stored under
//! and whether a folder's names match whatever their case.

use std::ffi::{CStr, CString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

/// The name `path`'s item has on disk, without following a symlink; `None` if it can't be told.
pub(crate) fn stored_name(path: &Path) -> Option<String> {
    /// What `getattrlist` writes for `ATTR_CMN_NAME`: its own length, where the name is, then
    /// room for the name (at most 255 UTF-16 units, so 766 bytes of UTF-8 with the NUL).
    #[repr(C)]
    struct Answer {
        length: u32,
        name: libc::attrreference_t,
        bytes: [u8; 768],
    }
    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut wanted = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_NAME,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let mut answer = Answer {
        length: 0,
        name: libc::attrreference_t {
            attr_dataoffset: 0,
            attr_length: 0,
        },
        bytes: [0; 768],
    };
    // SAFETY: `c_path` is a NUL-terminated string, `wanted` asks for one attribute, and the
    // system writes at most the size given into `answer`; all are alive for the call.
    let failed = unsafe {
        libc::getattrlist(
            c_path.as_ptr(),
            (&raw mut wanted).cast(),
            (&raw mut answer).cast(),
            size_of::<Answer>(),
            libc::FSOPT_NOFOLLOW,
        )
    };
    if failed != 0 {
        return None;
    }
    // The offset counts from the reference itself, which lies just before `bytes`.
    let start = usize::try_from(answer.name.attr_dataoffset)
        .ok()?
        .checked_sub(size_of::<libc::attrreference_t>())?;
    let name = CStr::from_bytes_until_nul(answer.bytes.get(start..)?).ok()?;
    name.to_str().ok().map(str::to_owned)
}

/// Whether the disk `folder` is on matches names whatever their case, as APFS and HFS+ do unless
/// formatted as case-sensitive. A folder that can't be asked doesn't.
pub(crate) fn folds_case(folder: &Path) -> bool {
    let Ok(c_path) = CString::new(folder.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `c_path` is a NUL-terminated string alive for the call.
    unsafe { libc::pathconf(c_path.as_ptr(), libc::_PC_CASE_SENSITIVE) == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a disk that ignores case, an item asked for in another case is told by the name it has.
    #[test]
    fn the_stored_name_is_told() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("Report é.txt"), b"x").unwrap();
        let asked = tmp.path().join("report é.TXT");
        if folds_case(tmp.path()) {
            assert_eq!(stored_name(&asked).as_deref(), Some("Report é.txt"));
        } else {
            assert_eq!(stored_name(&asked), None);
        }
        assert_eq!(stored_name(&tmp.path().join("missing")), None);
    }
}
