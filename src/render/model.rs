use image::{Rgba, RgbaImage};

use crate::config::{AppConfig, Appearance, AreaConfig, Resolution, SourceKind, WidgetSettings};
use crate::layout::grid::{GridGeometry, PixelRect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl RenderColor {
    pub const WHITE: Self = Self::new(255, 255, 255, 255);
    pub const BLACK: Self = Self::new(0, 0, 0, 255);

    pub const fn new(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    pub fn to_rgba(self) -> Rgba<u8> {
        Rgba([self.red, self.green, self.blue, self.alpha])
    }
}

#[derive(Debug, Clone)]
pub struct RenderStyle {
    pub background: RenderColor,
    pub text: RenderColor,
    pub dim: RenderColor,
    pub accent: RenderColor,
    pub panel: RenderColor,
    pub panel_border: RenderColor,
    pub panel_radius: f32,
    pub panel_alpha: f32,
    pub padding: f32,
    pub gap: f32,
}

impl Default for RenderStyle {
    fn default() -> Self {
        Self {
            background: RenderColor::new(13, 16, 21, 255),
            text: RenderColor::new(234, 237, 243, 255),
            dim: RenderColor::new(154, 164, 181, 255),
            accent: RenderColor::new(91, 155, 232, 255),
            panel: RenderColor::new(40, 48, 62, 255),
            panel_border: RenderColor::new(100, 120, 145, 180),
            panel_radius: 18.0,
            panel_alpha: 0.88,
            padding: 24.0,
            gap: 14.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
pub struct TextComponent {
    pub text: String,
    pub font_size: f32,
    pub color: RenderColor,
    pub align: TextAlign,
    pub max_lines: usize,
}

#[derive(Debug, Clone)]
pub struct ListComponent {
    pub items: Vec<String>,
    pub font_size: f32,
    pub color: RenderColor,
    pub bullet: bool,
    pub max_items: usize,
}

#[derive(Debug, Clone)]
pub struct FieldValue {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct FieldGroupComponent {
    pub fields: Vec<FieldValue>,
    pub font_size: f32,
    pub label_color: RenderColor,
    pub value_color: RenderColor,
}

#[derive(Debug, Clone)]
pub struct ProgressComponent {
    pub current: f32,
    pub maximum: f32,
    pub label: String,
    pub color: RenderColor,
    pub track_color: RenderColor,
    pub show_percent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFit {
    Fill,
    Fit,
    Stretch,
    Center,
    Tile,
}

#[derive(Debug, Clone)]
pub struct ImageComponent {
    pub image: RgbaImage,
    pub fit: ImageFit,
}

#[derive(Debug, Clone)]
pub enum RenderComponent {
    Widget(SourceKind, WidgetSettings),
    Text(TextComponent),
    List(ListComponent),
    FieldGroup(FieldGroupComponent),
    Progress(ProgressComponent),
    Image(ImageComponent),
}

#[derive(Debug, Clone)]
pub struct RenderArea {
    pub id: String,
    pub title: String,
    pub rect: PixelRect,
    pub enabled: bool,
    pub components: Vec<RenderComponent>,
}

#[derive(Debug, Clone)]
pub enum Background {
    Color(RenderColor),
    Image { image: RgbaImage, fit: ImageFit },
}

#[derive(Debug, Clone)]
pub struct RenderModel {
    /// Ratio of the rendered width to the profile's output width.
    pub pixel_scale: f32,
    pub weather: crate::data::weather::Reports,
    pub api: crate::data::api::Snapshots,
    pub appearance: Option<Appearance>,
    pub today: chrono::NaiveDate,
    pub resolution: Resolution,
    pub background: Background,
    pub style: RenderStyle,
    pub areas: Vec<RenderArea>,
}

impl RenderModel {
    pub fn new(resolution: Resolution) -> Self {
        let style = RenderStyle::default();
        Self {
            resolution,
            pixel_scale: 1.,
            weather: Default::default(),
            api: Default::default(),
            appearance: None,
            today: chrono::Local::now().date_naive(),
            background: Background::Color(style.background),
            style,
            areas: Vec::new(),
        }
    }

    pub fn from_config(config: &AppConfig) -> Self {
        Self::at_size(config, config.resolution)
    }

    pub fn at_size(config: &AppConfig, resolution: Resolution) -> Self {
        let geometry = GridGeometry::new(
            resolution.width as f32,
            resolution.height as f32,
            config.resolution,
            config.grid,
        );
        let mut model = Self::new(resolution);
        model.pixel_scale = resolution.width as f32 / config.resolution.width.max(1) as f32;
        model.appearance = Some(config.appearance.clone());
        model.areas = config
            .areas
            .iter()
            .map(|area| RenderArea::from_config(area, geometry.area_rect(area.rect)))
            .collect();
        model
    }

    pub fn enabled_areas(&self) -> impl Iterator<Item = &RenderArea> {
        self.areas.iter().filter(|area| area.enabled)
    }
}

impl RenderArea {
    fn from_config(config: &AreaConfig, rect: PixelRect) -> Self {
        Self {
            id: config.id.clone(),
            title: config.title.clone(),
            rect,
            enabled: config.enabled,
            components: vec![RenderComponent::Widget(
                config.source.kind,
                config.source.widget.clone(),
            )],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_converts_to_render_model() {
        let config = AppConfig::default();
        let model = RenderModel::from_config(&config);
        assert_eq!(model.resolution.width, 2_560);
        assert_eq!(model.areas.len(), 1);
        assert!(!model.areas[0].components.is_empty());
    }
}
