# Dell Fan Controller 3.0

Windows 多服务器风扇控制台。通过 IPMI 连接 Dell iDRAC，在同一窗口查看各台服务器的温度、控制模式和最近下发的风扇占空比。支持固定转速、曲线温控和恢复 BMC 自动控制。

[下载源码版](https://github.com/dhyhy/Dell-Multiple-Devices-Fans-Controller/releases/latest) · [上游项目](https://github.com/cw1997/dell_fans_controller) · [Apache-2.0](LICENSE)

![模拟设备界面示例](preview.png)

## 发布状态

v3.0.0 仅发布源码。本地构建的 EXE 被火绒隔离，检测名为 TrojanSpy/MSIL.Stealer.iu，尚未确认原因。请保留安全防护，在完成独立审查前不要使用真实凭据或连接生产设备。测试使用模拟 IPMI，未经真实服务器验证。

## 安装与连接

1. 准备 Windows 和 .NET Framework 4.8。从源码构建后将 DellFanController.exe 放入当前用户可写的独立目录。
2. **另备 Windows 版 ipmitool**，需要支持 lanplus 和 -E。将已有安装中的 Dell 文件夹及依赖复制到程序旁，确认路径为 `Dell\SysMgt\bmc\ipmitool.exe`。可沿用旧版的完整 Dell 目录。发布包不捆绑第三方工具。
3. 确认目标设备已启用 IPMI over LAN，账号有相应权限。运行 DellFanController.exe，输入地址、用户名和密码，点击「测试连接」，然后「刷新读数」。
4. 选择主温度传感器，可再选一个辅助传感器。两者都选时按较高值调速。点击「保存配置」将设置写入程序目录的 servers.json。

## 控制方式

- **手动控制**。设置 5% 到 100% 后点击「应用手动」。手动模式不会按温度调整转速。
- **曲线温控**。拖动节点，设定温度与转速的对应关系。输入预设名保存曲线，或选择已有预设加载。启动后按设定间隔采样，温度和转速变化达到步进才更新，动态步进会在曲线陡峭处减小转速步进。
- **紧急全速**。启用保护后，达到高温阈值或单次温升达到设定值时请求全速，降至恢复温度后回到曲线。已接管时读数丢失或调速失败，程序会尝试恢复 BMC 自动模式。
- **批量操作**。侧栏可并行检测、刷新、应用各机手动值或恢复自动。手动批量设置跳过正在温控或忙碌的设备。请勿用不同地址重复添加同一设备。
- **结束控制**。点击「恢复 BMC 自动」。正常退出也会尝试交还控制权。异常退出、断网或命令失败可能使设备继续保持手动转速，请通过 iDRAC 独立核实散热状态。

显示的百分比是已成功下发的命令值，实际 RPM 请查看「传感器列表」。连接成功不代表固件支持手动调速。不同型号、固件和散热环境需单独验证，默认参数仅作示例。

## 从 2.x 升级

先备份旧配置。可复制旧 servers.json 到新程序目录，重新输入密码并核对传感器和保护阈值后保存。旧版不超过 30 的紧急阈值按单次温升迁移，高温阈值默认 75°C。新版使用 Windows 当前用户的 DPAPI 加密保存密码，换账号或机器后需重新输入。旧版桌面 dfc_raw.txt 和旧配置可能包含明文密码，请妥善处理并更换可能泄露的凭据。

## 构建与测试

安装 .NET Framework 4.8 Developer Pack，在仓库根目录用 PowerShell 执行以下命令。

```powershell
& "$env:windir\Microsoft.NET\Framework\v4.0.30319\MSBuild.exe" DellFanController.sln /t:Rebuild /p:Configuration=Release
.\tests\Run.ps1
```

构建输出为 DellFanController\bin\Release\DellFanController.exe。测试在独立临时目录运行模拟 ipmitool，使用虚构的设备地址与凭据，不访问实际服务器。

## 许可与致谢

本项目基于 cw1997 的 dell_fans_controller 修改，应用源码按 [Apache License 2.0](LICENSE) 发布。详见 [NOTICE](NOTICE)。第三方工具和依赖保留各自许可，不在本项目授权范围内。旧版开发使用了 DeepSeek V4 Pro。
