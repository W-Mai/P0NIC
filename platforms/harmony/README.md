# P0NIC — HarmonyOS NEXT (H1 Offline ArkWeb Edition)

本目录为 P0NIC 的 **HarmonyOS NEXT（API 12+ / Stage Model）一期离线方案（H1）** 工程：
- 通过内置 `ArkWeb` 虚拟源拦截（`https://p0nic.local/` → `rawfile/www/`），将瘦身后的 P0NIC WebAssembly 核心（`p0nic_bg.wasm` + `p0nic.js` + 字体与图标）**100% 离线打包进 `.hap`**；
- 零网络依赖，支持全屏沉浸式、横竖屏自适应、多点触控虚拟摇杆、蓝牙手柄、`WebAudio` 合成音效与 `localStorage` 本地存档。

> 兼容 HarmonyOS 4 及以下设备的用户，可直接安装 Release 中的 `P0NIC-android-arm64.apk`。  

## 构建 `.hap`

```sh
# 1. 在仓库根目录执行，自动编译最新 WASM 并同步至 rawfile/www/：
sh tools/build_harmony_h1.sh

# 2. 若本机未安装命令行 hvigorw，可直接用 DevEco Studio 打开 platforms/harmony/
#    签名并点击 Build -> Build Hap(s)/APP(s) -> Build Hap(s) 即可装机运行。
```
