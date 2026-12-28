//! Font files are referenced from the profile, never copied into it.
use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::SystemTime,
};

use ab_glyph::{Font, FontArc};
use image::{Rgba, RgbaImage};
use imageproc::drawing::{draw_text_mut, text_size};

struct Entry {
    path: PathBuf,
    modified: Option<SystemTime>,
    size: u64,
    face: Option<FontArc>,
}

pub(crate) fn supported(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("ttf" | "otf" | "ttc")
    )
}

pub(crate) fn local_path(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    #[cfg(windows)]
    if let Some(std::path::Component::Prefix(p)) = path.components().next() {
        if !matches!(
            p.kind(),
            std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
        ) {
            return false;
        }
    }
    true
}

pub(crate) fn load(path: &Path) -> Option<FontArc> {
    static CACHE: OnceLock<Mutex<VecDeque<Entry>>> = OnceLock::new();
    const LIMIT: u64 = 64 * 1024 * 1024;
    if !supported(path) || !local_path(path) {
        return None;
    }
    let metadata = fs::metadata(path).ok()?;
    let size = metadata.len();
    if size > LIMIT || !metadata.is_file() {
        return None;
    }
    let modified = metadata.modified().ok();
    let mut entries = CACHE.get_or_init(Mutex::default).lock().ok()?;
    if let Some(i) = entries.iter().position(|e| e.path == path) {
        let entry = entries.remove(i)?;
        if entry.modified == modified && entry.size == size {
            let result = entry.face.clone();
            entries.push_front(entry);
            return result;
        }
    }
    let face = FontArc::try_from_vec(fs::read(path).ok()?).ok();
    // Keep a bounded set of recently used fonts for repeated preview frames.
    while entries.len() >= 8 || entries.iter().map(|e| e.size).sum::<u64>() + size > 2 * LIMIT {
        entries.pop_back();
    }
    entries.push_front(Entry {
        path: path.into(),
        modified,
        size,
        face: face.clone(),
    });
    face
}

/// Use the same runs for measuring, wrapping and painting mixed Chinese/Latin text.
pub(super) struct Faces<'a> {
    preferred: Option<FontArc>,
    fallback: &'a FontArc,
}

impl<'a> Faces<'a> {
    pub fn new(path: Option<&Path>, fallback: &'a FontArc) -> Self {
        Self {
            preferred: path.and_then(load),
            fallback,
        }
    }

    fn runs(&self, text: &str, mut paint: impl FnMut(&FontArc, &str)) {
        let Some(preferred) = self.preferred.as_ref() else {
            paint(self.fallback, text);
            return;
        };
        let mut start = 0;
        let mut use_fallback = false;
        for (i, ch) in text.char_indices() {
            let missing = preferred.glyph_id(ch).0 == 0;
            if missing != use_fallback {
                if i > start {
                    paint(
                        if use_fallback {
                            self.fallback
                        } else {
                            preferred
                        },
                        &text[start..i],
                    );
                }
                start = i;
                use_fallback = missing;
            }
        }
        if start < text.len() {
            paint(
                if use_fallback {
                    self.fallback
                } else {
                    preferred
                },
                &text[start..],
            );
        }
    }

    pub fn width(&self, text: &str, size: f32) -> f32 {
        let mut width = 0.;
        self.runs(text, |font, run| {
            width += text_size(size, font, run).0 as f32
        });
        width
    }

    pub fn paint(
        &self,
        canvas: &mut RgbaImage,
        text: &str,
        position: [f32; 2],
        size: f32,
        color: [u8; 4],
    ) {
        let [mut x, y] = position;
        self.runs(text, |font, run| {
            draw_text_mut(
                canvas,
                Rgba(color),
                x.round() as i32,
                (y - size * 0.5).round() as i32,
                size,
                font,
                run,
            );
            x += text_size(size, font, run).0 as f32;
        });
    }
}
