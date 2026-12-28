pub(crate) mod fonts;
pub mod image;
pub mod layout;
pub mod model;
pub mod panel;
pub mod png;
pub mod scene;
pub mod text;
pub(crate) mod widgets;

use std::io;
use std::path::PathBuf;

use thiserror::Error;

pub use model::{
    Background, FieldGroupComponent, FieldValue, ImageComponent, ImageFit, ListComponent,
    ProgressComponent, RenderColor, RenderComponent, RenderModel, RenderStyle, TextAlign,
    TextComponent,
};
pub use png::{default_output_path, render_to_image, render_to_path};

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("渲染几何无效")]
    InvalidGeometry,

    #[error("渲染文件操作失败 {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("图片处理失败: {0}")]
    Image(#[from] ::image::ImageError),
}
