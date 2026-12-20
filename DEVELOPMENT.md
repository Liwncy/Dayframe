# 开发指南

## 环境要求

- Windows 10 或 Windows 11
- Rust stable
- `x86_64-pc-windows-msvc` 目标
- Visual Studio Build Tools
- Windows 10 SDK 或更高版本

使用 `rust-toolchain.toml` 可以让 rustup 自动选择项目工具链。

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

涉及渲染的修改需要更新基准图片或说明视觉差异。涉及 Windows API 的修改需要在 Windows 环境完成手工验证。

## 分支和提交

推荐使用短生命周期功能分支。提交信息使用动词开头，说明一个完整改动，例如：

```text
feat: add grid collision validation
fix: keep previous wallpaper after request failure
```

## 本地数据

开发运行产生的配置、缓存、壁纸和日志只放在应用数据目录或被忽略的本地目录中，不提交到仓库。