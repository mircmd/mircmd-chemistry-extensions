// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! `mircmd:chemistry:atomic_coordinates`, magic "MCAC":
//!
//! ```text
//! 8   n            u32        number of atoms
//! 12  reserved     u32
//! 16  atomic_num   i32[n]     -1 and -2 are dummy atoms X and Q
//!     (padding to 8)
//!     x            f64[n]     angstrom
//!     y            f64[n]
//!     z            f64[n]
//! ```

use crate::{HEADER_SIZE, align8, extend, header, pad8, read_header, slice};

pub const MAGIC: [u8; 4] = *b"MCAC";

/// Byte offsets of the arrays for `n` atoms: a program edits a value in place by writing at
/// `x + 8 * index` and so on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub n: usize,
    pub atomic_num: usize,
    pub x: usize,
    pub y: usize,
    pub z: usize,
    pub size: usize,
}

impl Layout {
    pub fn new(n: usize) -> Self {
        let x = align8(HEADER_SIZE + 4 * n);
        Layout { n, atomic_num: HEADER_SIZE, x, y: x + 8 * n, z: x + 16 * n, size: x + 24 * n }
    }

    /// Offset of coordinate `axis` (0 x, 1 y, 2 z) of atom `index`.
    pub fn coordinate(&self, axis: usize, index: usize) -> usize {
        [self.x, self.y, self.z][axis] + 8 * index
    }
}

/// The arrays, read in place.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    pub atomic_num: &'a [i32],
    pub x: &'a [f64],
    pub y: &'a [f64],
    pub z: &'a [f64],
}

impl View<'_> {
    pub fn len(&self) -> usize {
        self.atomic_num.len()
    }

    pub fn is_empty(&self) -> bool {
        self.atomic_num.is_empty()
    }
}

const WHAT: &str = "atomic coordinates";

pub fn view(data: &[u8]) -> Result<View<'_>, String> {
    if data.is_empty() {
        return Ok(View { atomic_num: &[], x: &[], y: &[], z: &[] });
    }
    let (n, _) = read_header(data, MAGIC, WHAT)?;
    let layout = Layout::new(n as usize);
    if data.len() < layout.size {
        return Err(format!("{WHAT}: {} bytes is too short for {n} atoms", data.len()));
    }
    let n = n as usize;
    Ok(View {
        atomic_num: slice(data, layout.atomic_num, n, WHAT)?,
        x: slice(data, layout.x, n, WHAT)?,
        y: slice(data, layout.y, n, WHAT)?,
        z: slice(data, layout.z, n, WHAT)?,
    })
}

pub fn encode(atomic_num: &[i32], x: &[f64], y: &[f64], z: &[f64]) -> Result<Vec<u8>, String> {
    let n = atomic_num.len();
    if [x.len(), y.len(), z.len()] != [n; 3] {
        return Err(format!("{WHAT}: the arrays have different lengths"));
    }
    let layout = Layout::new(n);
    let mut out = Vec::with_capacity(layout.size);
    out.extend_from_slice(&header(MAGIC, n as u32, 0));
    extend(&mut out, atomic_num, |v| (v as i64).to_le_bytes(), 4);
    pad8(&mut out);
    for axis in [x, y, z] {
        extend(&mut out, axis, f64::to_le_bytes, 8);
    }
    debug_assert_eq!(out.len(), layout.size);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{aligned, as_bytes};

    #[test]
    fn round_trip() {
        let bytes = encode(&[8, 1, -1], &[0.0, 0.75, 1.5], &[0.0, 0.5, -1.0], &[0.1, 0.2, 0.3]).unwrap();
        assert_eq!(bytes.len(), Layout::new(3).size);
        assert_eq!(Layout::new(3).x, 32);
        let words = aligned(&bytes);
        let v = view(as_bytes(&words, bytes.len())).unwrap();
        assert_eq!(v.atomic_num, &[8, 1, -1]);
        assert_eq!(v.x, &[0.0, 0.75, 1.5]);
        assert_eq!(v.y, &[0.0, 0.5, -1.0]);
        assert_eq!(v.z, &[0.1, 0.2, 0.3]);
    }

    #[test]
    fn empty_and_invalid() {
        assert!(view(&[]).unwrap().is_empty());
        let bytes = encode(&[6], &[1.0], &[2.0], &[3.0]).unwrap();
        let words = aligned(&bytes);
        assert!(view(as_bytes(&words, bytes.len() - 1)).is_err());
        let mut wrong = bytes.clone();
        wrong[0] = b'X';
        let words = aligned(&wrong);
        assert!(view(as_bytes(&words, wrong.len())).is_err());
        assert!(encode(&[6], &[1.0, 2.0], &[2.0], &[3.0]).is_err());
    }
}
