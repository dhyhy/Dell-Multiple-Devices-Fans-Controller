# Dell Fan Controller 4.0.1

Windows x64 原生多机风扇控制台。使用 Rust 和 egui 构建，通过 IPMI 2.0 直接连接 Dell iDRAC。单个 EXE 即可运行，无需 .NET、外部 ipmitool 或 Dell 工具包。

[下载 Windows x64 便携版](https://github.com/dhyhy/Dell-Multiple-Devices-Fans-Controller/releases/download/v4.0.1/DellFanController-v4.0.1-windows-x64.zip) · [发行记录](https://github.com/dhyhy/Dell-Multiple-Devices-Fans-Controller/releases) · [Apache-2.0](LICENSE)

![原生版界面（模拟读数）](preview.png)

## 快速开始

1. 在 Windows 10/11 x64 桌面环境解压到可写目录，双击 DellFanController.exe。界面使用系统中文字体和 OpenGL 图形驱动。
2. 在受信任的管理网络中使用。确认目标 iDRAC 已开启 IPMI over LAN，UDP 623 可达，账号有管理权限。填写 IP 地址、用户名和密码，点击「测试连接」。
3. 测试连接成功后会自动扫描，也可点击「刷新读数」。右上角分别显示可用温度数量、温度总数和风扇数量。「最近读数」中点击「主选」，可在另一个温度下点击「辅助」取较高值，重复点击辅助可取消。也可从温控策略下拉框选择。未选主传感器时仅预览最高有效温度。
   - 「查看全部」列出温度、RPM 和各通道错误。温控期间按轮询间隔更新选中的温度，其他读数来自上次完整扫描。
   - 如显示「温度 0/0」，当前未识别到支持的温度记录。若显示「温度 0/N」，已发现温度记录但没有有效值，请查看对应通道提示。风扇转速不能用作温度输入。
4. 设置好曲线、轮询间隔和保护阈值后点击「启动曲线温控」。请同时在 iDRAC 中观察实际转速和温度，核实适用性。
5. 在离开前点击「恢复 BMC 自动」，确认设备已恢复。点击「保存配置」或正常退出时会在 EXE 旁写入 servers.json，密码使用 Windows 当前用户 DPAPI 加密。

## 操作说明

- **曲线**。拖动节点调节温度和转速，输入名称后保存预设。同名保存会更新已有预设。温度和转速变化都达到步进才更新，动态步进随曲线斜率调整。
- **保护**。达到高温阈值或相邻两次采样温升达到骤升阈值时请求全速，降至恢复温度后返回曲线。保护只在曲线温控模式下生效。
- **手动控制**。设置固定占空比 5% 到 100%。下发的百分比与实测 RPM 含义不同。手动模式不会跟随温度变化。
- **多机**。左侧可添加、切换、移除设备，批量检测、刷新、应用各机手动设置和恢复 BMC。忙碌或正在温控的设备会跳过批量手动设置。不要让多个程序同时控制同一台设备。
- **异常处理**。温控读数丢失、调速指令失败或正常退出时，程序会尝试将已接管的设备交还 BMC。断网、进程崩溃或设备拒绝命令时无法保证恢复，请立即检查设备。

## 兼容性与迁移

仅支持可识别为 Dell 的 IPMI 设备，以及 BMC 本地线性完整传感器记录中的摄氏温度和 RPM。部分 iDRAC 固件不支持手动调速。连接测试成功不代表调速可用。已做模拟测试，尚未在真实服务器验证。默认曲线仅作示例。

4.0.0 用户可退出旧版后只替换 EXE，保留原目录中的 servers.json。升级前请备份 servers.json。可将 3.x 的配置复制到新目录，重新刷新并选择带编号的传感器，核对阈值和曲线。换机器或 Windows 账号时需要重新输入密码。旧版 2.x 的明文密码不会导入，请妥善处理旧配置和 dfc_raw.txt 日志。

## 从源码构建

在 Windows x64 安装 Rust 稳定版 MSVC 工具链和 Visual Studio C++ 构建工具。项目配置已启用静态 CRT。

```powershell
cargo test --locked --release
cargo build --locked --release
```

生成文件为 target\release\DellFanController.exe。测试使用模拟 IPMI 传输与临时配置文件，不连接服务器。依赖版本由 Cargo.lock 固定。

## 许可

项目源自 [cw1997/dell_fans_controller](https://github.com/cw1997/dell_fans_controller)，现已用 Rust 重写。沿用 [Apache License 2.0](LICENSE)，详见 [NOTICE](NOTICE) 和 [第三方许可](THIRD-PARTY.txt)。
