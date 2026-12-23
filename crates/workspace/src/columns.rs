//! Shares the width of a table among its columns, for Word and Excel.

pub struct Column {
    /// What it needs at least, such as for its longest word. Grows while the room is shared.
    pub width: f64,
    /// More than this is of no use.
    pub most: f64,
    /// How wide the lines of every cell are, with the margins of the cell.
    pub cells: Vec<Vec<f64>>,
}

impl Column {
    /// How much lower the cells get when the column is wider. The square makes the highest ones count most.
    fn gain(&self, step: f64, margin: f64) -> f64 {
        if self.width >= self.most {
            return 0.0;
        }
        let height = |width: f64| -> f64 {
            let lines = |line: &f64| ((line - margin) / (width - margin)).max(1.0);
            let cells = self.cells.iter().map(|cell| cell.iter().map(lines).sum());
            cells.map(|lines: f64| lines * lines).sum()
        };
        height(self.width) - height(self.width + step)
    }
}

/// Gives the room to the columns in steps, always where it makes the table lowest. Returns what is left when no
/// column needs more.
pub fn share(columns: &mut [Column], mut room: f64, step: f64, margin: f64) -> f64 {
    let mut gains: Vec<f64> = columns
        .iter()
        .map(|column| column.gain(step, margin))
        .collect();
    while room >= step {
        let best = (0..columns.len()).max_by(|&a, &b| gains[a].total_cmp(&gains[b]));
        let Some(best) = best.filter(|&best| gains[best] > 0.0) else {
            break;
        };
        columns[best].width += step;
        gains[best] = columns[best].gain(step, margin);
        room -= step;
    }
    room
}
