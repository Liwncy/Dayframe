use crate::config::{custom::Definition, save::write_atomic, CardStyle, WidgetSettings};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Snapshot only the visual settings. Other widget settings can include unrelated data.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Look {
    pub style: CardStyle,
    pub panel: bool,
    pub font_px: Option<u16>,
}

impl Look {
    pub fn capture(settings: &WidgetSettings, global: &CardStyle) -> Self {
        Self {
            style: settings.style.as_deref().unwrap_or(global).clone(),
            panel: settings.panel,
            font_px: settings.font_px,
        }
    }

    pub fn apply(&self, settings: &mut WidgetSettings) {
        settings.style = Some(Box::new(self.style.clone()));
        settings.panel = self.panel;
        settings.font_px = self.font_px;
    }

    pub fn validate(&self) -> Result<(), String> {
        let mut issues = Vec::new();
        crate::config::validate::validate_style(&self.style, "组件样式", &mut issues);
        if self.font_px.is_some_and(|n| !(8..=1024).contains(&n)) {
            return Err("组件字号应为 8 至 1024 px".into());
        }
        match issues.into_iter().next() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}

// Existing library JSON files are flat definitions without a style snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Saved {
    #[serde(flatten)]
    pub def: Definition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
}

pub(super) struct Library {
    pub root: PathBuf,
    pub items: Vec<Saved>,
    pub warning: Option<String>,
}

fn load(path: &Path) -> Option<Saved> {
    if path.symlink_metadata().ok()?.len() > 1024 * 1024 || path.is_symlink() {
        return None;
    }
    let saved: Saved = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    let item = &saved.def;
    if item.id.len() != 64
        || !item.id.bytes().all(|b| b.is_ascii_hexdigit())
        || path.file_stem()?.to_str()? != item.id
    {
        return None;
    }
    item.validate().ok()?;
    if let Some(look) = &saved.look {
        look.validate().ok()?;
    }
    Some(saved)
}

impl Library {
    pub fn open(root: PathBuf) -> Self {
        let mut result = Self {
            root,
            items: Vec::new(),
            warning: None,
        };
        match fs::read_dir(&result.root) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().is_some_and(|v| v == "json") {
                        if let Some(item) = load(&path) {
                            result.items.push(item);
                        } else {
                            result.warning =
                                Some("组件库有损坏或不支持的文件，已跳过并保留原件".into());
                        }
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => result.warning = Some(format!("无法读取组件库，{e}")),
        }
        result.items.sort_by(|a, b| a.def.name.cmp(&b.def.name));
        result
    }

    pub fn import(&mut self, mut def: Definition, look: Look) -> Result<Definition, String> {
        let base = def.name.trim().to_owned();
        let existing: std::collections::HashSet<_> = self
            .items
            .iter()
            .map(|s| s.def.name.to_lowercase())
            .collect();
        if existing.contains(&base.to_lowercase()) {
            for i in 2.. {
                let suffix = format!(" ({i})");
                let stem = base.chars().take(40 - suffix.len()).collect::<String>();
                def.name = format!("{}{suffix}", stem.trim_end());
                if !existing.contains(&def.name.to_lowercase()) {
                    break;
                }
            }
        }
        self.save(&def, None, Some(look))
    }

    // Only an entry opened from this library may overwrite an existing file.
    // Profile snapshots and imported templates can only be saved as new entries.
    pub fn save(
        &mut self,
        draft: &Definition,
        editing: Option<&str>,
        look: Option<Look>,
    ) -> Result<Definition, String> {
        let mut def = draft.clone();
        def.name = def.name.trim().into();
        def.validate()?;
        if let Some(look) = &look {
            look.validate()?;
        }
        if self.items.iter().any(|d| {
            Some(d.def.id.as_str()) != editing
                && d.def.name.to_lowercase() == def.name.to_lowercase()
        }) {
            return Err("已有同名组件，请换个名称".into());
        }
        let original = if let Some(id) = editing {
            let entry = self
                .items
                .iter()
                .find(|d| d.def.id == id)
                .ok_or("库中没有此组件")?;
            def.id = entry.def.id.clone();
            Some(entry)
        } else {
            let seed = format!(
                "{:?}-{}-{}",
                std::time::SystemTime::now(),
                std::process::id(),
                def.name
            );
            def.id = format!("{:x}", Sha256::digest(seed.as_bytes()));
            None
        };
        let path = self.root.join(format!("{}.json", def.id));
        if original.is_some() {
            if load(&path).as_ref() != original {
                return Err("库文件已变更或无法读取，请重新打开组件库".into());
            }
        } else if path.exists() {
            return Err("组件 ID 冲突，请重试".into());
        }
        let saved = Saved {
            def: def.clone(),
            look,
        };
        let bytes = serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())?;
        if bytes.len() > 1024 * 1024 {
            return Err("组件文件不能超过 1 MB".into());
        }
        write_atomic(&path, &bytes).map_err(|e| e.to_string())?;
        self.items.retain(|item| item.def.id != def.id);
        self.items.push(saved);
        self.items.sort_by(|a, b| a.def.name.cmp(&b.def.name));
        Ok(def)
    }

    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let item = self
            .items
            .iter()
            .find(|item| item.def.id == id)
            .ok_or("组件不存在")?;
        let path = self.root.join(format!("{}.json", item.def.id));
        if load(&path).as_ref() != Some(item) {
            return Err("库文件已变更，请重新打开组件库".into());
        }
        fs::remove_file(path).map_err(|e| e.to_string())?;
        self.items.retain(|d| d.def.id != id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_survives_reopen_and_never_overwrites_a_broken_file() {
        let dir = tempfile::tempdir().unwrap();
        let open = || Library::open(dir.path().join("widgets"));
        let mut lib = open();
        let first = lib.save(&Definition::example(), None, None).unwrap();
        assert!(lib.save(&first, None, None).is_err());
        let snapshot = first.clone();
        let mut edit = first.clone();
        edit.name = "改名".into();
        lib.save(&edit, Some(&first.id), None).unwrap();
        let mut lib = open();
        assert_eq!(
            lib.items,
            [Saved {
                def: edit.clone(),
                look: None
            }]
        );
        lib.remove(&edit.id).unwrap();
        assert!(open().items.is_empty());
        assert_eq!(snapshot.name, "仓库统计");
        let saved = lib.save(&first, None, None).unwrap();
        let path = lib.root.join(format!("{}.json", saved.id));
        fs::write(&path, b"invalid").unwrap();
        assert!(lib.save(&saved, Some(&saved.id), None).is_err());
        assert!(open().warning.is_some());
        assert_eq!(fs::read(path).unwrap(), b"invalid");
    }
}
