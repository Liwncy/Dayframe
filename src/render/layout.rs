use crate::layout::grid::PixelRect;

use super::model::RenderComponent;

pub fn component_rects(
    area: PixelRect,
    components: &[RenderComponent],
    padding: f32,
    gap: f32,
) -> Vec<PixelRect> {
    let inner_width = (area.width - padding * 2.0).max(1.0);
    let mut y = area.y + padding;
    let x = area.x + padding;
    components
        .iter()
        .map(|component| {
            let height = component_height(component).min((area.height - padding).max(1.0));
            let rect = PixelRect {
                x,
                y,
                width: inner_width,
                height,
            };
            y += height + gap;
            rect
        })
        .collect()
}

fn component_height(component: &RenderComponent) -> f32 {
    match component {
        RenderComponent::Widget(..) => 0.0, // Fills its grid area, including padding.
        RenderComponent::Text(component) => {
            component.font_size * component.max_lines.max(1) as f32 * 1.35
        }
        RenderComponent::List(component) => {
            component.font_size * component.max_items.max(1) as f32 * 1.4
        }
        RenderComponent::FieldGroup(component) => {
            component.font_size * component.fields.len().max(1) as f32 * 1.5
        }
        RenderComponent::Progress(_) => 34.0,
        RenderComponent::Image(_) => 160.0,
    }
}
