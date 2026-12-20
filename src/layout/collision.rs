use crate::config::{AreaConfig, AreaRect};

pub fn rects_overlap(first: AreaRect, second: AreaRect) -> bool {
    let first_right = u64::from(first.col) + u64::from(first.col_span);
    let second_right = u64::from(second.col) + u64::from(second.col_span);
    let first_bottom = u64::from(first.row) + u64::from(first.row_span);
    let second_bottom = u64::from(second.row) + u64::from(second.row_span);

    u64::from(first.col) < second_right
        && u64::from(second.col) < first_right
        && u64::from(first.row) < second_bottom
        && u64::from(second.row) < first_bottom
}

pub fn find_overlaps(areas: &[AreaConfig]) -> Vec<(String, String)> {
    let mut overlaps = Vec::new();
    for (index, first) in areas.iter().enumerate() {
        if !first.enabled {
            continue;
        }
        for second in areas.iter().skip(index + 1) {
            if second.enabled && rects_overlap(first.rect, second.rect) {
                overlaps.push((first.id.clone(), second.id.clone()));
            }
        }
    }
    overlaps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(id: &str, col: u32, row: u32, col_span: u32, row_span: u32) -> AreaConfig {
        AreaConfig {
            id: id.to_owned(),
            title: id.to_owned(),
            enabled: true,
            rect: AreaRect {
                col,
                row,
                col_span,
                row_span,
            },
            source: crate::config::SourceConfig::default(),
        }
    }

    #[test]
    fn detects_overlapping_grid_rectangles() {
        assert!(rects_overlap(
            AreaRect {
                col: 0,
                row: 0,
                col_span: 2,
                row_span: 2,
            },
            AreaRect {
                col: 1,
                row: 1,
                col_span: 2,
                row_span: 2,
            }
        ));
        assert!(!rects_overlap(
            AreaRect {
                col: 0,
                row: 0,
                col_span: 2,
                row_span: 2,
            },
            AreaRect {
                col: 2,
                row: 0,
                col_span: 2,
                row_span: 2,
            }
        ));
    }

    #[test]
    fn ignores_disabled_areas() {
        let mut disabled = area("disabled", 0, 0, 2, 2);
        disabled.enabled = false;
        assert!(find_overlaps(&[area("active", 0, 0, 2, 2), disabled]).is_empty());
    }
}
