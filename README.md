# KikyoVoice

一个在电脑上运行的实时 AI 变声工具。可以切换音色、调整音调，并配合虚拟声卡用于语音聊天或直播。声音在本地处理。

使用 Tauri 2、Vue 3 和 Rust 开发，面向 Windows 10/11 64 位系统。

## 能做什么

- 导入 RVC v2 声音模型，管理和切换音色。
- 选择麦克风、输出设备和耳机监听。
- 调整音调、音量和降噪设置。
- 使用 CPU 变声，或在兼容显卡上使用 DirectML 加速。

## 运行项目

从源码运行前，需要安装：

- Node.js 22 和 npm。
- Rust stable，使用 Windows MSVC 工具链。
- Visual Studio Build Tools，勾选“使用 C++ 的桌面开发”和 Windows SDK。
- LLVM，或 Visual Studio 中的“适用于 Windows 的 C++ Clang 工具”（提供 `clang-cl.exe`）。
- Microsoft Edge WebView2 Runtime。

处理器需要支持 AVX2、FMA 和 F16C 指令。

在 Visual Studio Developer PowerShell 中进入项目目录，执行：

```powershell
npm install
npm run tauri dev
```

生成安装包：

```powershell
npm run tauri build
```

安装包输出到 `target/release/bundle/`。

## 第一次使用

1. 在“声音模型”中导入并选用一个 RVC v2 模型（`.pth` 文件）。模型需要自行准备。
2. 打开“运行资源”，按提示下载必需文件；已有离线文件也可以直接导入。
3. 回到“工作台”，选择麦克风、输出设备和可选的监听耳机。
4. 点击“开始变声”，再按需要调整音调和音量。

有配套的 `.index` 文件时，可在模型中添加。建议使用耳机监听，避免扬声器的声音再次被麦克风录入。

用于聊天或直播时，需要先安装虚拟声卡：将 KikyoVoice 的输出设为虚拟声卡，再在聊天或直播软件中选择对应的虚拟麦克风。

## 常见问题

- **开始按钮不可用**：先选用模型，并确认必需资源已准备好。
- **听不到声音**：检查输入、输出设备和音量；设备被占用时，可关闭独占模式后重试。
- **GPU 加速不可用**：先使用 CPU。DirectML 需要兼容的显卡、驱动和运行库。

## 许可

软件许可见 [LICENSE](LICENSE)，第三方组件说明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。声音模型请遵守各自的使用许可。
