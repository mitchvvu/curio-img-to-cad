# DXF / DWG 导出说明

> 本文说明 Curio LineTrace 的 CAD 导出能力：实现方式、文件版本、图层与几何约定，以及已知的兼容性限制。

---

## 1. 概览

导出由纯 Rust 的 [acadrust](https://crates.io/crates/acadrust) 库完成（当前版本 `0.6.9`），**不依赖 AutoCAD、ODA File Converter 或任何外部程序**。

```text
矢量化结果 (VectorResult)
  → build_document() 构建 CadDocument
  → DxfWriter 写出 .dxf  /  DwgWriter 写出 .dwg
```

两条导出路径共享同一份文档构建逻辑，因此 DXF 与 DWG 的几何、图层、单位完全一致，只有序列化格式不同。实现位于 [cad_export.rs](file:///d:/_Code/curio-img-to-cad/src-tauri/src/cad_export.rs)。

## 2. 导出格式

| 格式 | 写出方式 | 版本 | 单位 |
| --- | --- | --- | --- |
| DXF | `DxfWriter::write_to_vec` | R2010 / AC1024 | 毫米 |
| DWG | `DwgWriter::write_to_file` | R2010 / AC1024 | 毫米 |

- 文档头设置 `insertion_units = 4`（毫米）、`measurement = 1`（公制）。
- 扩展名由导出函数统一校正：目标路径若不是对应后缀，会自动替换为 `.dxf` / `.dwg`。
- 界面上导出格式为 DXF / DWG 二选一，DWG 与 DXF 同等可用，无需前置安装。

## 3. 几何映射

### 3.1 坐标与尺寸

- 以所有路径的包围盒为基准，把像素坐标等比缩放到用户指定的**目标宽度**（毫米），高度按比例推导。
- 目标宽度会被限制在 `5–2000 mm` 区间。
- Y 轴在变换时翻转，保证 CAD 中正向朝上、图形不镜像。
- 连续重合点（距离 ≤ 1e-7）会被清理，首尾闭合点会被去除，避免生成零长度线段。

### 3.2 实体与图层

| 矢量结果 | CAD 实体 | 图层 |
| --- | --- | --- |
| 中心线模式 `centerline` | `LwPolyline` | `CENTERLINE` |
| 轮廓模式 `outline` | `LwPolyline` | `OUTLINE` |
| 轮廓填充 | `Hatch`（solid） | `FILL` |

- 图层 `CENTERLINE`、`OUTLINE`、`FILL` 在导出时自动创建，颜色为白色（ByLayer 引用）。
- **轮廓模式下**会额外生成实心填充：按路径层级 `depth` 的奇偶判断外轮廓与孔洞——
  - 偶数层视为外边界，强制逆时针；
  - 其直接子路径（奇数层）视为孔洞，强制顺时针，并作为同一 `Hatch` 的边界路径写入。
- 填充使用 `HatchStyleType::Normal`，孔洞能正确挖空。

### 3.3 线宽

- 导出不再暴露线宽参数，几何实体统一使用 `ByLayer`，图层线宽写入 `Default`。
- 这样在各 CAD 中打开时，线宽沿用目标软件的默认显示规则，不携带任何自定义线宽。

## 4. 错误处理

| 错误码 | 触发条件 | 界面提示 |
| --- | --- | --- |
| `no_vector` | 没有可导出的路径，或清理后无可写入实体 | 无矢量结果 |
| `dxf_failed` | DXF 序列化/写入失败 | DXF 写入失败 |
| `dwg_failed` | DWG 序列化/写入失败 | DWG 写入失败 |

导出在后台任务中执行，返回结果包含输出路径、实际尺寸、实体数量、所用后端（`dxf` / `acadrust`）与耗时，界面据此展示导出摘要。

## 5. 已知限制与排查

1. **DWG 兼容性**：acadrust 生成的 DWG 在个别老旧 CAD 版本中兼容性弱于 AutoCAD 官方输出。若对方打不开 DWG，优先让对方改用 DXF 验证几何是否正确，再判断是否为格式兼容问题。
2. **仅支持 R2010 / AC1024**：如需更旧版本（如 R2000、R12），需另行降级转换，当前不提供。
3. **不写标注与图框**：导出仅包含折线/填充几何与图层、线宽、单位信息，不含文字、标注、视口。
4. **大图性能**：导出为同步构建 + 一次性写入，超大路径集合会增加内存占用；耗时随实体数量线性增长。
5. **DPI 不参与导出**：输出物理尺寸只由「目标宽度（mm）」决定，源图 DPI 仅用于界面上的默认宽度建议。

## 6. 历史说明

早期方案曾考虑调用外部 ODA File Converter 或 AutoCAD `accoreconsole` 将 DXF 转为 DWG，但存在分发授权与外部依赖问题。当前版本已完全移除该路线，改为进程内直接写出 DWG，因此不再需要检测、引导或打包任何第三方转换器。
