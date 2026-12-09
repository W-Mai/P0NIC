<div align="center">

<img src="docs/assets/logo.svg" alt="P0NIC Logo" width="420" />

### 公司修罗场生存 · Office Crucible Survivor

<p>
  <a href="https://benign.host/P0NIC/"><img src="docs/assets/badge-play-zh.svg" alt="Play in Browser" height="20" /></a>
  <a href="https://github.com/W-Mai/P0NIC/releases"><img src="docs/assets/badge-releases-zh.svg" alt="Portable Releases" height="20" /></a>
  <a href="https://github.com/W-Mai/P0NIC/actions/workflows/pages.yml"><img src="https://github.com/W-Mai/P0NIC/actions/workflows/pages.yml/badge.svg?branch=main" alt="CI & Pages" height="20" /></a>
  <a href="https://github.com/W-Mai/mirui"><img src="docs/assets/badge-engine.svg" alt="mirui v0.60" height="20" /></a>
  <img src="docs/assets/badge-rust.svg" alt="Rust 2024" height="20" />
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

- **macOS（Apple Silicon / Intel）**：解压 `P0NIC-macos-*.app.zip` 得到 **`P0NIC.app`**。
  > **macOS 首次打开提示「已损坏 / 未验证开发者」**：因为绿色包未经过 Apple 付费公证（Notarization），浏览器下载后会附带 `com.apple.quarantine` 隔离属性。在终端运行下面一行即可清除隔离并完成本地重签：
  > ```bash
  > xattr -cr P0NIC.app && codesign --force --deep --sign - P0NIC.app
  > ```
- **Windows（x86_64）**：解压 `P0NIC-windows-x86_64-portable.zip`，双击 **`P0NIC.exe`**。
- **Linux（x86_64）**：解压 `P0NIC-linux-x86_64-portable.tar.gz`，运行 **`./P0NIC/P0NIC`**。

## 本地编译与打包

> **注意**：体素光栅化吃编译优化，桌面端请始终加 `--release` 运行。

```bash
# 通过 crates.io 直接安装桌面版（需本机已安装 SDL2）
cargo install p0nic --features desktop

# 或源码桌面版直接运行（需本机已安装 SDL2）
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
