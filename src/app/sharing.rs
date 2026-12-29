use crate::config::api::Binding;
use crate::ui::caption;
use anyhow::{ensure, Context, Result};
use eframe::egui::{self, Ui};

pub(super) fn review(ui: &mut Ui, api: &Binding) {
    ui.add(egui::Label::new(&api.url).wrap());
    for (key, value) in &api.query {
        caption(ui, &format!("{key} = {value}"));
        if let Some(p) = api.parameters.get(key) {
            caption(ui, &format!("可配置 · {}", p.label));
            if !p.choices.trim().is_empty() {
                caption(ui, &p.choices);
            }
        }
    }
    if let Some(image) = &api.image {
        caption(ui, &format!("图片 · {}", image.origin));
    }
    ui.add_space(4.);
}

fn public_url(raw: &str) -> Result<reqwest::Url> {
    let url = reqwest::Url::parse(raw).context("无效的接口网址")?;
    let host = url.domain().unwrap_or_default().trim_end_matches('.');
    ensure!(
        url.scheme() == "https"
            && host.contains('.')
            && host.split('.').all(|label| !label.is_empty()
                && label
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-'))
            && ![".localhost", ".local", ".lan", ".internal", ".home.arpa"]
                .iter()
                .any(|s| host.ends_with(s))
            && !raw.contains(['\\', '\r', '\n', '\t']),
        "分享接口和图片来源须使用 HTTPS 域名，不能使用 IP 或本地地址"
    );
    Ok(url)
}

fn sensitive(key: &str) -> bool {
    let normalized = key
        .to_ascii_lowercase()
        .replace(['-', '_', '.', ' ', '[', ']'], "");
    [
        "token",
        "secret",
        "password",
        "passwd",
        "apikey",
        "accesskey",
        "signature",
        "credential",
        "authorization",
        "session",
        "cookie",
        "auth",
        "privatekey",
        "clientkey",
        "appkey",
    ]
    .iter()
    .any(|s| normalized.contains(s))
        || normalized.ends_with("key")
        || matches!(
            normalized.as_str(),
            "key" | "sig" | "sign" | "pwd" | "jwt" | "bearer"
        )
}

// A guard against accidental disclosure, not a substitute for reviewing the
// actual path and values. Do not silently export a broken authenticated API.
pub(crate) fn shareable(b: &Binding) -> Result<()> {
    b.validate().map_err(anyhow::Error::msg)?;
    ensure!(
        b.headers.is_empty(),
        "接口含自定义请求头，请移除后再分享或使用离线导出"
    );
    let url = public_url(&b.url)?;
    ensure!(
        !url.query_pairs().any(|(k, _)| sensitive(&k)) && !b.query.keys().any(|k| sensitive(k)),
        "查询参数可能含密钥，请移除后再分享或使用离线导出"
    );
    if let Some(image) = &b.image {
        public_url(&image.origin)?;
    }
    Ok(())
}
