//! Data-only transformations. Templates cannot run code, fetch URLs or open files.
use super::{daily, get_path, parse_path};
use crate::config::custom::Merge;
use chrono::{Datelike, NaiveDate};
use serde_json::{json, Value};
use std::{borrow::Cow, collections::HashSet};

fn local(day: NaiveDate) -> Value {
    let lunar = daily::lunar(day, true);
    let weekday = [
        "星期一",
        "星期二",
        "星期三",
        "星期四",
        "星期五",
        "星期六",
        "星期日",
    ][day.weekday().num_days_from_monday() as usize];
    let month_days = (28..=31)
        .rev()
        .find(|&n| day.with_day(n).is_some())
        .unwrap();
    let pct = |n: u32, d: u32| (n * 100 + d / 2) / d;
    json!({
        "date":day.to_string(), "short": format!("{}月{}日",day.month(),day.day()),
        "weekday":weekday, "lunar": format!("农历{}  ·  {}",lunar.value,lunar.heading.split('·').next_back().unwrap_or_default().trim()),
        "holiday":daily::holiday(day).value,
        "week":pct(day.weekday().number_from_monday(),7),
        "month":pct(day.day(),month_days),
        "year":pct(day.ordinal(),if day.leap_year(){366}else{365})
    })
}

fn field<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    get_path(v, path).ok().flatten()
}

fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::Number(_) | Value::Bool(_) => Some(v.to_string()),
        Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        _ => None,
    }
}

fn merge_arrays(raw: &Value, rule: &Merge, out: &mut Value) {
    let mut rows = Vec::new();
    let mut fields = rule.paths.lines().take(32).map(str::trim).peekable();
    if fields.peek().is_none() {
        rows.extend(raw.as_array().into_iter().flatten().take(4096));
    }
    for path in fields {
        if let Some(parent) = path
            .strip_suffix(".*")
            .or_else(|| (path == "*").then_some(""))
        {
            if let Some(obj) = field(raw, parent).and_then(Value::as_object) {
                for values in obj.values().filter_map(Value::as_array) {
                    rows.extend(values.iter().take(4096 - rows.len()));
                }
            }
        } else if let Some(arr) = field(raw, path).and_then(Value::as_array) {
            rows.extend(arr.iter().take(4096 - rows.len()));
        }
        if rows.len() >= 4096 {
            break;
        }
    }
    // Bound work even for pathological repeated arrays and empty titles.
    let mut rows: Vec<_> = rows
        .into_iter()
        .take(4096)
        .filter_map(|row| {
            let text = scalar(field(row, rule.field.trim())?)?;
            let key = if rule.sort.is_empty() {
                None
            } else {
                field(row, rule.sort.trim())
            };
            Some((row, text, key))
        })
        .collect();
    if !rule.sort.is_empty() {
        rows.sort_by(|a, b| match (a.2, b.2) {
            (Some(x), Some(y)) => {
                let order = match (x.as_f64(), y.as_f64()) {
                    (Some(m), Some(n)) => m.total_cmp(&n),
                    _ => x.as_str().cmp(&y.as_str()),
                };
                if rule.descending {
                    order.reverse()
                } else {
                    order
                }
            }
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (Some(_), None) => std::cmp::Ordering::Less,
            _ => std::cmp::Ordering::Equal,
        });
    }
    let mut seen = HashSet::new();
    if rule.distinct {
        rows.retain(|(_, text, _)| seen.insert(text.trim().to_owned()));
    }
    rows.truncate(rule.limit.min(12));
    out["$count"] = json!(format!("{:02}", rows.len()));
    out["$index"] = json!((1..=rows.len())
        .map(|i| format!("{i:02}"))
        .collect::<Vec<_>>());
    out["$list"] = json!(rows.iter().map(|(_, s, _)| s).collect::<Vec<_>>());
    out["$rows"] = json!(rows.iter().map(|(row, _, _)| row).collect::<Vec<_>>());
}

/// Add generated fields only to a transient view, never to the persisted sample.
pub fn project(raw: &Value, rule: Option<&Merge>, linked: Option<&Value>, day: NaiveDate) -> Value {
    let mut out = match raw {
        Value::Object(_) => raw.clone(),
        Value::Array(_) => json!({"$root":raw}),
        _ => json!({}),
    };
    out["$local"] = local(day);
    if let Some(rule) = rule {
        merge_arrays(raw, rule, &mut out);
    }
    if let Some(v) = linked {
        out["$linked"] = v.clone();
    }
    out
}

fn lookup<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current =
        if path.split('.').next()?.parse::<usize>().is_ok() && root["$root"].is_array() {
            &root["$root"]
        } else {
            root
        };
    for part in path.split('.') {
        if let Some(key) = part.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let today = root["$local"]["date"].as_str()?;
            current = current.as_array()?.iter().find(|row| {
                row[key]
                    .as_str()
                    .is_some_and(|s| s.starts_with(today) || s == "{date}")
            })?;
        } else {
            current = field(current, part)?;
        }
    }
    Some(current)
}

// A leading '=' selects interpolation. Ordinary JSON paths keep their old meaning.
fn interpolate(expr: &str, root: Option<&Value>) -> Option<String> {
    let mut rest = expr;
    let mut out = String::new();
    let mut tokens = 0;
    while let Some((literal, tail)) = rest.split_once('{') {
        if literal.contains('}') || tokens >= 16 {
            return None;
        }
        tokens += 1;
        out.push_str(literal);
        let (token, next) = tail.split_once('}')?;
        rest = next;
        let mut parts = token.split('|');
        let path = parts.next()?;
        if path.trim().is_empty() || path.contains('{') || parse_path(path).is_err() {
            return None;
        }
        let mut s = if let Some(root) = root {
            scalar(lookup(root, path)?)?
        } else {
            String::new()
        };
        for op in parts {
            if let Some(range) = op.strip_prefix("slice:") {
                let (start, count) = range.split_once(':')?;
                let start = start.parse::<usize>().ok()?;
                let count = count.parse::<usize>().ok()?;
                s = s.chars().skip(start).take(count.min(1024)).collect();
            } else {
                let suffix = op.strip_prefix("trim:")?;
                s = s.strip_suffix(suffix).unwrap_or(&s).to_string();
            }
        }
        out.extend(s.chars().take(1024));
    }
    if rest.contains('}') || tokens == 0 {
        return None;
    }
    out.push_str(rest);
    Some(out)
}

pub fn valid(path: &str) -> bool {
    if let Some(expr) = path.strip_prefix('=') {
        interpolate(expr, None).is_some()
    } else {
        path.trim() == path && parse_path(path).is_ok()
    }
}

pub fn resolve<'a>(data: &'a Value, path: &str) -> Option<Cow<'a, Value>> {
    if let Some(expr) = path.strip_prefix('=') {
        Some(Cow::Owned(Value::String(interpolate(expr, Some(data))?)))
    } else {
        lookup(data, path).map(Cow::Borrowed)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::custom::{Element, Kind};
    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()
    }

    #[test]
    fn merge_sort_dedup_and_limit_keep_the_corresponding_records() {
        let raw = json!({"groups":{"a":[{"t":"重复","n":3},{"t":"第二","n":8}],"b":[{"t":"重复","n":10},{"t":"第三","n":1}],"c":[],"d":"not an array"}});
        let mut rule = Merge {
            paths: "groups.*".into(),
            field: "t".into(),
            sort: "n".into(),
            limit: 2,
            ..Default::default()
        };
        let v = project(&raw, Some(&rule), None, day());
        assert_eq!(v["$list"], json!(["重复", "第二"]));
        assert_eq!(v["$rows"][0]["n"], 10);
        assert_eq!(v["$index"][1], "02");
        assert_eq!(v["$count"], "02");
        assert!(raw.get("$rows").is_none());
        rule.paths = "groups.a\ngroups.b".into();
        rule.descending = false;
        rule.distinct = false;
        assert_eq!(
            project(&raw, Some(&rule), None, day())["$list"],
            json!(["第三", "重复"])
        );
    }

    #[test]
    fn paths_dates_templates_links_and_missing_values() {
        let raw = json!({"items":[{"day":"2024-02-28","label":"广州"},{"day":"2024-02-29 08:00","label":"北京市"}]});
        let v = project(&raw, None, Some(&json!({"notes":"清晨好天气"})), day());
        assert_eq!(v["$local"]["month"], 100);
        assert_eq!(v["$local"]["year"], 16);
        assert_eq!(
            resolve(
                &v,
                "={items.[day].label|trim:市} · {$linked.notes|slice:2:3}"
            )
            .unwrap()
            .as_ref(),
            "北京 · 好天气"
        );
        assert!(resolve(&v, "={items.[missing].label}").is_none());
        assert!(!valid("={tag|run}"));
        assert!(!valid("={unclosed"));
        let array = project(&json!([{"v":4}]), None, None, day());
        assert_eq!(resolve(&array, "0.v").unwrap().as_ref(), 4);
    }

    #[test]
    fn numeric_strings_and_percentages_are_distinct() {
        let mut bar = Element::new(1, Kind::Progress);
        bar.maximum = 200;
        bar.path = "score".into();
        for (input, expected) in [
            ("50%", Some(0.5)),
            ("50 ％", Some(0.5)),
            ("50", Some(0.25)),
            ("195%", Some(1.0)),
            ("NaN", None),
            ("3%%", None),
        ] {
            assert_eq!(bar.progress(&json!({"score":input})), expected);
        }
    }
}
