// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! The table of elements shared by the extensions: symbols, atomic numbers and covalent radii.
//!
//! Besides the 118 elements there are two dummy atoms the importers produce: X (-1) and Q (-2).

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Element {
    pub atomic_number: i32,
    pub symbol: &'static str,
    /// Å; 0 for the dummy atoms and where the table has no value (Cn and heavier).
    pub covalent_radius: f64,
}

const fn element(atomic_number: i32, symbol: &'static str, covalent_radius: f64) -> Element {
    Element {
        atomic_number,
        symbol,
        covalent_radius,
    }
}

const DUMMY: [Element; 2] = [element(-1, "X", 0.0), element(-2, "Q", 0.0)];

/// `ELEMENTS[n - 1]` is the element with atomic number `n`.
const ELEMENTS: [Element; 118] = [
    element(1, "H", 0.32),
    element(2, "He", 0.46),
    element(3, "Li", 1.33),
    element(4, "Be", 1.02),
    element(5, "B", 0.85),
    element(6, "C", 0.75),
    element(7, "N", 0.71),
    element(8, "O", 0.63),
    element(9, "F", 0.64),
    element(10, "Ne", 0.67),
    element(11, "Na", 1.55),
    element(12, "Mg", 1.39),
    element(13, "Al", 1.26),
    element(14, "Si", 1.16),
    element(15, "P", 1.11),
    element(16, "S", 1.03),
    element(17, "Cl", 0.99),
    element(18, "Ar", 0.96),
    element(19, "K", 1.96),
    element(20, "Ca", 1.71),
    element(21, "Sc", 1.48),
    element(22, "Ti", 1.36),
    element(23, "V", 1.34),
    element(24, "Cr", 1.22),
    element(25, "Mn", 1.19),
    element(26, "Fe", 1.16),
    element(27, "Co", 1.11),
    element(28, "Ni", 1.1),
    element(29, "Cu", 1.12),
    element(30, "Zn", 1.18),
    element(31, "Ga", 1.24),
    element(32, "Ge", 1.21),
    element(33, "As", 1.21),
    element(34, "Se", 1.16),
    element(35, "Br", 1.14),
    element(36, "Kr", 1.17),
    element(37, "Rb", 2.1),
    element(38, "Sr", 1.85),
    element(39, "Y", 1.63),
    element(40, "Zr", 1.54),
    element(41, "Nb", 1.47),
    element(42, "Mo", 1.38),
    element(43, "Tc", 1.28),
    element(44, "Ru", 1.25),
    element(45, "Rh", 1.25),
    element(46, "Pd", 1.2),
    element(47, "Ag", 1.28),
    element(48, "Cd", 1.36),
    element(49, "In", 1.42),
    element(50, "Sn", 1.4),
    element(51, "Sb", 1.4),
    element(52, "Te", 1.36),
    element(53, "I", 1.33),
    element(54, "Xe", 1.31),
    element(55, "Cs", 2.32),
    element(56, "Ba", 1.96),
    element(57, "La", 1.8),
    element(58, "Ce", 1.63),
    element(59, "Pr", 1.76),
    element(60, "Nd", 1.74),
    element(61, "Pm", 1.73),
    element(62, "Sm", 1.72),
    element(63, "Eu", 1.68),
    element(64, "Gd", 1.69),
    element(65, "Tb", 1.68),
    element(66, "Dy", 1.67),
    element(67, "Ho", 1.66),
    element(68, "Er", 1.65),
    element(69, "Tm", 1.64),
    element(70, "Yb", 1.7),
    element(71, "Lu", 1.62),
    element(72, "Hf", 1.52),
    element(73, "Ta", 1.46),
    element(74, "W", 1.37),
    element(75, "Re", 1.31),
    element(76, "Os", 1.29),
    element(77, "Ir", 1.22),
    element(78, "Pt", 1.23),
    element(79, "Au", 1.24),
    element(80, "Hg", 1.33),
    element(81, "Tl", 1.44),
    element(82, "Pb", 1.44),
    element(83, "Bi", 1.51),
    element(84, "Po", 1.45),
    element(85, "At", 1.47),
    element(86, "Rn", 1.42),
    element(87, "Fr", 2.23),
    element(88, "Ra", 2.01),
    element(89, "Ac", 1.86),
    element(90, "Th", 1.75),
    element(91, "Pa", 1.69),
    element(92, "U", 1.7),
    element(93, "Np", 1.71),
    element(94, "Pu", 1.72),
    element(95, "Am", 1.66),
    element(96, "Cm", 1.66),
    element(97, "Bk", 1.68),
    element(98, "Cf", 1.68),
    element(99, "Es", 1.65),
    element(100, "Fm", 1.67),
    element(101, "Md", 1.73),
    element(102, "No", 1.76),
    element(103, "Lr", 1.61),
    element(104, "Rf", 1.57),
    element(105, "Db", 1.49),
    element(106, "Sg", 1.43),
    element(107, "Bh", 1.41),
    element(108, "Hs", 1.34),
    element(109, "Mt", 1.29),
    element(110, "Ds", 1.28),
    element(111, "Rg", 1.21),
    element(112, "Cn", 0.0),
    element(113, "Nh", 0.0),
    element(114, "Fl", 0.0),
    element(115, "Mc", 0.0),
    element(116, "Lv", 0.0),
    element(117, "Ts", 0.0),
    element(118, "Og", 0.0),
];

/// The element with this atomic number, a dummy atom included.
pub fn by_number(atomic_number: i32) -> Option<&'static Element> {
    match atomic_number {
        1..=118 => Some(&ELEMENTS[atomic_number as usize - 1]),
        _ => DUMMY.iter().find(|e| e.atomic_number == atomic_number),
    }
}

/// The element with this symbol as files write it: exactly, "Cl" but not "CL" or "cl".
pub fn by_symbol(symbol: &str) -> Option<&'static Element> {
    all().find(|e| e.symbol == symbol)
}

/// The element with a symbol a person typed: surrounding spaces and the case are ignored, " cl" is
/// chlorine. Different symbols never differ only in case, so this cannot pick the wrong element.
pub fn by_typed_symbol(input: &str) -> Option<&'static Element> {
    let input = input.trim();
    all().find(|e| e.symbol.eq_ignore_ascii_case(input))
}

fn all() -> impl Iterator<Item = &'static Element> {
    ELEMENTS.iter().chain(DUMMY.iter())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_element_is_found_by_its_number_and_symbol() {
        for element in all() {
            assert_eq!(by_number(element.atomic_number), Some(element));
            assert_eq!(by_symbol(element.symbol), Some(element));
            assert_eq!(
                by_typed_symbol(&element.symbol.to_uppercase()),
                Some(element)
            );
        }
    }

    #[test]
    fn a_file_symbol_must_match_exactly() {
        assert_eq!(by_symbol("Cl").map(|e| e.atomic_number), Some(17));
        assert_eq!(by_symbol("cl"), None);
        assert_eq!(by_symbol(" Cl"), None);
        assert_eq!(by_symbol(""), None);
    }

    #[test]
    fn a_typed_symbol_ignores_case_and_spaces() {
        assert_eq!(by_typed_symbol(" cl ").map(|e| e.atomic_number), Some(17));
        assert_eq!(by_typed_symbol("x").map(|e| e.atomic_number), Some(-1));
        assert_eq!(by_typed_symbol("  "), None);
        assert_eq!(by_typed_symbol("Zz"), None);
    }

    #[test]
    fn unknown_numbers_have_no_element() {
        for number in [0, -3, 119, i32::MIN, i32::MAX] {
            assert_eq!(by_number(number), None);
        }
    }
}
