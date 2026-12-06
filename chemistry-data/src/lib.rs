// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Chemistry data shared by the extensions: the binary layouts of the node types and the table of
//! elements (`elements`).
//!
//! A node's data lives once in the host's shared memory and is mapped read-only into every
//! extension that works with it, so it must be readable in place: no decoding into owned
//! structures. Every layout is a 16-byte header followed by contiguous little-endian arrays,
//! each aligned to its element size (f64 arrays to 8 bytes):
//!
//! ```text
//! 0   magic    [u8; 4]   identifies the type and the layout
//! 4   version  u16       1
//! 6   reserved u16       0
//! 8   a        u32       type-specific (e.g. the number of atoms)
//! 12  b        u32       type-specific
//! 16  arrays...
//! ```
//!
//! Empty data (0 bytes) is a valid empty object of any type. See README.md for the layouts.

pub mod atomic_coordinates;
pub mod elements;
pub mod molecule;
pub mod volume_cube;

pub const HEADER_SIZE: usize = 16;
pub const VERSION: u16 = 1;

pub const ATOMIC_COORDINATES: &str = "mircmd:chemistry:atomic_coordinates";
pub const ATOMIC_COORDINATES_GROUP: &str = "mircmd:chemistry:atomic_coordinates_group";
pub const MOLECULE: &str = "mircmd:chemistry:molecule";
pub const UNEX: &str = "mircmd:chemistry:unex";
pub const VOLUME_CUBE: &str = "mircmd:chemistry:volume_cube";

#[cfg(not(target_endian = "little"))]
compile_error!("the layouts are little-endian");

pub(crate) const fn align8(n: usize) -> usize {
    (n + 7) & !7
}

pub(crate) fn header(magic: [u8; 4], a: u32, b: u32) -> [u8; HEADER_SIZE] {
    let mut h = [0u8; HEADER_SIZE];
    h[0..4].copy_from_slice(&magic);
    h[4..6].copy_from_slice(&VERSION.to_le_bytes());
    h[8..12].copy_from_slice(&a.to_le_bytes());
    h[12..16].copy_from_slice(&b.to_le_bytes());
    h
}

/// Checks the header and returns its two type-specific fields.
pub(crate) fn read_header(data: &[u8], magic: [u8; 4], what: &str) -> Result<(u32, u32), String> {
    if data.len() < HEADER_SIZE {
        return Err(format!("{what}: {} bytes is too short for the header", data.len()));
    }
    if data[0..4] != magic {
        return Err(format!("{what}: unknown layout (magic {:?})", &data[0..4]));
    }
    let version = u16::from_le_bytes([data[4], data[5]]);
    if version != VERSION {
        return Err(format!("{what}: layout version {version} is not supported"));
    }
    let word = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
    Ok((word(8), word(12)))
}

/// A typed view of `count` elements at `offset`, without copying.
pub(crate) fn slice<'a, T: Copy>(data: &'a [u8], offset: usize, count: usize, what: &str) -> Result<&'a [T], String> {
    let size = std::mem::size_of::<T>();
    let end = count.checked_mul(size).and_then(|n| n.checked_add(offset));
    match end {
        Some(end) if end <= data.len() => {}
        _ => return Err(format!("{what}: the data is shorter than its header says")),
    }
    let ptr = data[offset..].as_ptr();
    if !(ptr as usize).is_multiple_of(std::mem::align_of::<T>()) {
        return Err(format!("{what}: the data is not aligned to {} bytes", std::mem::align_of::<T>()));
    }
    // SAFETY: bounds and alignment are checked above; i32/u32/f64 accept any bit pattern.
    Ok(unsafe { std::slice::from_raw_parts(ptr as *const T, count) })
}

pub(crate) fn str_at<'a>(data: &'a [u8], offset: usize, len: usize, what: &str) -> Result<&'a str, String> {
    let bytes = data.get(offset..offset + len).ok_or_else(|| format!("{what}: a string is out of range"))?;
    std::str::from_utf8(bytes).map_err(|_| format!("{what}: a string is not valid UTF-8"))
}

pub(crate) fn extend<T: Copy>(out: &mut Vec<u8>, values: &[T], to_le: impl Fn(T) -> [u8; 8], width: usize) {
    for &v in values {
        out.extend_from_slice(&to_le(v)[..width]);
    }
}

pub(crate) fn pad8(out: &mut Vec<u8>) {
    out.resize(align8(out.len()), 0);
}

/// Test helper: a copy of `bytes` at an 8-byte aligned address, as shared memory is.
#[cfg(test)]
pub(crate) fn aligned(bytes: &[u8]) -> Vec<u64> {
    let mut words = vec![0u64; bytes.len().div_ceil(8)];
    // SAFETY: the words cover at least bytes.len() bytes.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), words.as_mut_ptr() as *mut u8, bytes.len()) };
    words
}

#[cfg(test)]
pub(crate) fn as_bytes(words: &[u64], len: usize) -> &[u8] {
    // SAFETY: a u64 slice is readable as bytes; len never exceeds its size here.
    unsafe { std::slice::from_raw_parts(words.as_ptr() as *const u8, len) }
}
