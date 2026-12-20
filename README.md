# Dayframe（日框）

Dayframe 是一款 Windows 桌面信息壁纸应用。用户可以布置网格区域，为每个区域配置文字、图片或网络数据，生成静态壁纸，并按计划自动更新。

项目采用纯 Rust 桌面架构。界面使用 `egui/eframe`，数据请求、缓存、布局、PNG 渲染、Windows 壁纸设置和计划任务全部由 Rust 实现。

## 项目状态

当前处于项目准备阶段，需求文档和实施方案已经完成，源码尚未开始开发。

## 文档

- [需求文档与实施方案](docs/requirements-and-plan.md)
- [开发指南](DEVELOPMENT.md)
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

## 目录规划

```text
Dayframe/
├── docs/
├── src/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── README.md
├── CONTRIBUTING.md
├── DEVELOPMENT.md
└── SECURITY.md
```

## 许可证

许可证将在首个可发布版本前确定。