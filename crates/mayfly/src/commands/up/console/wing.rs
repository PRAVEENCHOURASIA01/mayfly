use std::collections::BTreeMap;

type Point = (f64, f64);

const ROOT: Point = (0.02, 0.74);
const EDGE: [[Point; 4]; 4] = [
    [ROOT, (0.20, 0.42), (0.58, 0.08), (0.93, 0.05)],
    [(0.93, 0.05), (1.02, 0.12), (0.97, 0.36), (0.84, 0.56)],
    [(0.84, 0.56), (0.70, 0.78), (0.48, 0.95), (0.30, 0.93)],
    [(0.30, 0.93), (0.17, 0.92), (0.08, 0.84), ROOT],
];
const VEINS: [[Point; 4]; 6] = [
    [ROOT, (0.24, 0.47), (0.60, 0.17), (0.96, 0.13)],
    [ROOT, (0.26, 0.54), (0.62, 0.29), (0.96, 0.27)],
    [ROOT, (0.27, 0.61), (0.60, 0.44), (0.91, 0.43)],
    [ROOT, (0.26, 0.68), (0.54, 0.59), (0.82, 0.59)],
    [ROOT, (0.23, 0.74), (0.46, 0.74), (0.68, 0.75)],
    [ROOT, (0.19, 0.79), (0.34, 0.84), (0.50, 0.88)],
];
const CROSSINGS: [(usize, f64); 13] = [
    (0, 0.45),
    (0, 0.63),
    (0, 0.81),
    (1, 0.38),
    (1, 0.56),
    (1, 0.74),
    (1, 0.90),
    (2, 0.48),
    (2, 0.67),
    (2, 0.86),
    (3, 0.58),
    (3, 0.80),
    (4, 0.70),
];
const STEPS: u32 = 240;
const DOTS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub column: u16,
    pub row: u16,
    pub symbol: char,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wing {
    pub cells: Vec<Cell>,
}

impl Wing {
    pub fn draw(columns: u16, rows: u16) -> Self {
        let mut dots: BTreeMap<(u16, u16), u8> = BTreeMap::new();
        let width = f64::from(columns) * 2.0 - 1.0;
        let height = f64::from(rows) * 4.0 - 1.0;
        let mut mark = |(x, y): Point| {
            let across = (x.clamp(0.0, 1.0) * width).round() as u16;
            let down = (y.clamp(0.0, 1.0) * height).round() as u16;
            *dots.entry((across / 2, down / 4)).or_default() |=
                DOTS[usize::from(down % 4)][usize::from(across % 2)];
        };
        for curve in EDGE.iter().chain(&VEINS) {
            steps().for_each(|part| mark(along(curve, part)));
        }
        for (vein, place) in CROSSINGS {
            let from = along(&VEINS[vein], place);
            let to = along(&VEINS[vein + 1], place);
            steps().for_each(|part| mark(between(from, to, part)));
        }
        let mut cells: Vec<_> = dots
            .into_iter()
            .filter_map(|((column, row), dots)| {
                Some(Cell {
                    column,
                    row,
                    symbol: char::from_u32(0x2800 + u32::from(dots))?,
                })
            })
            .collect();
        cells.sort_by_key(|cell| (reach(cell, columns, rows), cell.row));
        Wing { cells }
    }

    pub fn lit(&self, percent: u8) -> usize {
        self.cells.len() * usize::from(percent.min(100)) / 100
    }
}

fn steps() -> impl Iterator<Item = f64> {
    (0..=STEPS).map(|step| f64::from(step) / f64::from(STEPS))
}

fn along(&[a, b, c, d]: &[Point; 4], part: f64) -> Point {
    let rest = 1.0 - part;
    let weights = [
        rest * rest * rest,
        3.0 * rest * rest * part,
        3.0 * rest * part * part,
        part * part * part,
    ];
    [a, b, c, d]
        .iter()
        .zip(weights)
        .fold((0.0, 0.0), |(x, y), (point, weight)| {
            (x + point.0 * weight, y + point.1 * weight)
        })
}

fn between(from: Point, to: Point, part: f64) -> Point {
    (
        from.0 + (to.0 - from.0) * part,
        from.1 + (to.1 - from.1) * part,
    )
}

fn reach(cell: &Cell, columns: u16, rows: u16) -> u32 {
    let across = f64::from(cell.column) / f64::from(columns.max(1)) - ROOT.0;
    let down = f64::from(cell.row) / f64::from(rows.max(1)) - ROOT.1;
    (across.hypot(down) * 1000.0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lit_part_is_the_percentage() {
        let wing = Wing::draw(36, 11);
        let all = wing.cells.len();
        assert!(all > 100);
        assert_eq!(wing.lit(0), 0);
        assert_eq!(wing.lit(45), all * 45 / 100);
        assert_eq!(wing.lit(100), all);
        assert_eq!(wing.lit(255), all);
    }

    #[test]
    fn every_cell_is_inside_the_drawing() {
        for (columns, rows) in [(36, 11), (60, 18), (1, 1)] {
            let wing = Wing::draw(columns, rows);
            assert!(
                wing.cells
                    .iter()
                    .all(|cell| cell.column < columns && cell.row < rows)
            );
        }
    }

    #[test]
    fn the_guest_wallpaper_is_the_same_wing() {
        let drawing = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../images/desktop/tree/usr/share/mayfly/wing.svg"
        ));
        let place = |(x, y): Point| format!("{:.1} {:.1}", 220.0 + x * 1000.0, 120.0 + y * 600.0);
        for [a, b, c, d] in EDGE.iter().chain(&VEINS) {
            let path = format!(
                "\"M{} C{} {} {}\"",
                place(*a),
                place(*b),
                place(*c),
                place(*d)
            );
            assert!(drawing.contains(&path), "{path}");
        }
        assert_eq!(drawing.matches(" L").count(), CROSSINGS.len());
    }

    #[test]
    fn it_fills_from_the_root_to_the_tip() {
        let wing = Wing::draw(36, 11);
        assert!(wing.cells[0].column < 4);
        assert!(wing.cells[wing.cells.len() - 1].column > 30);
    }
}
