//! Geometrical parameters of selected atoms, as in the Python visualizer: the same formulas and output.

use crate::shared_lib::periodic_table::get_element_by_number;
use crate::shared_lib::types::AtomicCoordinates;

type Point = [f64; 3];

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn distance(a: Point, b: Point) -> f64 {
    let d = sub(a, b);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// The angle (radians) between the lines 1-2 and 2-3.
fn angle(p1: Point, p2: Point, p3: Point) -> f64 {
    let (r1, r2, r3) = (distance(p1, p2), distance(p2, p3), distance(p1, p3));
    let cosine = (r1 * r1 + r2 * r2 - r3 * r3) / (2.0 * r1 * r2);
    if (-1.0..=1.0).contains(&cosine) {
        cosine.acos()
    } else {
        0.0
    }
}

/// The torsion angle (radians) between the planes 1-2-3 and 2-3-4.
fn torsion(p1: Point, p2: Point, p3: Point, p4: Point) -> f64 {
    let (ba, cb, dc) = (sub(p2, p1), sub(p3, p2), sub(p4, p3));
    let t = [
        ba[1] * cb[2] - cb[1] * ba[2],
        cb[0] * ba[2] - ba[0] * cb[2],
        ba[0] * cb[1] - cb[0] * ba[1],
    ];
    let u = [
        cb[1] * dc[2] - dc[1] * cb[2],
        dc[0] * cb[2] - cb[0] * dc[2],
        cb[0] * dc[1] - dc[0] * cb[1],
    ];
    let rtru = ((t[0] * t[0] + t[1] * t[1] + t[2] * t[2]) * (u[0] * u[0] + u[1] * u[1] + u[2] * u[2])).sqrt();
    if rtru < 1.0e-12 {
        return 0.0;
    }
    let cosine = ((t[0] * u[0] + t[1] * u[1] + t[2] * u[2]) / rtru).clamp(-1.0, 1.0);
    let geometry = cosine.acos();
    if ba[0] * u[0] + ba[1] * u[1] + ba[2] * u[2] < 0.0 {
        -geometry
    } else {
        geometry
    }
}

/// The out-of-plane angle (radians) between the plane 2-3-4 and the vector 2-1.
fn out_of_plane(p1: Point, p2: Point, p3: Point, p4: Point) -> f64 {
    let (p32, p42, p12) = (sub(p3, p2), sub(p4, p2), sub(p1, p2));
    let t = [
        p32[1] * p42[2] - p42[1] * p32[2],
        p42[0] * p32[2] - p32[0] * p42[2],
        p32[0] * p42[1] - p42[0] * p32[1],
    ];
    let rtru =
        ((t[0] * t[0] + t[1] * t[1] + t[2] * t[2]) * (p12[0] * p12[0] + p12[1] * p12[1] + p12[2] * p12[2])).sqrt();
    if rtru < 1.0e-12 {
        return 0.0;
    }
    let cosine = ((t[0] * p12[0] + t[1] * p12[1] + t[2] * p12[2]) / rtru).clamp(-1.0, 1.0);
    std::f64::consts::FRAC_PI_2 - cosine.acos()
}

/// The atoms of a calculation: their coordinates, and `selected` in the order of selection.
pub struct Atoms<'a> {
    pub data: &'a AtomicCoordinates,
    pub selected: Vec<usize>,
}

impl Atoms<'_> {
    fn point(&self, i: usize) -> Point {
        [self.data.x[i], self.data.y[i], self.data.z[i]]
    }

    fn name(&self, i: usize) -> String {
        let symbol = get_element_by_number(self.data.atomic_num[i]).map_or(String::new(), |e| e.symbol.to_string());
        format!("{symbol}{}", i + 1)
    }

    /// The last `N` selected atoms.
    fn last<const N: usize>(&self, error: &str) -> Result<[usize; N], String> {
        let start = self.selected.len().checked_sub(N).ok_or_else(|| error.to_string())?;
        Ok(std::array::from_fn(|i| self.selected[start + i]))
    }

    pub fn distance(&self) -> Result<String, String> {
        let [a, b] = self.last("At least two atoms must be selected!")?;
        Ok(format!(
            "r({}-{})={:.3}",
            self.name(a),
            self.name(b),
            distance(self.point(a), self.point(b))
        ))
    }

    pub fn angle(&self) -> Result<String, String> {
        let [a, b, c] = self.last("At least three atoms must be selected!")?;
        let value = angle(self.point(a), self.point(b), self.point(c)).to_degrees();
        Ok(format!(
            "a({}-{}-{})={value:.1}",
            self.name(a),
            self.name(b),
            self.name(c)
        ))
    }

    pub fn torsion(&self) -> Result<String, String> {
        let [a, b, c, d] = self.last("At least four atoms must be selected!")?;
        let value = torsion(self.point(a), self.point(b), self.point(c), self.point(d)).to_degrees();
        Ok(format!(
            "t({}-{}-{}-{})={value:.1}",
            self.name(a),
            self.name(b),
            self.name(c),
            self.name(d)
        ))
    }

    pub fn out_of_plane(&self) -> Result<String, String> {
        let [a, b, c, d] = self.last("At least four atoms must be selected!")?;
        let value = out_of_plane(self.point(a), self.point(b), self.point(c), self.point(d)).to_degrees();
        Ok(format!(
            "o({}-{}<{}/{})={value:.1}",
            self.name(a),
            self.name(b),
            self.name(c),
            self.name(d)
        ))
    }

    /// Distance, angle or torsion angle by the number of selected atoms.
    pub fn auto(&self) -> Result<String, String> {
        match self.selected.len() {
            2 => self.distance(),
            3 => self.angle(),
            4 => self.torsion(),
            _ => Err("Two, three or four atoms must be selected!".to_string()),
        }
    }

    /// All parameters of the fragments formed by the bonds between selected atoms.
    pub fn all_parameters(&self, bonds: &[(usize, usize)]) -> String {
        let is_selected = |i: usize| self.selected.contains(&i);
        let distances: Vec<(usize, usize)> = bonds
            .iter()
            .copied()
            .filter(|&(a, b)| is_selected(a) && is_selected(b))
            .collect();

        let mut angles: Vec<[usize; 3]> = Vec::new();
        for (i, &(a1, a2)) in distances.iter().enumerate() {
            for &(b1, b2) in &distances[i + 1..] {
                if a1 == b1 {
                    angles.push([a2, a1, b2]);
                } else if a2 == b1 {
                    angles.push([a1, a2, b2]);
                } else if a1 == b2 {
                    angles.push([a2, a1, b1]);
                } else if a2 == b2 {
                    angles.push([a1, a2, b1]);
                }
            }
        }
        let angle_value = |[a, b, c]: [usize; 3]| angle(self.point(a), self.point(b), self.point(c)).to_degrees();
        // the bonds beyond the angle
        let outside = |[a, b, c]: [usize; 3], (d1, d2): (usize, usize)| {
            !((d1 == a || d1 == b || d1 == c) && (d2 == a || d2 == b || d2 == c))
        };

        let mut torsions: Vec<[usize; 4]> = Vec::new();
        let mut planes: Vec<[usize; 4]> = Vec::new();
        for &triple in angles.iter().filter(|&&triple| angle_value(triple) < 175.0) {
            let [a, b, c] = triple;
            for (j, &(d1, d2)) in distances.iter().enumerate() {
                if !outside(triple, (d1, d2)) {
                    continue;
                }
                let new_torsion = if a == d1 {
                    Some([d2, a, b, c])
                } else if a == d2 {
                    Some([d1, a, b, c])
                } else if c == d1 {
                    Some([a, b, c, d2])
                } else if c == d2 {
                    Some([a, b, c, d1])
                } else {
                    None
                };
                if let Some(t) = new_torsion {
                    if !torsions.contains(&t) && !torsions.contains(&[t[3], t[2], t[1], t[0]]) {
                        torsions.push(t);
                    }
                }
                let plane = if b == d1 {
                    Some([d2, b, a, c])
                } else if b == d2 {
                    Some([d1, b, a, c])
                } else {
                    None
                };
                if let Some(p) = plane {
                    // the first atom must be terminal
                    let bonded_elsewhere = distances
                        .iter()
                        .enumerate()
                        .any(|(k, &(k1, k2))| k != j && (k1 == p[0] || k2 == p[0]));
                    if !bonded_elsewhere {
                        planes.push(p);
                    }
                }
            }
        }

        let mut parts: Vec<String> = Vec::new();
        for &(a, b) in &distances {
            parts.push(format!(
                "r({}-{})={:.3}",
                self.name(a),
                self.name(b),
                distance(self.point(a), self.point(b))
            ));
        }
        for &triple in &angles {
            let [a, b, c] = triple;
            parts.push(format!(
                "a({}-{}-{})={:.1}",
                self.name(a),
                self.name(b),
                self.name(c),
                angle_value(triple)
            ));
        }
        for &[a, b, c, d] in &torsions {
            let value = torsion(self.point(a), self.point(b), self.point(c), self.point(d)).to_degrees();
            parts.push(format!(
                "t({}-{}-{}-{})={value:.1}",
                self.name(a),
                self.name(b),
                self.name(c),
                self.name(d)
            ));
        }
        for &[a, b, c, d] in &planes {
            let value = out_of_plane(self.point(a), self.point(b), self.point(c), self.point(d)).to_degrees();
            if value.abs() <= 10.0 {
                parts.push(format!(
                    "o({}-{}<{}/{})={value:.1}",
                    self.name(a),
                    self.name(b),
                    self.name(c),
                    self.name(d)
                ));
            }
        }
        parts.join(", ")
    }
}
