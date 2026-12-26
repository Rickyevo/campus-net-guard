<div align="center">

<img src="assets/banner.png" alt="Campus Net Guard — 通用深澜 Srun4k 校园网自动重连工具" width="100%" />

<br />

<p>
  <a href="https://github.com/Rickyevo/campus-net-guard/releases/tag/v2.0.0"><img src="https://img.shields.io/badge/Release-v2.0.0-FEF08A?style=flat-square&logo=github&logoColor=FEF08A&labelColor=1F2937" alt="Release v2.0.0" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-BAE6FD?style=flat-square&labelColor=1F2937" alt="Windows 10/11 x64" />
  <img src="https://img.shields.io/badge/Rust-Zero%20Deps-FBCFE8?style=flat-square&logo=rust&logoColor=FFFFFF&labelColor=1F2937" alt="Rust Zero Deps" />
  <img src="https://img.shields.io/badge/Size-~558%20KB%20Static-BBF7D0?style=flat-square&labelColor=1F2937" alt="~558 KB Static" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-FDFBF5?style=flat-square&labelColor=1F2937" alt="MIT License" /></a>
</p>

<p>
  <a href="#核心亮点">核心亮点</a> ·
  <a href="#工作流与防踢下线策略">工作流</a> ·
  <a href="#资源占用">资源占用</a> ·
  <a href="#快速开始">快速开始</a> ·
  <a href="#从源码编译">源码编译</a> ·
  <a href="#常见问题">常见问题</a>
</p>

</div>

---

> [!NOTE]
> **通用且隐私优先**：本仓库不包含任何特定学校地址、运营商后缀或 Wi-Fi 预设。凡是使用**深澜 Srun4k（无验证码、非 SSO 重定向）**的高校均可填写自己的配置直接使用；所有账号、密码（**Windows DPAPI** 绑定当前系统用户加密）及历史记录仅保存在本机 `%LOCALAPPDATA%\CampusReconnect\`，绝不上传至任何第三方服务器。

## 核心亮点

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>⚡ 内核事件驱动 · 零轮询空转</h3>
      监听 <code>WlanRegisterNotification</code>、<code>NotifyIpInterfaceChange</code>、<code>NotifyUnicastIpAddressChange</code>、休眠唤醒与锁屏解锁事件，断网与切网毫秒级响应，空闲时 CPU 接近 0%。
    </td>
    <td width="50%" valign="top">
      <h3>🔍 三重真实联网验证 · 防假在线</h3>
      多站点防劫持 HTTP 校验（小米 <code>204</code> / 微软 <code>connecttest</code> / 苹果 <code>hotspot-detect</code>，不跟随 302 跳转）+ 系统证书 HTTPS TLS <code>HEAD</code> 检测 + 门户 <code>rad_user_info</code> 核验。
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🔁 防踢下线自愈 · 智能不打断</h3>
      连续 2 次重连或核验失败后先<strong>开关一次 Wi-Fi</strong> 刷新网卡会话；若仍失败且配置了「备用 Wi-Fi」，再切换过去（不认证）并切回首选 Wi-Fi 刷新 AC/DHCP。默认仅在断网时切回校园网，支持忽略列表。
    </td>
    <td width="50%" valign="top">
      <h3>🎨 轻手绘板书风 · 极低常驻内存</h3>
      暖米白点阵纸（<code>#FDFBF5</code>）+ 炭黑圆角细线（<code>#1F2937</code>）+ 荧光黄与粉彩点缀的无边框界面；关闭窗口即销毁 GUI 并裁剪工作集，4 枚同款手绘托盘图标实时指示状态。
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🔐 本机 DPAPI 加密 · 零网络侵入</h3>
      密码经 <code>CryptProtectData</code> 加密落盘，配置与日志均无明文密码。<strong>绝不修改</strong>系统代理、路由表、网卡或 TUN 设置（仅在内部过滤 <code>198.18.0.0/15</code> 等虚拟地址）。
    </td>
    <td width="50%" valign="top">
      <h3>📝 精简记录 · 一键导出 CSV</h3>
      跳过无意义的常规启停流水，专注记录断网、重连尝试、Wi-Fi 刷新、认证成功、休眠唤醒与设置变更；支持分类筛选与 CSV 导出，方便排查校园网踢线规律。
    </td>
  </tr>
</table>

## 工作流与防踢下线策略

<p align="center">
  <img src="assets/flow.png" alt="事件驱动与防踢下线重连流程" width="100%" />
</p>

> [!TIP]
> 只有 **账号/密码错误、禁用、欠费** 等必须人工处理的情况才会自动暂停重试，避免错误尝试导致账号被锁；临时踢线与僵尸会话会自动重试并触发刷新恢复。

## 资源占用

<sub>测试环境：Windows 11 x64（原生 Rust + Win32 编译实测）</sub>

| 指标 | 实测表现 |
| :--- | :---: |
| **单文件体积** | **`~438 KB`**（动态 CRT）/ **`~558 KB`**（静态独立版） |
| **后台进程数** | **`1 个原生进程`** |
| **静默托盘 RSS（未打开界面）** | **`~0.52 MB`**（工作集裁剪） |
| **静默托盘私有内存（未打开界面）** | **`~2.70 MB`** |
| **Wi-Fi 状态查询耗时** | **`~8–9 ms`**（原生 `wlanapi.dll`） |
| **断网 / IP 变更感知** | **`内核事件毫秒级推送`** |

<sub>注：打开一次设置界面再关闭后，Windows 会保留 <code>gdiplus.dll</code> 映射，常驻内存会略高于未打开前。</sub>

## 快速开始

### 1. 下载即用

前往 **[Releases](https://github.com/Rickyevo/campus-net-guard/releases/tag/v2.0.0)** 下载 **`CampusNetGuard-v2.0.0-win-x64.exe`**（静态 CRT 编译，无需 VC++ 运行库或 Python 环境），双击即可直接运行。

- 在软件「账号与设置」页可直接勾选 **开机自动启动**（写入当前用户 `HKCU\...\Run`，免管理员权限）。
- 若想使用仓库内的辅助脚本，将下载的文件重命名并放入 `dist/校园网自动重连.exe`：
  - [安装并开机自启.bat](安装并开机自启.bat) · [创建桌面快捷方式.vbs](创建桌面快捷方式.vbs) · [卸载开机自启.bat](卸载开机自启.bat)

### 2. 首次配置速查

首次启动会自动打开「账号与设置」页，填写后点击 **「保存并立即生效」**：

| 配置项 | 填写说明 |
| :--- | :--- |
| **认证网址** | 学校深澜门户地址，例如 `http://auth.your-school.edu.cn` 或门户 IP |
| **运营商** | 纯账号选「无后缀」；需后缀选「自定义后缀」并填写（如 `@unicom`、`@telecom`、`@cmcc`，自动补全 `@`） |
| **账号 / 密码** | 本人校园网账号密码，保存时自动通过 Windows DPAPI 加密 |
| **AC_ID** | 默认 `1`，勾选「自动探测 AC_ID」时自动从门户页面读取 |
| **首选 / 备用 Wi-Fi** | 需先在 Windows 中连接并保存过一次配置；填写备用 Wi-Fi 可开启 2 次失败切换刷新会话 |
| **忽略 Wi-Fi** | 如手机热点、家庭宽带等，处于忽略列表时不会打断当前网络（可点击 `+ 当前` 一键加入） |

## 从源码编译

**环境要求**：Windows 10/11 x64 · Rust (`stable-x86_64-pc-windows-msvc`) · Windows SDK（含 `rc.exe`）

```powershell
# 标准编译（~438 KB，动态链接 VCRUNTIME140.dll）
cargo build --release --manifest-path native/Cargo.toml

# 静态 CRT 独立编译（~534 KB，仅依赖 Windows 系统自带 DLL，推荐分发使用）
$env:RUSTFLAGS="-C target-feature=+crt-static"
cargo build --release --manifest-path native/Cargo.toml
```

编译产物位于 `native/target/release/校园网自动重连.exe`。

```powershell
# 运行本地自检（不访问特定门户）
.\dist\校园网自动重连.exe --self-test --self-test-out selftest.txt

# 附带只读门户连通性核验
.\dist\校园网自动重连.exe --self-test --portal-url http://你的认证地址 --self-test-out selftest.txt
```

## 更多信息

<details>
<summary><strong>📁 目录结构</strong></summary>

```text
campus-net-guard/
├── native/                 # 原生 Rust + Win32 + GDI+ 主工程（零第三方 crate）
│   ├── src/                # 内核监控、Srun4k 协议、GDI+ 板书风界面、托盘与 DPAPI
│   ├── app.manifest        # DPI 感知与清单配置
│   ├── app.rc              # 图标与版本信息资源
│   └── build.rs            # 调用 rc.exe 编译资源
├── assets/                 # 手绘圆角方块图标 (app.ico) 与 README 视觉图
├── 安装并开机自启.bat        # 辅助开机自启脚本
├── 卸载开机自启.bat          # 移除开机自启脚本
└── 创建桌面快捷方式.vbs      # 创建桌面快捷方式
```

</details>

<details>
<summary><strong>💾 本地数据存储路径</strong></summary>

所有用户数据均位于 `%LOCALAPPDATA%\CampusReconnect\`，卸载时直接删除该目录即可彻底清除：

- `config.json`：设置与 DPAPI 加密后的密码
- `history.jsonl`：断网、重连、刷新与唤醒记录
- `stats.json`：累计统计数据
- `app.log`：轮转运行日志

</details>

<details>
<summary><strong>❓ 常见问题</strong></summary>

- **Q：Wi-Fi 下拉列表里为什么出现了手机热点或家里的 Wi-Fi？**
  列表读取自 Windows 已保存的 WLAN 配置（`WlanGetProfileList`），方便你选择；软件**只会**连接你在「首选 / 备用 Wi-Fi」里明确填写的网络。
- **Q：我开了代理 / TUN 模式，软件会改动我的网络设置吗？**
  不会。软件不修改任何代理、路由表、DNS 或网卡配置，仅在内部忽略 `198.18.0.0/15` 等虚拟 IP，避免把假地址提交给门户。
- **Q：别的电脑下载 exe 能直接用吗？**
  Releases 中的 `CampusNetGuard-v2.0.0-win-x64.exe` 使用 `+crt-static` 编译，仅依赖 Windows 系统 DLL，拷贝到任意 Windows 10/11 x64 电脑双击即可运行。
- **Q：遇到学校门户有验证码或统一身份认证（CAS/SSO）怎么办？**
  目前仅适配无验证码、直接认证的深澜 Srun4k 门户，不包含也不计划加入验证码识别或绕过功能。

</details>

---

<div align="center">

基于 **[MIT License](LICENSE)** 开源 · 仅用于本人合法账号断线自动重连，不含任何破解或绕过机制

<sub>如果觉得好用，欢迎点一个 Star · 有问题欢迎提交 <a href="https://github.com/Rickyevo/campus-net-guard/issues">Issue</a></sub>

</div>
