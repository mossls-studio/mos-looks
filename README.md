# mos_looks (`mos.looks`)

EffectCraft 外部效果辅助程序（v1.0.0，`mos.looks`，分类 `MOS 调色 / MOS Color`），并附带配套 ScriptUI 风格编辑面板。

- 对应概念：Magic Bullet Looks 风格多阶段电影调色管线（原创洁净室纯 Rust 实现，无第三方闭源依赖）
- 状态：**v1.0.0 已实现**（Rust Helper 二进制 + 4 阶段纯 Rust 引擎 + 配套 ScriptUI 编辑面板 + 自动化测试与 CLI 端到端验证）
- 许可：`Apache-2.0`，见 [`LICENSE`](LICENSE)

## 功能特性

按光学顺序执行的 4 阶段可开关调色管线（支持预乘 RGBA `f32`、HDR 超白值与透明通道保护）：

1. **主体调色（Subject）**：线性光 EV 曝光、Rec.709 亮度保持白平衡（色温/色调）、阴影/高光恢复、平滑对比度（HDR 延续）、饱和度。
2. **色彩与分区（Matte & Color）**：柔光青橙/自定义分离色调（含平衡与阴影/高光着色）、三路色轮（Lift / Gamma / Gain）、局部中间调清晰度 / 质感（Clarity / Pop）。
3. **镜头光学（Lens）**：径向色差（R/B 位移）、亮部双层高斯漫射柔光（Diffusion / Haze）、可调圆度/中点/羽化的径向暗角（Vignette）与镜头中心。
4. **胶片质感（Film）**：红橙乳剂红晕光渗（Halation）、电影 S 曲线（含 HDR 肩部压缩）、压黑与抬黑（Crush / Fade Blacks）、时间确定性平滑胶片颗粒（支持大小、色彩与种子）。

### 内置 8 套电影预设

| 索引 | 中文 | English |
| --- | --- | --- |
| 0 | 自定义参数 | Custom |
| 1 | 大片青橙 | Blockbuster Teal-Orange |
| 2 | 赛博霓虹 | Cyberpunk Neon |
| 3 | 跳漂白银 | Bleach Bypass |
| 4 | 暖调胶片 | Warm Film |
| 5 | 冷峻暗调 | Moody Dark |
| 6 | 鲜亮动漫 | Anime Vibrant |
| 7 | 高对比冲击 | High-Contrast Impact |

### 参数与架构概览

- **API 2 Manifest**：43 个参数（58 个 `flat` `f64` 槽位 + 1 个 `text` 槽位 `preset_json`），无画布外扩（`padding: false`），无回调依赖。
- **双语本地化**：启动时按 `mos-suite.json`（及 `MOS_LANG` / `MOS_NAMES_LANG` / `MOS_PARAMS_LANG` 环境变量）自动切换中/英文名、分组、参数名及预设列表。
- **`preset_json` 覆盖**：支持通过 `preset_json` 文本参数传入完整或局部 4 阶段配置 JSON（非法或空字符串自动安全回退，不中断渲染）；Effect Controls 的各滑块作为增量叠加于预设/JSON 之上，`mix=0` 或 `strength=0` 保证逐比特恒等输出。
- **解耦架构**：`helper/src/engine.rs` 与 `helper/src/blur.rs` 为零协议/零 `serde_json`/零 `std::io` 纯 Rust 算法模块，便于未来迁移至 `storytold/craft-extensions` 原生插件与面板。
- **配套编辑器**：[`editor/mos_looks_editor.jsx`](editor/mos_looks_editor.jsx) 为 EffectCraft 可停靠 ScriptUI 面板，详见 [`editor/README.md`](editor/README.md)。

## 目录结构

```text
mos_looks/
  helper/
    Cargo.toml          # effectcraft-helper-mos-looks crate
    src/
      blur.rs           # 多线程可分离降采样高斯近似模糊（纯 Rust）
      engine.rs         # 4 阶段电影调色渲染引擎 + 单元测试（纯 Rust）
      manifest.rs       # API 2 manifest、flat/texts 解析与 preset_json 校验
      lang.rs           # mos-suite.json 多路径双语本地化
      i18n.json         # zh/en 本地化字典
      main.rs           # Helper Protocol v1 薄壳（@ec-helper JSONL）
  editor/
    mos_looks_editor.jsx  # 配套可停靠 ScriptUI 编辑面板
    README.md             # 面板安装与说明
  tools/
    test_helper.py      # 协议、数值、全预设、JSON 覆盖与 effectcraft-cli E2E 测试
  tests/                # 测试目录（tests/out/ 不入库）
```

## 构建与测试

```bash
# 1. 单元测试
cargo test --manifest-path helper/Cargo.toml --offline

# 2. 发布构建
cargo build --release --manifest-path helper/Cargo.toml --offline
mkdir -p dist
cp helper/target/release/effectcraft-helper-mos-looks dist/effectcraft-helper-mos-looks
chmod +x dist/effectcraft-helper-mos-looks

# 3. 协议 + 视觉样例 + effectcraft-cli 端到端测试
python3 tools/test_helper.py dist/effectcraft-helper-mos-looks
```

## 许可

Apache-2.0，见 [`LICENSE`](LICENSE)。
