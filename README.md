# AcerControl

Acer 笔记本的 Windows 限充工具，无需安装 Acer Care Center。

- 开启或关闭 80% 充电上限，手动刷新限充状态。
- 查看设备型号、序列号和 BIOS 版本，点击序列号即可复制。

## 分支区别

**两个分支功能相同，仅界面技术栈不同。** 两者都使用 Rust，通过 WMI 调用相同的 Acer 固件接口，对机型和 BIOS 的要求一致。

| 分支 | 界面框架 |
| --- | --- |
| [master](https://github.com/Y-ASLant/Acer-LaptopControl/tree/master) | GPUI（gpui-kit） |
| [cpui](https://github.com/Y-ASLant/Acer-LaptopControl/tree/cpui) | [CPUI](https://github.com/DEEIX-AI/cpui) |

## 使用

需要支持 80% 限充的 Acer 笔记本，BIOS 版本须为 1.1.6 或更高。已在 Nitro AN515-46（Windows 11）上验证，Windows 10 尚未验证。

从 [Releases](https://github.com/Y-ASLant/Acer-LaptopControl/releases) 下载 `acer-control.exe`，双击运行并确认管理员权限提示。若电池正在校准，请等校准完成后再切换限充开关。

## 从源码构建

需要稳定版 Rust 和 Windows MSVC C++ 构建工具。以下命令构建 `master`，如需 CPUI 版，将 `--branch master` 改为 `--branch cpui`。

```powershell
git clone --branch master https://github.com/Y-ASLant/Acer-LaptopControl.git
Set-Location Acer-LaptopControl
cargo build --release --locked
```

生成的程序位于 `target\release\acer-control.exe`。

## 许可证

MIT，见 [LICENSE](LICENSE)。
