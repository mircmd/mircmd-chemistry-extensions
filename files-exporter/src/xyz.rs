use mircmd_chemistry_data::atomic_coordinates::{self, Layout, View};
use serde::Deserialize;
use serde_json::Value;
use std::fmt::Write;

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    title: String,
    precision: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            title: String::new(),
            precision: 14,
        }
    }
}

const SYMBOLS: &[&str] = &[
    "", "H", "He", "Li", "Be", "B", "C", "N", "O", "F", "Ne", "Na", "Mg", "Al", "Si", "P", "S",
    "Cl", "Ar", "K", "Ca", "Sc", "Ti", "V", "Cr", "Mn", "Fe", "Co", "Ni", "Cu", "Zn", "Ga", "Ge",
    "As", "Se", "Br", "Kr", "Rb", "Sr", "Y", "Zr", "Nb", "Mo", "Tc", "Ru", "Rh", "Pd", "Ag", "Cd",
    "In", "Sn", "Sb", "Te", "I", "Xe", "Cs", "Ba", "La", "Ce", "Pr", "Nd", "Pm", "Sm", "Eu", "Gd",
    "Tb", "Dy", "Ho", "Er", "Tm", "Yb", "Lu", "Hf", "Ta", "W", "Re", "Os", "Ir", "Pt", "Au", "Hg",
    "Tl", "Pb", "Bi", "Po", "At", "Rn", "Fr", "Ra", "Ac", "Th", "Pa", "U", "Np", "Pu", "Am", "Cm",
    "Bk", "Cf", "Es", "Fm", "Md", "No", "Lr", "Rf", "Db", "Sg", "Bh", "Hs", "Mt", "Ds", "Rg", "Cn",
    "Nh", "Fl", "Mc", "Lv", "Ts", "Og",
];

fn symbol(number: i32) -> Result<&'static str, String> {
    match number {
        -1 => Ok("X"),
        -2 => Ok("Q"),
        1..=118 => Ok(SYMBOLS[number as usize]),
        _ => Err(format!("Invalid atomic number: {number}")),
    }
}

fn validate(coordinates: &View, settings: &Settings) -> Result<(), String> {
    if settings.precision > 16 || settings.title.contains(['\r', '\n']) {
        return Err(
            "Precision must be between 0 and 16 and the title must be a single line".into(),
        );
    }
    for number in coordinates.atomic_num {
        symbol(*number)?;
    }
    if coordinates
        .x
        .iter()
        .chain(coordinates.y)
        .chain(coordinates.z)
        .any(|v| !v.is_finite())
    {
        return Err("Coordinates must be finite numbers".into());
    }
    Ok(())
}

/// `data` is the node's data, read in place (it is mapped from shared memory); `settings` is a
/// JSON object valid against schemas/xyz.schema.json, missing values take the defaults.
pub fn render(data: &[u8], settings: &Value) -> Result<String, String> {
    let coordinates = atomic_coordinates::view(data)?;
    if !data.is_empty() && data.len() != Layout::new(coordinates.len()).size {
        return Err("Unexpected trailing bytes in atomic coordinates".into());
    }
    // an object, not a list: serde would read a struct from a list too
    let settings = settings.as_object().ok_or("Invalid XYZ settings: not an object")?;
    let settings: Settings = serde_json::from_value(Value::Object(settings.clone()))
        .map_err(|error| format!("Invalid XYZ settings: {error}"))?;
    validate(&coordinates, &settings)?;
    let mut output = format!("{}\n{}\n", coordinates.atomic_num.len(), settings.title);
    for (i, number) in coordinates.atomic_num.iter().enumerate() {
        writeln!(
            output,
            "{:<6} {:>20.*} {:>20.*} {:>20.*}",
            symbol(*number)?,
            settings.precision,
            coordinates.x[i],
            settings.precision,
            coordinates.y[i],
            settings.precision,
            coordinates.z[i]
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Node data as the host provides it: at an 8-byte aligned address.
    fn aligned(bytes: &[u8]) -> Vec<u64> {
        let mut words = vec![0u64; bytes.len().div_ceil(8)];
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), words.as_mut_ptr() as *mut u8, bytes.len()) };
        words
    }

    fn render_bytes(bytes: &[u8], settings: &str) -> Result<String, String> {
        let words = aligned(bytes);
        let data = unsafe { std::slice::from_raw_parts(words.as_ptr() as *const u8, bytes.len()) };
        render(data, &serde_json::from_str(settings).unwrap())
    }

    fn atom(number: i32, x: f64) -> Vec<u8> {
        atomic_coordinates::encode(&[number], &[x], &[-2.5], &[0.0]).unwrap()
    }

    #[test]
    fn exports_with_settings() {
        let output = render_bytes(&atom(8, 1.25), r#"{"title":"Вода", "precision":3}"#).unwrap();
        assert_eq!(output.lines().take(2).collect::<Vec<_>>(), ["1", "Вода"]);
        assert_eq!(output.lines().nth(2).unwrap().split_whitespace().collect::<Vec<_>>(), ["O", "1.250", "-2.500", "0.000"]);
    }

    #[test]
    fn rejects_corrupt_objects() {
        assert!(render_bytes(&atom(8, f64::NAN), "{}").is_err());
        assert!(render_bytes(&atom(119, 1.0), "{}").is_err());
        assert!(render_bytes(b"broken data, not a layout", "{}").is_err());
        let bytes = atom(8, 1.0);
        assert!(render_bytes(&bytes[..bytes.len() - 1], "{}").is_err());
    }

    #[test]
    fn rejects_invalid_settings_and_trailing_bytes() {
        let mut bytes = atom(8, 1.0);
        for settings in [r#"{"precision":17}"#, r#"{"title":"a\nb"}"#, r#"{"extra":true}"#, "[]"] {
            assert!(render_bytes(&bytes, settings).is_err());
        }
        bytes.push(0);
        assert!(render_bytes(&bytes, "{}").is_err());
    }

    #[test]
    fn supports_defaults_empty_objects_and_dummy_atoms() {
        assert_eq!(render_bytes(&[], "{}").unwrap(), "0\n\n");
        for number in [-2, -1, 1, 118] {
            assert!(render_bytes(&atom(number, 1.0), "{}").is_ok());
        }
    }
}
