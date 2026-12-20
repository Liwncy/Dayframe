# Dayframe（日框）

Dayframe 是一款 Windows 桌面信息壁纸应用。用户可以布置网格区域，为每个区域配置文字、图片或网络数据，生成静态壁纸，并按计划自动更新。

项目采用纯 Rust 桌面架构。界面使用 `egui/eframe`，数据请求、缓存、布局、PNG 渲染、Windows 壁纸设置和计划任务全部由 Rust 实现。

## 项目状态

第七阶段质量和发布流程已经完成，包含配置、离线缓存、渲染基准图和多屏几何测试，以及 Windows x64 便携包和 Inno Setup 安装包脚本。第六阶段 Windows 集成功能支持壁纸设置、显示模式、主屏检测、每日计划任务、解锁后补设和后台 `generate` 命令。数据请求基础支持 HTTP/HTTPS、JSON 路径、接口测试、图片下载、超时重试和缓存回退。网格编辑器支持区域拖拽移动、右下角缩放、选区管理、重叠提示和区域属性编辑。配置基础包含 JSON 读写、版本迁移、原子保存、导入导出和网格参数校验。

## 文档

- [需求文档与实施方案](docs/requirements-and-plan.md)
- [开发指南](DEVELOPMENT.md)
- [发布前检查清单](docs/qa-checklist.md)
- [0.1.0 发布说明](docs/release-notes-0.1.0.md)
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

项目初始化完成后，预计使用以下命令：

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

渲染基准图需要更新时使用 `./scripts/update-render-baselines.ps1`。发布说明位于 [0.1.0 发布说明](docs/release-notes-0.1.0.md)，变更记录位于 [CHANGELOG.md](CHANGELOG.md)。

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
