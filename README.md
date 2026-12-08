# AcerControl

Acer 笔记本 80% 充电上限（电池健康管理）控制工具。Windows 桌面 GUI，通过 Acer 固件暴露的 WMI 接口读取与设置限充状态。

## 功能

- 开关 80% 充电上限；写入后回读固件状态确认，不一致则报错。
- 开关直接表达开/关状态；读取、设置、校准和错误提示显示在标题栏，不挤占主界面空间。
- 显示设备型号与序列号（`Win32_ComputerSystem`、`Win32_BIOS`）；点击序列号即复制。
- 手动刷新；读写在后台线程执行，操作期间界面不阻塞。

## 运行要求

- 支持固件通过 `ROOT\WMI` 提供 `BatteryControl` 接口和 80% 限充能力的 Acer 笔记本。已在 Nitro AN515-46 的 Windows 11 上实测，Windows 10 尚未验证。
- 需要 BIOS 版本 1.1.6 及以上。
- 启动时自动请求管理员权限。取消或无法提权时不会打开应用；同一台电脑只允许一个实例运行。无需安装 Acer Care Center。
- 从源码构建需要最新版稳定 Rust 和 Windows MSVC C++ 构建工具。项目采用 Rust edition 2024，`just` 可选。

## 构建与运行

双击 `acer-control.exe` 并确认 Windows 的权限提示，或在 PowerShell 中从源码构建并启动：

```powershell
git clone https://github.com/Y-ASLant/Acer-LaptopControl.git
Set-Location Acer-LaptopControl
cargo build --release --locked
Start-Process -FilePath '.\target\release\acer-control.exe'
```

| 配方 | 命令 | 作用 |
| --- | --- | --- |
| `just build` | `cargo build --release` | 构建 release 可执行文件 |
| `just clean` | `cargo clean` | 清理构建产物 |
| `just fmt` | `cargo fmt` | 格式化源码 |

`just` 不带参数时执行 `just build`。

### 编译体积

`[profile.release]` 使用 `opt-level = "z"`、`lto = "fat"`、`codegen-units = 1`、`panic = "abort"`、`strip = "symbols"`；`.cargo/config.toml` 让 MSVC 链接器以 `/DEBUG:NONE` 链接，不再生成约 3.3 MB 的 `acer_control.pdb`。可执行文件约 9.1 MB，体积主要来自 gpui 与 gpui-component。

## 工作原理

- 连接 `ROOT\WMI`，查询 `BatteryControl`，选取 `Active` 的电池控制器（内置电池编号 1）。
- 读取：`GetBatteryHealthControlStatus`；功能列表位 1 表示充电上限，位 2 表示校准。
- 写入：`SetBatteryHealthControl`，随后重新读取确认状态。
- 状态已符合目标时不写固件；校准期间拒绝修改。
- 设备信息取自 `Win32_ComputerSystem.Model` 与 `Win32_BIOS.SerialNumber`，空值或 `To Be Filled By O.E.M.` 显示“未提供”。

## 错误提示

| 提示 | 原因 |
| --- | --- |
| 请以管理员身份运行 AcerControl。 | WMI 权限不足（`0x80041003` / `0x80070005`） |
| 固件未提供 80% 限充功能。 | 没有活动的电池控制器，或功能列表不含充电上限 |
| 电池正在校准，完成后再调整限充。 | 校准期间尝试修改 |
| 固件返回的限充状态不完整。 | 响应字段缺失 |
| 无法读取限充状态（错误码 N）。 | 读取方法返回非 0 |
| 无法更改限充设置（错误码 N）。 | 写入方法返回非 0 |
| 固件回读的限充状态与设置不符。 | 写入后回读状态与目标不一致 |
| 无法访问 Acer 电池接口（…）。 | 其他 WMI 错误 |

## 项目结构

```text
src/main.rs     界面与请求调度（gpui-kit）
src/battery.rs  WMI 限充读写、状态与错误
src/device.rs   型号与序列号读取
build.rs        把 App.ico 作为资源 ID 1 嵌入可执行文件（winres）
App.ico         应用图标（16–256 px，PNG 压缩条目）
justfile        构建 / 清理 / 格式化配方
```

## 已知限制

- 电池校准期间开关不可用。

## License

MIT，见 [LICENSE](LICENSE)。
