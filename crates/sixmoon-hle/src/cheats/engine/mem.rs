//! Reads and writes of our own process that fail instead of faulting where nothing is mapped: every
//! read of the title's objects goes through here, so a wrong pointer (another build, an object gone)
//! is an error and not a crash.
//!
//! After GHST Trainer's `mem.rs` (yrndeen/ghst-trainer, GPL-3.0-or-later), itself the `mem` module
//! of Mandy's `player.rs`.

/// Fills `out` from `address`; false when any of it does not read.
pub(super) fn read(address: usize, out: &mut [u8]) -> bool {
    if address == 0 || out.is_empty() {
        return false;
    }
    imp::read(address, out)
}

pub(super) fn read_vec(address: usize, len: usize) -> Option<Vec<u8>> {
    let mut data = vec![0u8; len];
    read(address, &mut data).then_some(data)
}

pub(super) fn read_u8(address: usize) -> Option<u8> {
    let mut b = [0u8; 1];
    read(address, &mut b).then_some(b[0])
}

pub(super) fn read_u32(address: usize) -> Option<u32> {
    let mut b = [0u8; 4];
    read(address, &mut b).then(|| u32::from_le_bytes(b))
}

pub(super) fn read_u64(address: usize) -> Option<u64> {
    let mut b = [0u8; 8];
    read(address, &mut b).then(|| u64::from_le_bytes(b))
}

pub(super) fn read_ptr(address: usize) -> Option<usize> {
    read_u64(address).and_then(|v| usize::try_from(v).ok())
}

/// Writes `data` at `address`; false when any of it is not written.
pub(super) fn write(address: usize, data: &[u8]) -> bool {
    if address == 0 || data.is_empty() {
        return false;
    }
    imp::write(address, data)
}

/// Whether `p` can be a pointer to one of the title's objects: in the user half, aligned to 8.
pub(super) fn plausible(p: usize) -> bool {
    (0x1_0000..0x7FFF_FFFF_0000).contains(&p) && p & 7 == 0
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    pub(super) fn read(address: usize, out: &mut [u8]) -> bool {
        let mut got = 0usize;
        // SAFETY: a read of our own process into a buffer of `out.len()` bytes; the call checks the
        // source and fails where it is not readable.
        let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), address as *const _, out.as_mut_ptr().cast(), out.len(), &mut got) };
        ok != 0 && got == out.len()
    }

    pub(super) fn write(address: usize, data: &[u8]) -> bool {
        let mut put = 0usize;
        // SAFETY: a write into our own process from a buffer of `data.len()` bytes; the call checks
        // the destination and fails where it is not writable. What is written where is the caller's.
        let ok = unsafe { WriteProcessMemory(GetCurrentProcess(), address as *const _, data.as_ptr().cast(), data.len(), &mut put) };
        ok != 0 && put == data.len()
    }
}

#[cfg(not(windows))]
mod imp {
    pub(super) fn read(_address: usize, _out: &mut [u8]) -> bool {
        false
    }

    pub(super) fn write(_address: usize, _data: &[u8]) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn our_own_memory_reads_and_nothing_does_not() {
        let mut here = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let at = here.as_ptr() as usize;
        assert_eq!(read_u32(at), Some(0x0403_0201));
        assert_eq!(read_u64(at), Some(0x0807_0605_0403_0201));
        assert!(write(at, &[9, 9]));
        assert_eq!(read_vec(at, 3), Some(vec![9, 9, 3]));
        std::hint::black_box(&mut here)[0] = 0;
        assert_eq!(read_u8(at), Some(0));
        assert_eq!(read_u32(0), None);
        assert_eq!(read_u32(0x10), None, "nothing is mapped there");
        assert!(!write(0x10, &[1]));
    }

    #[test]
    fn plausible_pointers_are_user_space_and_aligned() {
        assert!(plausible(0x1_0000) && plausible(0x7FF6_1234_5678));
        assert!(!plausible(0) && !plausible(0xFFFF) && !plausible(0x1_0004) && !plausible(0xFFFF_8000_0000_0000));
    }
}
