# AcerControl

Acer 笔记本的 Windows 限充工具，用于开关固件提供的 80% 充电上限。

## 功能

- 开关限充或手动刷新；读取、设置和错误提示显示在标题栏。
- 设备信息显示型号、序列号和 BIOS 版本。序列号可用时，点击即可复制，成功后会短暂提示。

## 运行要求

- 需要支持 80% 限充的 Acer 笔记本。已在 Nitro AN515-46（Windows 11）上验证；Windows 10 尚未验证。
- 需要 BIOS 版本 1.1.6 及以上。
- `acer-control.exe` 要求管理员权限：双击由 Windows 请求 UAC 授权，取消或未授权时不会启动。无需安装 Acer Care Center。

## 构建与运行

双击 `acer-control.exe` 并确认 Windows 权限提示。从源码构建需要最新版稳定 Rust 和 Windows MSVC C++ 构建工具：

```powershell
git clone https://github.com/Y-ASLant/Acer-LaptopControl.git
Set-Location Acer-LaptopControl
cargo build --release --locked
Start-Process -FilePath '.\target\release\acer-control.exe'
```

已安装 `just` 时，可用 `just build` 构建、`just check` 检查、`just clean` 清理、`just fmt` 格式化。

## 常见情况

- **提示固件不支持限充**：检查机型和 BIOS 版本。
- **电池正在校准**：校准完成后再切换限充开关。

## 许可证

MIT，见 [LICENSE](LICENSE)。
