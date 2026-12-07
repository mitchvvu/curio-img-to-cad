# ODA File Converter 说明与合规集成指南

> 本文整理 ODA File Converter 的用途、工作方式、授权限制，以及在桌面应用中集成它时的合规做法与工程注意事项。
> 适用于「签名/手写图像 → 矢量化 → DXF/DWG 导出」这类需要输出 DWG 的工具（如本仓库的 Curio Trace）。

---

## 1. 它是什么

**ODA File Converter 是一个免费的、闭源的 DWG ⇄ DXF 格式转换工具**，由 ODA（Open Design Alliance，开放设计联盟）发布，主程序为 `ODAFileConverter.exe`。

它不负责绘图、编辑或渲染，只做一件事：

```
输入：一个目录里的若干 .dwg / .dxf 文件
输出：按指定版本、指定格式转换后的文件，写入另一个目录
```

## 2. 为什么需要它

- **DWG** 是 Autodesk 的专有二进制格式，没有授权无法合法地直接写入。
- **DXF** 是公开的文本格式，任何程序都能自行生成（Rust 可用 `dxf` crate，Python 可用 `ezdxf`）。

因此行业通用做法是：

```
程序自己生成 DXF  →  调用 ODA File Converter  →  得到真正的 DWG
```

这样开发者不需要 DWG 的写入授权，就能给用户提供 DWG 输出。

## 3. 工作方式

### 3.1 两种界面

- **图形界面**：选择源目录、目标目录、输出格式/版本，点击转换。
- **命令行**：可被其他程序调用（大多数软件走这条）。

### 3.2 命令行参数（概念性）

| 参数 | 含义 |
| --- | --- |
| 源目录 | 待转换文件所在文件夹 |
| 目标目录 | 输出文件夹 |
| 输入过滤器 | 例如 `*.dxf`，默认 `*.dwg;*.dxf` |
| 输出版本 / 类型 | 例如 `ACAD2018`，配合输出格式 DWG 或 DXF |
| 递归标志 | 是否处理子目录 |
| 审计标志 | 加载时对每个文件执行 audit / 修复 |

程序会识别源目录中所有匹配过滤器的文件，逐个加载并按指定版本保存到目标目录。

### 3.3 支持的版本

| ODA 版本串 | DXF 标识 | 对应版本 |
| --- | --- | --- |
| `ACAD9` | AC1004 | R9（一般不使用） |
| `ACAD10` | AC1006 | R10（一般不使用） |
| `ACAD12` | AC1009 | R12 |
| `ACAD13` | AC1012 | R13 |
| `ACAD14` | AC1014 | R14 |
| `ACAD2000` | AC1015 | R2000 |
| `ACAD2004` | AC1018 | R2004 |
| `ACAD2007` | AC1021 | R2007 |
| `ACAD2010` | AC1024 | R2010 |
| `ACAD2013` | AC1027 | R2013 |
| `ACAD2018` | AC1032 | R2018 |

> 本项目导出 DXF 使用 **R2013 / AC1027**，转换为 DWG 时可指定 `ACAD2018`，兼容性最好。

### 3.4 平台与安装包

| 平台 | 形式 |
| --- | --- |
| Windows 10+ x64 | `.msi` |
| Linux | `.rpm` / `.deb` / `.AppImage`（需 GLIBC 2.28+，Qt 运行时已内置） |
| macOS 13+ | `.dmg` / `.pkg`（Intel 与 Apple Silicon 分开） |

---

## 4. 授权与合规（重点）

### 4.1 基本事实

| 项目 | 情况 |
| --- | --- |
| 是否免费 | 免费下载、免费使用，但需同意 ODA EULA |
| 是否开源 | **不是**，闭源，仅提供二进制 |
| 非会员商业化 | **不允许**，guest 文件条款将非会员使用限制在非商业用途 |
| 能否随产品分发 | **不能**，除非拥有「再分发权（Redistribution rights）」 |
| 再分发权来源 | 需购买 ODA 会员资格 |

### 4.2 会员级别与再分发权

| 级别 | 再分发权 | Web/SaaS | 首年价格 | 续订价格 |
| --- | --- | --- | --- | --- |
| 商业（Commercial） | 有限，最多 100 份 | 否 | ~$3,000 | ~$2,250 |
| 持续（Sustaining） | 不限 | 是 | ~$7,500 | ~$4,500 |
| 创始（Founding） | 不限 | 是 | ~$37,500 | ~$18,000 |

> 价格与条款以 ODA 官网为准，此处仅为量级参考。

### 4.3 关键结论

1. **「把 exe/msi 打进你的安装包」= 再分发**，没有会员资格就是违规。
2. **「调用用户自己安装的副本」≠ 再分发**，这是免费合规的路径。
3. 商业会员的 **100 份**是按分发副本数计，打包进安装包会很快耗尽额度。
4. 即使拥有再分发权，免费转换器只提供「格式转换」能力；要**直接读写 DWG**，需要的是 **Drawings SDK**，不是它。

### 4.4 免责声明

本文为工程与合规信息整理，不构成法律意见。正式商业发布前，建议就具体分发方式向 ODA 销售或法务确认一次。

---

## 5. 集成路线对比

| 路线 | 成本 | 风险 | 说明 |
| --- | --- | --- | --- |
| **检测 + 引导用户自行安装**（推荐） | 0 | 极低 | 只调用本机已安装的副本，不分发任何 ODA 文件 |
| 购买再分发权后打包 | $3,000+/年 | 中 | 还需处理 MSI 静默安装、UAC、版本锁定、随主程序升级 |
| 只输出 DXF | 0 | 0 | DXF 几乎所有 CAD 都能打开，把 DWG 定位为可选增强 |
| 使用 LibreDWG | 0 | 中高 | GPLv3，写 DWG 能力有限，GPL 传染性需法务评估 |

## 6. 推荐实现：检测优先 + 双兜底

```
用户请求导出 DWG
  │
  ├─ 1. 检测本机 ODA File Converter
  │      ├─ 命中 → 调用 ODAFileConverter.exe 转换
  │
  ├─ 2. 未命中 → 检测 AutoCAD 2020+ 的 accoreconsole.exe
  │      ├─ 命中 → 脚本转换：DXFIN → SAVEAS 2018 → QUIT
  │
  └─ 3. 都未命中 → 禁用 DWG，提示只可导出 DXF + 提供 ODA 下载链接
```

DXF 导出**始终可用**，不依赖任何外部组件；缺少转换器只影响 DWG。

### 6.1 检测路径

按顺序探测（可通过环境变量覆盖）：

```text
环境变量覆盖：
  ODA_FILE_CONVERTER_PATH   → 指向 ODAFileConverter.exe
  AUTOCAD_ACCORE_PATH       → 指向 accoreconsole.exe

默认搜索：
  C:\Program Files\ODA\ODAFileConverter*\ODAFileConverter.exe
  C:\Program Files\ODA\ODAFileConverter\ODAFileConverter.exe
  C:\Program Files\Autodesk\AutoCAD 20*\accoreconsole.exe
  PATH 中的 ODAFileConverter / accoreconsole
```

AutoCAD 若有多个版本，优先选择版本号最大的一个。

---

## 7. 调用细节与常见坑

1. **它按文件夹工作**，没有单文件返回值。判断成功与否只能靠「输出文件存在且大小合理」（例如 > 128 字节）。
2. **临时目录必须纯 ASCII**：路径含中文/空格时，AutoCAD 脚本和部分转换流程会失败。
3. **必须加超时**（建议 120–180 秒），否则外部进程卡死会拖住整个导出流程。
4. **隐藏窗口**：Windows 下调用时使用 `CREATE_NO_WINDOW`，避免闪黑框。
5. **清理临时目录要容错**：AutoCAD 可能在转换结束后短暂占用目录句柄，需重试若干次再放弃。
6. **审计标志**：开启 `audit` 可修复轻微损坏的文件，但会拖慢速度；作为可选开关更合适。
7. **版本锁定**：不同 ODA 版本的目录名不同（`ODAFileConverter`、`ODAFileConverter 25.x` 等），匹配要用通配。
8. **首次运行可能有 GUI 依赖**：Linux 下需要 `xvfb` 抑制窗口；Windows 下一般可无界面运行。
9. **不要修改或改名 ODA 的二进制**，也不要把 DXF 改后缀冒充 DWG。
10. **单文件转换的包装方式**：新建临时输入/输出目录 → 只放一个文件 → 指定过滤器 → 调用 → 取回结果 → 改名 → 清理。

---

## 8. DWG 的其他可能方案

| 方案 | 授权 | 能力 | 备注 |
| --- | --- | --- | --- |
| 只输出 DXF | 自有 | 写 DXF | 最省事，覆盖绝大多数 CAD 使用场景 |
| ODA File Converter（外部调用） | 免费（不分发） | DXF→DWG | 推荐，零成本合规 |
| AutoCAD `accoreconsole` | 依赖用户 AutoCAD | DXF→DWG | 官方控制台，但要求用户有 AutoCAD 2020+ |
| ODA Drawings SDK | 会员授权 | 直接读写 DWG | 能力最强，成本最高，适合深度集成 |
| LibreDWG | GPLv3 | 读写 DWG（有限） | 传染病式许可，需法务评估 |

---

## 9. 本项目的落地清单（Rust / Tauri）

- [ ] 检索顺序：环境变量 → 默认安装路径 → PATH。
- [ ] 结果缓存为「转换器描述」，提供「重新检测」入口。
- [ ] 导出流程：DXF 总是可用；DWG 仅在检测到转换器时启用。
- [ ] 未检测到时，界面给出明确指引与下载链接，而不是静默失败。
- [ ] 转换过程放到后台线程 / 异步任务，UI 显示进度与耗时。
- [ ] 转换失败时，把外部进程日志尾部回传给用户，便于排查。
- [ ] 在 README 与界面中明确：DWG 依赖第三方组件，不属于本程序分发内容。

---

## 10. 参考链接

- ODA File Converter 官方下载页：<https://www.opendesign.com/guestfiles/oda_file_converter>
- ODA 会员与再分发权：<https://www.opendesign.com/oda-membership>
- ezdxf 的 ODA FC 集成文档（说明「必须由用户自行安装」）：<https://ezdxf.mozman.at/docs/addons/odafc.html>
- LibreDWG：<https://www.gnu.org/software/libredwg/>
