# 第三方声明

KikyoVoice 的软件许可见 `LICENSE`。以下版权和许可适用于对应的软件组件；模型权重、GPU 驱动及系统运行库分别适用其分发条款。

## 原生语音处理组件

Rust 音频业务组件、RVC 原生推理及其绑定包含以下 MIT 许可代码：

Copyright (c) 2026 w-okada

MIT 许可全文保留于工程根目录 `LICENSE`，并随应用分发。

## Microsoft DirectX Headers

Copyright (c) Microsoft Corporation.

MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED *AS IS*, WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

同一文本保留在 `native/rvc/third_party/DirectX-Headers/LICENSE`。DirectML 头文件与 DirectML 运行时 DLL 是不同分发物；本工程不内置另行下载的 Microsoft 或 NVIDIA 运行时。

## 应用和构建依赖

直接依赖包括：

| 组件 | 用途 | 许可 |
|---|---|---|
| Tauri 及 dialog、opener、single-instance 插件 | 桌面窗口、文件对话框、系统集成 | MIT 或 Apache-2.0 |
| Vue、Vite、Vue TypeScript 工具链 | 界面及前端构建 | MIT |
| TypeScript | 类型检查与开发工具 | Apache-2.0 |
| cpal | 跨平台音频设备 | Apache-2.0 |
| windows、cc、serde、serde_json、ureq、sha2、base64 | Windows API、原生编译、数据及资源处理 | MIT 或 Apache-2.0 |
| zip | 资源包处理 | MIT |

此表描述直接依赖，并非已解析依赖树的完整许可证清单。实际版本、传递依赖和各自版权应以依赖安装后的锁文件与包内许可文件为准；对外分发前应基于最终构建依赖补齐对应许可文本。开发工具不会因为用于构建就自动成为应用内置运行时。

## 模型资源

语音模型由使用者导入，模型文件的许可独立于软件许可。

公用资源在资源中心逐项展示分发地址、固定版本、字节大小、SHA-256 和许可标签：

- ContentVec / HuBERT 与 RMVPE：`https://huggingface.co/lj1995/VoiceConversionWebUI`。
- 扩展特征模型：`https://huggingface.co/IAHispano/Applio`。不同语言模型分别保留 MIT 或 Apache-2.0 标签。
- 轻量特征模型：`https://huggingface.co/wok000/vcclient_model`。

上述地址为实际资源分发标识。许可标签反映资源清单记录，不替代分发方的完整模型卡、使用约束或权利声明。应用不会将导入的权重重新授权为 MIT，也不自动上传音频或模型文件。

## 系统组件

Microsoft Edge WebView2、Windows 音频组件、DirectML 运行库和 GPU 驱动遵循各自提供方的条款。所需运行时应从可信官方渠道准备，兼容性以实际设备和模型初始化结果为准。
