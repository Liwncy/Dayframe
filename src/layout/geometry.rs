use crate::config::{AreaRect, GridConfig};

pub fn move_rect(
    initial: AreaRect,
    delta_columns: i32,
    delta_rows: i32,
    grid: &GridConfig,
) -> AreaRect {
    let max_col = grid.columns.saturating_sub(initial.col_span);
    let max_row = grid.rows.saturating_sub(initial.row_span);
    AreaRect {
        col: (i64::from(initial.col) + i64::from(delta_columns)).clamp(0, i64::from(max_col))
            as u32,
        row: (i64::from(initial.row) + i64::from(delta_rows)).clamp(0, i64::from(max_row)) as u32,
        ..initial
    }
}

pub fn resize_rect(
    initial: AreaRect,
    pointer_col: u32,
    pointer_row: u32,
    grid: &GridConfig,
) -> AreaRect {
    let right = pointer_col.max(initial.col);
    let bottom = pointer_row.max(initial.row);
    AreaRect {
        col_span: (right - initial.col + 1).min(grid.columns.saturating_sub(initial.col)),
        row_span: (bottom - initial.row + 1).min(grid.rows.saturating_sub(initial.row)),
        ..initial
    }
}

pub fn rect_from_drag(start: (u32, u32), end: (u32, u32)) -> AreaRect {
    AreaRect {
        col: start.0.min(end.0),
        row: start.1.min(end.1),
        col_span: start.0.abs_diff(end.0) + 1,
        row_span: start.1.abs_diff(end.1) + 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> GridConfig {
        GridConfig {
            columns: 12,
            rows: 8,
            gap: 20,
            margin: 40,
        }
    }

    #[test]
    fn move_rect_is_clamped_to_grid() {
        let rect = move_rect(
            AreaRect {
                col: 2,
                row: 2,
                col_span: 3,
                row_span: 2,
            },
            20,
            -20,
            &grid(),
        );
        assert_eq!(rect.col, 9);
        assert_eq!(rect.row, 0);
    }

    #[test]
    fn resize_rect_keeps_top_left_and_stays_in_grid() {
        let rect = resize_rect(
            AreaRect {
                col: 4,
                row: 3,
                col_span: 2,
                row_span: 2,
            },
            20,
            20,
            &grid(),
        );
        assert_eq!(rect.col, 4);
        assert_eq!(rect.row, 3);
        assert_eq!(rect.col_span, 8);
        assert_eq!(rect.row_span, 5);
    }
}
