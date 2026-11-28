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

/// Dummy atoms used by the importers.
const DUMMY: &[(i32, &str)] = &[(-1, "X"), (-2, "Q")];

pub fn symbol(number: i32) -> Option<&'static str> {
    match number {
        1..=118 => Some(SYMBOLS[number as usize]),
        _ => DUMMY.iter().find(|(n, _)| *n == number).map(|(_, s)| *s),
    }
}

/// Case-insensitive lookup, matching the importers' symbol parsing.
pub fn atomic_number(symbol: &str) -> Option<i32> {
    let symbol = symbol.trim();
    if symbol.is_empty() {
        return None;
    }
    if let Some((number, _)) = DUMMY.iter().find(|(_, s)| s.eq_ignore_ascii_case(symbol)) {
        return Some(*number);
    }
    SYMBOLS
        .iter()
        .skip(1)
        .position(|s| s.eq_ignore_ascii_case(symbol))
        .map(|i| i as i32 + 1)
}

