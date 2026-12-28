# Dayframe（日框）

Dayframe 是一款 Windows 桌面信息壁纸应用。用户可以布置网格区域，为每个区域配置文字、图片或网络数据，生成静态壁纸，并按计划自动更新。

项目采用纯 Rust 桌面架构。界面使用 `egui/eframe`，数据请求、缓存、布局、PNG 渲染、Windows 壁纸设置和计划任务全部由 Rust 实现。

## [下载 Windows x64 版](https://github.com/Liwncy/Dayframe/releases/latest)

选择安装版 `.exe`，或将便携版 `.zip` 解压后运行 `Dayframe.exe`。

## 项目状态

v0.3.0 加入「我的组件」。拖动文字、进度条、列表和本地图片，使用离线 JSON 或[绑定联网 API](docs/widgets.md#联网-api) 填充内容。支持接口测试、字段选择、自动刷新和断网缓存回退。通过[独立组件包](docs/widgets.md#独立组件包)分享单个设计、图片、可选字体和示例数据。

启动时直接打开已保存的方案，包括旧版的默认方案。只有找不到方案文件时才展示「今日速览」。导入本地字体时可以在应用内浏览、筛选、粘贴路径或拖放文件。

点击画布上方的「模板中心」（Ctrl+T），可查看极简、效率办公、自然风景三类主题，每类各有三套模板。点击缩略图看大图，点击「应用」替换画布，按 Ctrl+Z 可撤销。用「保存当前为模板」将自己的设计收进「我的模板」。

要分享或换电脑，在「我的模板」点开缩略图，选择「导出模板包」。一个 `.dayframe` 文件就能带上布局、样式、本地背景和选定的字体。在另一台电脑上点击「导入模板」或直接把文件拖进 Dayframe，预览后再应用。详见[打包范围和分享注意事项](docs/widgets.md#分享和迁移模板)。

新增天气、农历、节假日和每日一句。选择「模板中心 → 今日速览」即可同时预览四张卡片，也可以从组件库单独添加。在右侧「全局样式」与「组件样式」中可调整字体、字号、配色与毛玻璃效果。详见[模板中心、个性化设计、组件使用说明与数据来源](docs/widgets.md)。

第七阶段质量和发布流程已经完成，包含配置、离线缓存、渲染基准图和多屏几何测试，以及 Windows x64 便携包和 Inno Setup 安装包脚本。第六阶段 Windows 集成功能支持壁纸设置、显示模式、主屏检测、每日计划任务、解锁后补设和后台 `generate` 命令。数据请求基础支持 HTTP/HTTPS、JSON 路径、接口测试、图片下载、超时重试和缓存回退。网格编辑器支持区域拖拽移动、右下角缩放、选区管理、重叠提示和区域属性编辑。配置基础包含 JSON 读写、版本迁移、原子保存、导入导出和网格参数校验。

## 文档

- [需求文档与实施方案](docs/requirements-and-plan.md)
- [开发指南](DEVELOPMENT.md)
- [发布前检查清单](docs/qa-checklist.md)
- [0.3.0 发布说明](docs/release-notes-0.3.0.md)
- [贡献指南](CONTRIBUTING.md)
- [安全说明](SECURITY.md)

## 目标平台

- Windows 10 x64
- Windows 11 x64
- MSVC 工具链

## 主要能力

- 可视化网格布局
- 文字、图片和 HTTP/HTTPS 数据源
- JSON 字段路径选择
- 列表、字段组、图片和进度条
- Rust 直接生成 PNG 壁纸
- Windows 壁纸设置
- 每日计划任务
- 解锁后补设壁纸
- 网络失败时使用缓存
- 配置导入和导出

## 开发环境

需要安装：

- Rust stable
- `x86_64-pc-windows-msvc` 目标
- Visual Studio Build Tools 的 MSVC 和 Windows SDK

在项目目录中运行以下命令。

```powershell
cargo run
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
```

Windows x64 质量检查和发布包可以通过以下命令生成。

```powershell
./scripts/quality.ps1
./scripts/package-windows.ps1
```

渲染基准图需要更新时使用 `./scripts/update-render-baselines.ps1`。查看 [0.3.0 发布说明](docs/release-notes-0.3.0.md)和[变更记录](CHANGELOG.md)。

## 目录规划

```text
Dayframe/
├── docs/
├── src/
│   ├── app.rs
│   ├── config/
│   │   ├── load.rs
│   │   ├── migrate.rs
│   │   ├── model.rs
│   │   ├── save.rs
│   │   └── validate.rs
│   ├── layout/
│   │   ├── collision.rs
│   │   ├── geometry.rs
│   │   ├── grid.rs
│   │   └── mod.rs
│   ├── data/
│   │   ├── cache.rs
│   │   ├── client.rs
│   │   ├── image.rs
│   │   ├── json_path.rs
│   │   ├── probe.rs
│   │   └── mod.rs
│   ├── render/
│   │   ├── image.rs
│   │   ├── layout.rs
│   │   ├── model.rs
│   │   ├── panel.rs
│   │   ├── png.rs
│   │   ├── text.rs
│   │   └── mod.rs
│   ├── windows/
│   │   ├── monitors.rs
│   │   ├── scheduler.rs
│   │   ├── wallpaper.rs
│   │   └── mod.rs
│   ├── commands.rs
│   ├── lib.rs
│   ├── logging.rs
│   ├── main.rs
│   └── state.rs
├── .cargo/config.toml
├── .github/workflows/ci.yml
├── .github/workflows/release.yml
├── installer/Dayframe.iss
├── scripts/package-windows.ps1
├── scripts/quality.ps1
├── scripts/update-render-baselines.ps1
├── scripts/build-windows.ps1
├── tests/
├── CHANGELOG.md
├── Cargo.toml
├── rust-toolchain.toml
├── README.md
├── CONTRIBUTING.md
├── DEVELOPMENT.md
└── SECURITY.md
```

## 许可证

许可证将在首个可发布版本前确定。
