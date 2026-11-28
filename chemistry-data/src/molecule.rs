// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! `mircmd:chemistry:molecule` (and the root of `mircmd:chemistry:unex`), magic "MCMO":
//!
//! ```text
//! 8   n            u32        number of atoms
//! 12  charge       i32
//! 16  atomic_num   i32[n]
//!     name_len     u32
//!     name         u8[name_len], UTF-8
//! ```

use crate::{HEADER_SIZE, extend, header, read_header, slice, str_at};

pub const MAGIC: [u8; 4] = *b"MCMO";

#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    pub charge: i32,
    pub atomic_num: &'a [i32],
    pub name: &'a str,
}

const WHAT: &str = "molecule";

pub fn view(data: &[u8]) -> Result<View<'_>, String> {
    if data.is_empty() {
        return Ok(View { charge: 0, atomic_num: &[], name: "" });
    }
    let (n, charge) = read_header(data, MAGIC, WHAT)?;
    let n = n as usize;
    let atomic_num = slice::<i32>(data, HEADER_SIZE, n, WHAT)?;
    let at = HEADER_SIZE + 4 * n;
    let name_len = *slice::<u32>(data, at, 1, WHAT)?.first().unwrap() as usize;
    Ok(View { charge: charge as i32, atomic_num, name: str_at(data, at + 4, name_len, WHAT)? })
}

pub fn encode(atomic_num: &[i32], charge: i32, name: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_SIZE + 4 * atomic_num.len() + 4 + name.len());
    out.extend_from_slice(&header(MAGIC, atomic_num.len() as u32, charge as u32));
    extend(&mut out, atomic_num, |v| (v as i64).to_le_bytes(), 4);
    out.extend_from_slice(&(name.len() as u32).to_le_bytes());
    out.extend_from_slice(name.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{aligned, as_bytes};

    #[test]
    fn round_trip() {
        let bytes = encode(&[6, 1, 1, 1, 1], -1, "methane");
        let words = aligned(&bytes);
        let v = view(as_bytes(&words, bytes.len())).unwrap();
        assert_eq!((v.charge, v.atomic_num, v.name), (-1, &[6, 1, 1, 1, 1][..], "methane"));
        assert_eq!(view(&[]).unwrap().name, "");
    }
}
