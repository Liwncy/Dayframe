use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::DataError;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CacheKey(pub String);

impl CacheKey {
    pub fn from_request(
        url: &str,
        query: &BTreeMap<String, String>,
        headers: &BTreeMap<String, String>,
    ) -> Self {
        let mut canonical = String::from(url);
        canonical.push('?');
        for (name, value) in query {
            canonical.push_str(name);
            canonical.push('=');
            canonical.push_str(value);
            canonical.push('&');
        }
        canonical.push('|');
        for (name, value) in headers {
            canonical.push_str(&name.to_ascii_lowercase());
            canonical.push('=');
            canonical.push_str(value);
            canonical.push('&');
        }

        let mut hasher = Sha256::new();
        hasher.update(canonical.as_bytes());
        Self(format!("{:x}", hasher.finalize()))
    }
}

#[derive(Debug, Clone)]
pub struct CachedResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
    pub stored_at: SystemTime,
}

#[derive(Debug, Serialize, Deserialize)]
struct CacheMetadata {
    status: u16,
    content_type: Option<String>,
    stored_at_unix: u64,
    body_length: usize,
}

#[derive(Debug, Clone)]
pub struct CacheStore {
    root: PathBuf,
}

impl CacheStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn read_fresh(
        &self,
        key: &CacheKey,
        max_age: Duration,
    ) -> Result<Option<CachedResponse>, DataError> {
        let response = self.read(key)?;
        let Some(response) = response else {
            return Ok(None);
        };
        let age = SystemTime::now()
            .duration_since(response.stored_at)
            .unwrap_or_default();
        if age <= max_age {
            Ok(Some(response))
        } else {
            Ok(None)
        }
    }

    pub fn read_stale(&self, key: &CacheKey) -> Result<Option<CachedResponse>, DataError> {
        self.read(key)
    }

    pub fn write(
        &self,
        key: &CacheKey,
        status: u16,
        content_type: Option<String>,
        body: &[u8],
    ) -> Result<(), DataError> {
        fs::create_dir_all(&self.root).map_err(|source| DataError::Io {
            path: self.root.clone(),
            source,
        })?;
        let stored_at = SystemTime::now();
        let stored_at_unix = stored_at
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let metadata = CacheMetadata {
            status,
            content_type,
            stored_at_unix,
            body_length: body.len(),
        };
        let data_path = self.data_path(key);
        let metadata_path = self.metadata_path(key);
        write_atomic(&data_path, body)?;
        let metadata_bytes = serde_json::to_vec(&metadata)?;
        write_atomic(&metadata_path, &metadata_bytes)?;
        Ok(())
    }

    fn read(&self, key: &CacheKey) -> Result<Option<CachedResponse>, DataError> {
        let metadata_path = self.metadata_path(key);
        let data_path = self.data_path(key);
        if !metadata_path.is_file() || !data_path.is_file() {
            return Ok(None);
        }

        let metadata_bytes = fs::read(&metadata_path).map_err(|source| DataError::Io {
            path: metadata_path.clone(),
            source,
        })?;
        let metadata: CacheMetadata = serde_json::from_slice(&metadata_bytes)
            .map_err(|error| DataError::InvalidCacheMetadata(error.to_string()))?;
        let body = fs::read(&data_path).map_err(|source| DataError::Io {
            path: data_path.clone(),
            source,
        })?;
        if body.len() != metadata.body_length {
            return Err(DataError::InvalidCacheMetadata(format!(
                "缓存内容大小为 {}，元数据记录为 {}",
                body.len(),
                metadata.body_length
            )));
        }

        Ok(Some(CachedResponse {
            status: metadata.status,
            content_type: metadata.content_type,
            body,
            stored_at: UNIX_EPOCH + Duration::from_secs(metadata.stored_at_unix),
        }))
    }

    fn data_path(&self, key: &CacheKey) -> PathBuf {
        self.root.join(format!("{}.data", key.0))
    }

    fn metadata_path(&self, key: &CacheKey) -> PathBuf {
        self.root.join(format!("{}.meta.json", key.0))
    }
}

pub fn default_cache_dir() -> PathBuf {
    ProjectDirs::from("com", "Dayframe", "Dayframe")
        .map(|project_dirs| project_dirs.cache_dir().join("response"))
        .unwrap_or_else(|| PathBuf::from(".dayframe/cache/response"))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), DataError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| DataError::Io {
        path: parent.to_path_buf(),
        source,
    })?;
    let temporary_path = path.with_file_name(format!(
        ".{}.{}.{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("cache"),
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let write_result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary_path)
            .map_err(|source| DataError::Io {
                path: temporary_path.clone(),
                source,
            })?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|source| DataError::Io {
                path: temporary_path.clone(),
                source,
            })?;
        Ok::<(), DataError>(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temporary_path);
        return Err(error);
    }

    if let Err(source) = fs::rename(&temporary_path, path) {
        let _ = fs::remove_file(path);
        return fs::rename(&temporary_path, path).map_err(|_| DataError::Io {
            path: path.to_path_buf(),
            source,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_key_is_stable_for_sorted_maps() {
        let mut query = BTreeMap::new();
        query.insert("b".to_owned(), "2".to_owned());
        query.insert("a".to_owned(), "1".to_owned());
        let key1 = CacheKey::from_request("https://example.com", &query, &BTreeMap::new());
        let key2 = CacheKey::from_request("https://example.com", &query, &BTreeMap::new());
        assert_eq!(key1, key2);
    }

    #[test]
    fn cache_round_trip_and_ttl() {
        let root = std::env::temp_dir().join(format!("dayframe-cache-{}", std::process::id()));
        let store = CacheStore::new(&root);
        let key = CacheKey("test-key".to_owned());
        store
            .write(&key, 200, Some("text/plain".to_owned()), b"hello")
            .expect("cache write");
        let loaded = store
            .read_fresh(&key, Duration::from_secs(60))
            .expect("cache read")
            .expect("cache entry");
        assert_eq!(loaded.body, b"hello");
        assert_eq!(loaded.status, 200);
        let _ = fs::remove_dir_all(root);
    }
}
