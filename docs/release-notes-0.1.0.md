# Dayframe 0.1.0 发布说明

## 版本概览

这是 Dayframe 的首个阶段性 Windows x64 版本。它提供可视化网格编辑、网络数据源、PNG 壁纸渲染和 Windows 桌面集成。

## 包含内容

- Windows x64 MSVC 发布构建
- 便携 ZIP 包
- 可选 Inno Setup 安装包
- 配置迁移和原子保存
- HTTP/HTTPS 请求、超时重试和离线缓存回退
- 渲染器基准图测试
- 多屏虚拟桌面边界测试

## 验证方式

发布工作流会依次执行以下检查。

```powershell
./scripts/quality.ps1
./scripts/package-windows.ps1
```

其中质量检查包含格式检查、所有单元和集成测试，以及 Clippy 严格检查。渲染基准图在 `tests/baselines/blank-320x200.png`，需要更新时使用 `scripts/update-render-baselines.ps1`。

## 已知限制

- 首版 Windows 屏幕检测使用系统主屏信息，渲染输出仍是统一壁纸文件。
- 安装包需要本机安装 Inno Setup。没有 `iscc.exe` 时仍会生成便携 ZIP。
- 运行 Windows API 手工验证和发布构建需要 Windows x64 MSVC 环境。
