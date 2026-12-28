# 开发指南

## 环境要求

- Windows 10 或 Windows 11
- Rust stable
- `x86_64-pc-windows-msvc` 目标
- Visual Studio Build Tools
- Windows 10 SDK 或更高版本

使用 `rust-toolchain.toml` 可以让 rustup 自动选择项目工具链。

项目默认构建目标是 `x86_64-pc-windows-msvc`，配置位于 `.cargo/config.toml`。
Windows x64 发布构建也可以使用：

```powershell
./scripts/build-windows.ps1
```

## 初始化环境

```powershell
rustup show
rustup target add x86_64-pc-windows-msvc
cargo fetch
```

## 常用命令

```powershell
cargo run
cargo test
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo build --release
```

日志默认写入平台本地应用数据目录下的应用 `logs` 子目录，可以通过 `RUST_LOG` 调整日志级别。

## 配置模型

默认方案保存到平台本地应用数据目录下的 `profiles/default.json`。配置读取时会先执行版本迁移，再执行完整校验。保存时会先写入同目录临时文件并刷新文件内容，随后使用原子替换更新目标文件。

配置模块的主要入口如下：

```rust
use dayframe::config::{export_json, import_json, validate_config};

let profile = import_json("profile.json")?;
validate_config(&profile)?;
export_json(&profile, "profile-copy.json")?;
```

网格编辑器使用 `AreaRect` 保存区域的列、行和跨度。画布交互只修改内存中的 `ConfigState`，保存时再次执行区域边界和重叠校验。选中区域后可以在右侧属性面板编辑标题、启用状态和网格位置，也可以使用 Delete 键删除区域。

## 数据请求和缓存

数据层使用 `reqwest` 配合 Rustls，只接受 HTTP 和 HTTPS。单次请求默认超时 20 秒，默认重试 3 次。JSON 响应上限为 5 MB，图片响应上限为 20 MB。请求成功后会按 URL、查询参数和请求头生成缓存键，网络失败时回退到最近一次成功缓存。

接口测试面板在后台线程中运行 Tokio 请求任务，不阻塞编辑器。JSON 路径使用点号格式，例如 `data.weather.temperature`，数组可以使用数字段，例如 `data.items.0.title`。

## 壁纸渲染器

渲染入口是 `RenderModel` 和 `render_to_path`。渲染器先绘制背景，再绘制面板，最后按统一组件布局绘制文字、列表、字段组、进度条和图片。PNG 写入临时文件后替换目标文件，编辑器工具栏中的“生成 PNG”会输出默认壁纸文件。

## Windows 集成

`windows/wallpaper.rs` 使用 `SystemParametersInfoW` 设置桌面壁纸，并通过 Windows 注册表设置填充、适应、拉伸、平铺、居中和跨屏模式。`windows/monitors.rs` 检测主屏尺寸、工作区、DPI 比例和虚拟桌面偏移。首版生成统一壁纸，独立多屏输出留给后续阶段。

计划任务由 `windows/scheduler.rs` 通过 `schtasks.exe` 管理。每日任务执行 `dayframe.exe generate --profile default`，解锁任务监听 Windows 系统事件 4801。后台生成命令会读取默认方案、渲染 PNG 并设置壁纸。

后台生成模式预计使用：

```powershell
cargo run --release -- generate --profile default
```

## 开发约定

- UI 线程只处理交互和绘制
- 网络请求、图片下载和 PNG 生成运行在后台任务
- 配置结构使用 `serde` 派生序列化和反序列化
- 核心逻辑禁止依赖 UI 类型
- 所有可持久化结构带版本号或迁移策略
- 文件写入使用临时文件和原子替换
- 错误使用可读的业务错误信息
- 公开模块和复杂算法需要文档注释

## 测试约定

提交代码前至少运行：

```powershell
cargo fmt --all -- --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

第七阶段的完整质量检查可以通过以下命令运行。

MSVC 目标需要在 Visual Studio Developer PowerShell 或 Developer Command Prompt 中运行，确保 `link.exe`、Windows SDK 和 MSVC 库已加入环境。

```powershell
./scripts/quality.ps1
```

它会运行格式检查、所有单元和集成测试，以及 Clippy。渲染基准图位于 `tests/baselines/blank-320x200.png`，更新基准图可以运行以下命令。

脚本默认使用 `x86_64-pc-windows-msvc`。如果本机使用其他已安装目标，可以传入 `-Target` 和 `-Toolchain` 参数，发布构建仍以 MSVC 为准。

```powershell
./scripts/update-render-baselines.ps1
```

Windows x64 发布包可以通过以下命令生成。

```powershell
./scripts/package-windows.ps1
```

脚本总是生成便携 ZIP。检测到 Inno Setup 的 `iscc.exe` 时还会生成安装程序。正式发布使用 `./scripts/package-windows.ps1 -RequireInstaller`，并核对 `dist/` 下的安装包、便携 ZIP 和 SHA-256 校验文件。发布前准备 `docs/release-notes-<版本>.md`。推送 `v0.2.1` 形式的标签后，GitHub Actions 会核对 Cargo 版本、运行质量检查并仅发布这一版的三个文件。

涉及渲染的修改需要更新基准图片或说明视觉差异。涉及 Windows API 的修改需要在 Windows 环境完成手工验证。

离线测试通过预置过期缓存并访问本机保留端口验证缓存回退。多屏测试使用带负坐标的合成显示器布局验证虚拟桌面边界，Windows 环境还会查询至少一个真实主屏。

## 自定义组件联网测试

常规测试使用本地 HTTP 服务，覆盖参数与请求头、定时刷新、错误响应、限流、超时、断网缓存和恢复联网。以下两项可选测试会匿名访问外部 HTTPS 接口，分别使用固定的北京坐标和 Dayframe 仓库地址。测试使用临时目录，不读取用户的接口配置。

```powershell
cargo test --locked --lib live_weather_binding_resolves_nested_fields -- --ignored
cargo test --locked --lib live_github_example_has_required_fields -- --ignored
```

GitHub 的匿名请求额度可能被同一网络的其他请求耗尽。遇到 HTTP 403 时检查权限和限流情况，待额度恢复后再试。

## 组件包与示例

[自定义组件开发方案](docs/custom-widgets-plan.md) 记录了可视化编辑、数据绑定与组件包分享的开发顺序、示例数据和验收条件。

需要生成「山间工作台」示例时，可在项目根目录执行以下命令。测试调用正式导出和导入逻辑，检查两次渲染结果逐像素一致。指定 `DAYFRAME_DEMO_DIR` 时额外输出 `.dayframe` 和预览 PNG，默认测试只写入临时目录。

```powershell
$env:DAYFRAME_DEMO_DIR = Join-Path (Get-Location) 'target\preview'
cargo test --locked --lib custom_demo_round_trip
cargo test --locked --lib standalone_demo_round_trip
Remove-Item Env:DAYFRAME_DEMO_DIR
```

第二项测试额外输出独立的 `Dayframe-0.3.0-Repo.dfwidget` 和预览 PNG。该包使用项目图标、示例 JSON 和系统默认字体。字体移植测试在临时目录中使用 egui 自带字体，比较源文件移除前后两次渲染结果。

## 分支和提交

推荐使用短生命周期功能分支。提交信息使用动词开头，说明一个完整改动，例如：

```text
feat: add grid collision validation
fix: keep previous wallpaper after request failure
```

## 本地数据

开发运行产生的配置、缓存、壁纸和日志只放在应用数据目录或被忽略的本地目录中，不提交到仓库。
