//! Where a file went while it was open: another program moved it, or
//! renamed a folder over it, and the file's own handle still knows.

use std::path::PathBuf;

/// Whether `where_now` can answer here, and so whether a file is worth
/// holding open to follow. Windows cannot, and there a folder is not let
/// be renamed while a file in it is open: held, the file's folder could
/// not be renamed by the agent or the person at all.
pub const CAN_FOLLOW: bool = cfg!(any(target_os = "macos", target_os = "linux"));

/// Where an open file is now, as the system knows it: a file renamed or
/// moved, or a folder over it renamed, by another program (the agent, the
/// Finder) is still the file the handle has open. macOS asks the handle
/// (`F_GETPATH`), Linux its entry in `/proc/self/fd`. None on Windows,
/// where a file moved by another program is found again only when opened
/// again, and for a file no longer anywhere.
pub fn where_now(file: &std::fs::File) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::io::AsRawFd;
        let mut buf = vec![0u8; libc::PATH_MAX as usize];
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, buf.as_mut_ptr()) } == -1 {
            return None;
        }
        let end = buf.iter().position(|b| *b == 0)?;
        Some(PathBuf::from(std::ffi::OsStr::from_bytes(&buf[..end])))
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::io::AsRawFd;
        let path = std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd())).ok()?;
        // A file removed is named "<path> (deleted)" there.
        (!path.to_string_lossy().ends_with(" (deleted)")).then_some(path)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = file;
        None
    }
}
