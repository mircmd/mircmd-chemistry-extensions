// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! `mircmd:chemistry:volume_cube`, magic "MCVC":
//!
//! ```text
//! 8    nx            u32
//! 12   ny            u32
//! 16   nz            u32
//! 20   reserved      u32
//! 24   origin        f64[3]       bohr
//! 48   steps         f64[3][3]    step vectors, row i is the step along axis i
//! 120  comment1_len  u32
//! 124  comment2_len  u32
//! 128  comment1, comment2         UTF-8
//!      (padding to 8)
//!      values        f64[nx][ny][nz], z changes fastest (the order of .cube files)
//! ```

use crate::{align8, header, pad8, read_header, slice, str_at};

pub const MAGIC: [u8; 4] = *b"MCVC";
const STRINGS: usize = 128;

#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    pub comment1: &'a str,
    pub comment2: &'a str,
    pub origin: [f64; 3],
    pub steps: [[f64; 3]; 3],
    pub dims: [usize; 3],
    pub values: &'a [f64],
}

impl View<'_> {
    pub fn value(&self, x: usize, y: usize, z: usize) -> f64 {
        self.values[(x * self.dims[1] + y) * self.dims[2] + z]
    }
}

const WHAT: &str = "volume cube";

pub fn values_offset(comment1: &str, comment2: &str) -> usize {
    align8(STRINGS + comment1.len() + comment2.len())
}

pub fn view(data: &[u8]) -> Result<View<'_>, String> {
    if data.is_empty() {
        return Ok(View { comment1: "", comment2: "", origin: [0.0; 3], steps: [[0.0; 3]; 3], dims: [0; 3], values: &[] });
    }
    let (nx, ny) = read_header(data, MAGIC, WHAT)?;
    let words = slice::<u32>(data, 16, 2, WHAT)?;
    let dims = [nx as usize, ny as usize, words[0] as usize];
    let reals = slice::<f64>(data, 24, 12, WHAT)?;
    let lens = slice::<u32>(data, 120, 2, WHAT)?;
    let comment1 = str_at(data, STRINGS, lens[0] as usize, WHAT)?;
    let comment2 = str_at(data, STRINGS + lens[0] as usize, lens[1] as usize, WHAT)?;
    let count = dims[0].checked_mul(dims[1]).and_then(|n| n.checked_mul(dims[2])).ok_or("volume cube: too large")?;
    Ok(View {
        comment1,
        comment2,
        origin: [reals[0], reals[1], reals[2]],
        steps: [[reals[3], reals[4], reals[5]], [reals[6], reals[7], reals[8]], [reals[9], reals[10], reals[11]]],
        dims,
        values: slice(data, values_offset(comment1, comment2), count, WHAT)?,
    })
}

pub fn encode(
    comment1: &str,
    comment2: &str,
    origin: [f64; 3],
    steps: [[f64; 3]; 3],
    dims: [usize; 3],
    values: &[f64],
) -> Result<Vec<u8>, String> {
    if values.len() != dims[0] * dims[1] * dims[2] {
        return Err(format!("{WHAT}: {} values do not fill {dims:?}", values.len()));
    }
    let mut out = Vec::with_capacity(values_offset(comment1, comment2) + 8 * values.len());
    out.extend_from_slice(&header(MAGIC, dims[0] as u32, dims[1] as u32));
    out.extend_from_slice(&(dims[2] as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for v in origin.iter().chain(steps.iter().flatten()) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&(comment1.len() as u32).to_le_bytes());
    out.extend_from_slice(&(comment2.len() as u32).to_le_bytes());
    out.extend_from_slice(comment1.as_bytes());
    out.extend_from_slice(comment2.as_bytes());
    pad8(&mut out);
    for v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{aligned, as_bytes};

    #[test]
    fn round_trip() {
        let values: Vec<f64> = (0..24).map(|i| i as f64 * 0.5).collect();
        let steps = [[0.1, 0.0, 0.0], [0.0, 0.2, 0.0], [0.0, 0.0, 0.3]];
        let bytes = encode("first", "second line", [1.0, 2.0, 3.0], steps, [2, 3, 4], &values).unwrap();
        let words = aligned(&bytes);
        let v = view(as_bytes(&words, bytes.len())).unwrap();
        assert_eq!((v.comment1, v.comment2, v.dims), ("first", "second line", [2, 3, 4]));
        assert_eq!((v.origin, v.steps), ([1.0, 2.0, 3.0], steps));
        assert_eq!(v.value(1, 2, 3), 11.5);
        assert!(encode("", "", [0.0; 3], steps, [2, 2, 2], &values).is_err());
    }
}
