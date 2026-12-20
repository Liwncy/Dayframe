use serde_json::Value;

use super::DataError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathSegment {
    Key(String),
    Index(usize),
}

pub fn parse_path(path: &str) -> Result<Vec<PathSegment>, DataError> {
    if path.trim().is_empty() {
        return Ok(Vec::new());
    }

    path.split('.')
        .map(|segment| {
            if segment.is_empty() {
                return Err(DataError::InvalidJsonPath(path.to_owned()));
            }
            if let Ok(index) = segment.parse::<usize>() {
                Ok(PathSegment::Index(index))
            } else {
                Ok(PathSegment::Key(segment.to_owned()))
            }
        })
        .collect()
}

pub fn get_path<'value>(
    value: &'value Value,
    path: &str,
) -> Result<Option<&'value Value>, DataError> {
    let segments = parse_path(path)?;
    let mut current = value;
    for segment in segments {
        current = match segment {
            PathSegment::Key(key) => match current {
                Value::Object(object) => match object.get(&key) {
                    Some(value) => value,
                    None => return Ok(None),
                },
                _ => return Ok(None),
            },
            PathSegment::Index(index) => match current {
                Value::Array(values) => match values.get(index) {
                    Some(value) => value,
                    None => return Ok(None),
                },
                _ => return Ok(None),
            },
        };
    }
    Ok(Some(current))
}

pub fn format_value(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::Array(_) | Value::Object(_) => {
            serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_nested_object_and_array_paths() {
        let value = serde_json::json!({"data": {"items": [{"title": "first"}]}});
        let result = get_path(&value, "data.items.0.title")
            .expect("path should parse")
            .expect("value should exist");
        assert_eq!(format_value(result), "first");
    }

    #[test]
    fn rejects_empty_path_segments() {
        assert!(parse_path("data..value").is_err());
    }
}
