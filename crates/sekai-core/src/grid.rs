//! A row or a column put into a comma- or tab-separated file, or taken out
//! of it, every other cell left as it is written: its quotes, its line ends
//! and what is around it. A line with nothing on it is no row, as in
//! `files::table`.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridEdit {
    RowAbove,
    RowBelow,
    ColumnLeft,
    ColumnRight,
    RowOut,
    ColumnOut,
}

/// Each row of `text` by its cells' places, and where its line ends with
/// the break after it.
fn places(text: &str, sep: char) -> Vec<(Vec<Range<usize>>, usize)> {
    let bytes = text.as_bytes();
    let sep = sep as u8;
    let mut i = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let (mut rows, mut cells, mut start, mut quoted) = (Vec::new(), Vec::new(), i, false);
    loop {
        let byte = bytes.get(i).copied();
        match byte {
            Some(b'"') if quoted => quoted = false,
            // A doubled quote inside a cell closes it and opens it again.
            Some(b'"') if i == start || bytes[i - 1] == b'"' => quoted = true,
            Some(b) if quoted && b != b'"' => {}
            None | Some(b'\n') => {
                let end = if i > start && bytes[i - 1] == b'\r' { i - 1 } else { i };
                if !cells.is_empty() || end > start {
                    cells.push(start..end);
                    rows.push((std::mem::take(&mut cells), (i + 1).min(bytes.len())));
                }
                if byte.is_none() {
                    return rows;
                }
                start = i + 1;
            }
            Some(b) if b == sep => {
                cells.push(start..i);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
}

/// `text` with a row or a column put in beside the cell at `row` and
/// `col`, or the cell's own taken out. None where there is nothing to do.
pub fn edited(text: &str, sep: char, row: usize, col: usize, what: GridEdit) -> Option<String> {
    let rows = places(text, sep);
    let across = rows.iter().map(|(cells, _)| cells.len()).max().unwrap_or(1);
    let line = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = text.to_string();
    match what {
        GridEdit::RowAbove | GridEdit::RowBelow => {
            // One cell alone is quoted, or its row would be a line with
            // nothing on it.
            let empty = if across == 1 { "\"\"".to_string() } else { sep.to_string().repeat(across - 1) };
            let Some((cells, end)) = rows.get(row) else { return Some(format!("{text}{empty}{line}")) };
            if what == GridEdit::RowAbove {
                out.insert_str(cells[0].start, &format!("{empty}{line}"));
            } else if text[..*end].ends_with('\n') {
                out.insert_str(*end, &format!("{empty}{line}"));
            } else {
                out.push_str(&format!("{line}{empty}"));
            }
        }
        GridEdit::RowOut => {
            let (cells, end) = rows.get(row)?;
            out.replace_range(cells[0].start..*end, "");
        }
        GridEdit::ColumnLeft | GridEdit::ColumnRight => {
            // A row that ends before the column stays as it is.
            for cell in rows.iter().rev().filter_map(|(cells, _)| cells.get(col)) {
                out.insert(if what == GridEdit::ColumnLeft { cell.start } else { cell.end }, sep);
            }
        }
        GridEdit::ColumnOut => {
            if across < 2 {
                return None;
            }
            for (cells, _) in rows.iter().rev() {
                let Some(cell) = cells.get(col) else { continue };
                // With the mark that parts it from the next, or from the one
                // before where it is the last.
                let span = if col + 1 < cells.len() { cell.start..cell.end + 1 } else { cell.start.saturating_sub(usize::from(col > 0))..cell.end };
                out.replace_range(span, "");
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{edited, GridEdit::*};

    #[test]
    fn rows_and_columns_go_in_and_out_beside_a_cell() {
        let text = "a,b\n\"x,\"\"y\",2\n";
        let edit = |row, col, what| edited(text, ',', row, col, what).unwrap();
        assert_eq!(edit(1, 0, RowAbove), "a,b\n,\n\"x,\"\"y\",2\n");
        assert_eq!(edit(1, 0, RowBelow), "a,b\n\"x,\"\"y\",2\n,\n");
        assert_eq!(edit(0, 0, RowOut), "\"x,\"\"y\",2\n");
        assert_eq!(edit(0, 0, ColumnLeft), ",a,b\n,\"x,\"\"y\",2\n");
        assert_eq!(edit(0, 1, ColumnRight), "a,b,\n\"x,\"\"y\",2,\n");
        assert_eq!(edit(1, 0, ColumnOut), "b\n2\n");
        assert_eq!(edit(1, 1, ColumnOut), "a\n\"x,\"\"y\"\n");
        assert_eq!(edited("a\nb", ',', 1, 0, RowBelow).unwrap(), "a\nb\n\"\"");
        assert_eq!(edited("a\nb", ',', 0, 0, ColumnOut), None);
        assert_eq!(edited("a,b\r\nc,d\r\n", ',', 0, 0, RowBelow).unwrap(), "a,b\r\n,\r\nc,d\r\n");
    }
}
