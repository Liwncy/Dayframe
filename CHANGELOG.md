# Changelog

## 0.1.0

首个阶段性 Windows x64 发布版本，包含以下能力。

- eframe/egui 编辑器和基础状态管理
- 配置 JSON 读写、版本迁移、原子保存、导入导出和网格校验
- 网格区域拖拽、缩放、选区、重叠检测和属性面板
- HTTP/HTTPS 数据请求、JSON 路径、图片下载、重试和缓存回退
- Rust PNG 渲染器，支持背景图、面板、文字、列表、字段组和进度条
- Windows 壁纸设置、显示模式、主屏检测、每日任务和解锁后补设
- 配置、离线缓存、渲染基准图和多屏几何测试

构建产物由 `scripts/package-windows.ps1` 生成，包含便携 ZIP。检测到 Inno Setup 后还会生成安装程序。
