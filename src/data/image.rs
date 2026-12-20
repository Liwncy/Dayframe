use std::io::Cursor;

use image::ImageReader;

use super::DataError;

pub const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageInfo {
    pub width: u32,
    pub height: u32,
    pub format: String,
}

pub fn inspect_image(bytes: &[u8], max_bytes: usize) -> Result<ImageInfo, DataError> {
    if bytes.len() > max_bytes {
        return Err(DataError::ResponseTooLarge { limit: max_bytes });
    }

    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let format = reader
        .format()
        .map(|format| format!("{format:?}"))
        .unwrap_or_else(|| "unknown".to_owned());
    let image = reader.decode()?;
    Ok(ImageInfo {
        width: image.width(),
        height: image.height(),
        format,
    })
}

pub fn is_image_content_type(content_type: Option<&str>) -> bool {
    content_type
        .map(|value| value.to_ascii_lowercase().starts_with("image/"))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_image_larger_than_limit() {
        let error = inspect_image(&[0; 16], 8).expect_err("image should exceed limit");
        assert!(matches!(error, DataError::ResponseTooLarge { .. }));
    }
}
