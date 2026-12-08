<div align="center">

<img src="docs/assets/logo.svg" alt="P0NIC Logo" width="420" />

### 公司修罗场生存 · Office Crucible Survivor

<p>
  <a href="https://benign.host/P0NIC/"><img src="https://img.shields.io/badge/在线试玩-Play_in_Browser-f6c453?style=flat-square&logo=webassembly&logoColor=181326" alt="Play in Browser" /></a>
  <a href="https://github.com/W-Mai/P0NIC/releases"><img src="https://img.shields.io/github/v/release/W-Mai/P0NIC?include_prereleases&style=flat-square&label=Portable_Releases&color=3fb984" alt="Portable Releases" /></a>
  <a href="https://github.com/W-Mai/P0NIC/actions/workflows/pages.yml"><img src="https://img.shields.io/github/actions/workflow/status/W-Mai/P0NIC/pages.yml?branch=main&style=flat-square&label=CI%20%26%20Pages" alt="CI & Pages" /></a>
  <a href="https://github.com/W-Mai/mirui"><img src="https://img.shields.io/badge/Engine-mirui_v0.59-8a63d2?style=flat-square" alt="mirui v0.59" /></a>
  <img src="https://img.shields.io/badge/Rust-2024_Edition-d96b43?style=flat-square&logo=rust" alt="Rust 2024" />
</p>

<p>
  <strong>中文</strong> · <a href="README.en.md">English</a> · <a href="https://benign.host/P0NIC/"><strong>立即在浏览器开局 ↗</strong></a> · <a href="https://github.com/W-Mai/P0NIC/releases"><strong>下载桌面绿色包 ↗</strong></a>
</p>

<a href="https://benign.host/P0NIC/">
  <img src="docs/assets/hero_zh.png" alt="P0NIC 实机混战截图" width="100%" />
</a>

</div>

---

周五下午五点半，谁又合了主干？

**P0NIC** 是一部用纯 Rust 和 [`mirui`](https://github.com/W-Mai/mirui) 写出来的俯视角肉鸽幸存者。没有外部美术包，也没有预录音频文件：地面、弹道、弹坑余烬用矢量实时绘制，角色与 Boss 是 32 层体素切片叠出来的伪 3D 模型（Sprite Stack），连背景音乐和受击音效都是代码当场合成的。

你被困在一块 18×12 的靛蓝石板工位上，撑过 20 波排期、哈基米、急急国王和线上 P0 事故。拿上「键盘侠」「合并冲突」「蓝屏死机」或者「退退退」，把冲过来的需求全炸进坑里。

## 里头有什么

- **同源双端**：同一个 `install()` 同时跑桌面原生 `SDL2` 和浏览器 `WebAssembly + Canvas`，不搞两套前端。
- **矢量 + 体素混排**：底层是带裂纹与弹坑深度的矢量石板，中层是 `mirui-sprite-stack` 实时光栅化的体素小人与巨型 Boss，顶层是高光弹幕、激光与暴击跳字；支持俯视与第三人称追尾视角一键切换。
- **越捡越歪的肉鸽养成**：18 名可选角色、300 把武器、800 件道具。道具不光改面板，还会像《以撒的结合》一样直接长在角色身上，改变体型、色调、挂件和走路姿势。
- **九大首领与三段符卡**：从「屠夫」到「合并地狱」「线上崩盘」，每个 Boss 都有出场定格运镜、三段独立符卡（天降菜刀/代码雨、双掌拍击、环形弹幕）和随战况切变奏的合成器 BGM。

## 操作

| 按键 | 作用 |
| :--- | :--- |
| `W` `A` `S` `D` / `↑` `↓` `←` `→` | 移动（自动瞄准并开火） |
| `V` | 切换 **俯视** / **第三人称** 视角 |
| `Q` / `E` | 第三人称视角下手动旋转镜头 |
| `1` – `4` / `Enter` | 升级与商店选卡 / 确认开局 |
| `R` | 商店刷新 |
| `C` / `A` / `S` | 标题页打开 **图鉴** / **成就** / **设置** |
| `Esc` / `P` | 暂停 / 返回 |

## 绿色免安装包（Releases）

GitHub Releases 提供全平台开箱即用的绿色包（已内嵌 `SDL2` 动态库，无需安装环境）：

- **macOS（Apple Silicon / Intel）**：解压 `P0NIC-macos-*.app.zip` 得到 **`P0NIC.app`**，直接双击运行。
- **Windows（x86_64）**：解压 `P0NIC-windows-x86_64-portable.zip`，双击 **`P0NIC.exe`**。
- **Linux（x86_64）**：解压 `P0NIC-linux-x86_64-portable.tar.gz`，运行 **`./P0NIC/P0NIC`**。

## 本地编译与打包

> **注意**：体素光栅化吃编译优化，桌面端请始终加 `--release` 运行。

```bash
# 桌面版直接运行（需本机已安装 SDL2）
cargo run --release --features desktop --bin p0nic

# 在 macOS 上打包自带图标与 SDL2 dylib 的绿色 P0NIC.app（输出到 dist/P0NIC.app）
sh tools/package_macos_app.sh

# 构建 WebAssembly 网页包（输出到 web-dist/）
sh tools/build_web.sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory web-dist
```

桌面版支持命令行调节窗口与内部渲染分辨率：

```bash
cargo run --release --features desktop --bin p0nic -- --res-preset 720p --fps 120
```

## 开源许可

MIT License © [W-Mai](https://github.com/W-Mai)
