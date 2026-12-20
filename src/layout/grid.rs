use crate::config::{AreaRect, GridConfig, Resolution};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl PixelRect {
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn contains(self, point: (f32, f32)) -> bool {
        point.0 >= self.x
            && point.0 <= self.right()
            && point.1 >= self.y
            && point.1 <= self.bottom()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GridGeometry {
    pub canvas_width: f32,
    pub canvas_height: f32,
    pub resolution: Resolution,
    pub grid: GridConfig,
}

impl GridGeometry {
    pub fn new(
        canvas_width: f32,
        canvas_height: f32,
        resolution: Resolution,
        grid: GridConfig,
    ) -> Self {
        Self {
            canvas_width,
            canvas_height,
            resolution,
            grid,
        }
    }

    pub fn area_rect(self, area: AreaRect) -> PixelRect {
        let design_width = self.resolution.width.max(1) as f32;
        let design_height = self.resolution.height.max(1) as f32;
        let margin_x = self.grid.margin as f32;
        let margin_y = self.grid.margin as f32;
        let gap = self.grid.gap as f32;
        let columns = self.grid.columns.max(1) as f32;
        let rows = self.grid.rows.max(1) as f32;
        let cell_width =
            (((design_width - margin_x * 2.0) - gap * (columns - 1.0)) / columns).max(1.0);
        let cell_height = (((design_height - margin_y * 2.0) - gap * (rows - 1.0)) / rows).max(1.0);
        let scale_x = self.canvas_width / design_width;
        let scale_y = self.canvas_height / design_height;

        PixelRect {
            x: (margin_x + area.col as f32 * (cell_width + gap)) * scale_x,
            y: (margin_y + area.row as f32 * (cell_height + gap)) * scale_y,
            width: (area.col_span as f32 * cell_width
                + area.col_span.saturating_sub(1) as f32 * gap)
                * scale_x,
            height: (area.row_span as f32 * cell_height
                + area.row_span.saturating_sub(1) as f32 * gap)
                * scale_y,
        }
    }

    pub fn point_to_cell(self, point: (f32, f32)) -> Option<(u32, u32)> {
        let design_width = self.resolution.width.max(1) as f32;
        let design_height = self.resolution.height.max(1) as f32;
        let design_x = point.0 / self.canvas_width * design_width;
        let design_y = point.1 / self.canvas_height * design_height;
        let columns = self.grid.columns.max(1);
        let rows = self.grid.rows.max(1);
        let content_width = design_width - self.grid.margin as f32 * 2.0;
        let content_height = design_height - self.grid.margin as f32 * 2.0;
        let cell_width =
            (content_width - self.grid.gap as f32 * (columns - 1) as f32) / columns as f32;
        let cell_height = (content_height - self.grid.gap as f32 * (rows - 1) as f32) / rows as f32;
        let step_x = cell_width + self.grid.gap as f32;
        let step_y = cell_height + self.grid.gap as f32;
        let relative_x = design_x - self.grid.margin as f32;
        let relative_y = design_y - self.grid.margin as f32;

        if relative_x < 0.0 || relative_y < 0.0 || cell_width <= 0.0 || cell_height <= 0.0 {
            return None;
        }

        let col = (relative_x / step_x).floor() as u32;
        let row = (relative_y / step_y).floor() as u32;
        if col >= columns || row >= rows {
            None
        } else {
            Some((col, row))
        }
    }
}
