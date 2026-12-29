# Power

[English](../../README.md) | [Bahasa Indonesia](README.id.md) | [Deutsch](README.de.md) | [Español](README.es.md) | [Français](README.fr.md) | [Português (Brasil)](README.pt-BR.md) | [Русский](README.ru.md) | [العربية](README.ar.md) | [हिन्दी](README.hi.md) | **简体中文** | [日本語](README.ja.md) | [한국어](README.ko.md)

> 本文档为译文。如与[英文版 README](../../README.md) 有出入，以英文版为准。

Power 是一款用 Rust 编写的 Windows 11 语音助手。说一声“hey Power”，它就能打开应用、文件夹和文件，搜索网页，读取屏幕内容，点击、输入文字、运行命令以及设置提醒。它会用语音回答，并在桌面上显示一个全息球体。

语音识别和语音合成都在您的电脑上运行。语言模型也可以在本机运行，或者使用任何提供 OpenAI 兼容 API 的服务商。

**支持的语音语言**：英语，另可选择印度尼西亚语或普通话。不支持其他语言的语音命令。

## 目录

- [功能](#功能)
- [系统要求](#系统要求)
- [安装](#安装)
- [配置](#配置)
- [使用方法](#使用方法)
- [手机应用](#手机应用)
- [工作原理](#工作原理)
- [安全与隐私](#安全与隐私)
- [故障排除](#故障排除)
- [开发与贡献](#开发与贡献)
- [团队](#团队)
- [许可证](#许可证)

## 功能

| 类别 | 示例 |
|---|---|
| 应用、文件夹和文件 | “打开 Microsoft Word”、“打开 projects 文件夹”、“打开文件 budget 2026” |
| 浏览器和屏幕 | “搜索火车票”、“点击登录”、“关闭 YouTube 标签页” |
| 窗口、音量和亮度 | "Switch to Chrome", "set the volume to 50%", "dim the screen" |
| 音乐、天气和提问 | “播放《波西米亚狂想曲》”、“明天会下雨吗？” |
| 快速回答 | "240 的 15% 是多少？", "100 美元是多少人民币？", "东京现在几点？" |
| 提醒、清单和笔记 | “晚上 7 点提醒我给银行打电话”、“add milk to the shopping list”、“what's on my agenda today?” |
| Power 本身 | “把颜色改成蓝色”、“打开设置”、“再见” |

[用户指南](../GUIDE.md)（英文）对各项功能有完整说明。

## 系统要求

- Windows 11。
- [Rust](https://www.rust-lang.org/tools/install) 1.95 或更高版本，用于编译 Power。
- NVIDIA 显卡，用于运行 whisper.cpp 的 CUDA 版本。Power 已在 6 GB 显存的显卡上测试，语音识别与本地语言模型共用该显卡。
- 支持工具调用和图像的语言模型，可在本机运行，也可由服务商提供。读取屏幕可以使用单独的模型。

## 安装

快捷方式：先完成第 3 节的第 1 步，然后运行 `cargo run --release -- setup`。该命令会先征求同意，再下载并校验第 1 节和第 2 节所述的文件。

### 1. 语音识别

1. 从 whisper.cpp 的 [`b5907`](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907) 版本下载 `whisper-bin-win-cuda-12.4.0-x64.zip`，并解压到 `%LOCALAPPDATA%\power-whisper\bin`。
2. 将以下任一 [Whisper 模型](https://huggingface.co/ggerganov/whisper.cpp/tree/main)放入 `%LOCALAPPDATA%\power-whisper\models`。如果两个都在，Power 会使用较大的那个。

   | 模型 | 显存 | 正确命令数：印度尼西亚语 | 正确命令数：英语 |
   |---|---:|---:|---:|
   | `ggml-large-v3-turbo-q5_0.bin` | 0.9 GB | 89 / 108 | 56 / 60 |
   | `ggml-large-v3-q5_0.bin` | 1.7 GB | 96 / 108 | 59 / 60 |

   测试命令均为短句，由合成语音朗读，并加入了回声和噪声。
3. 可选：将 [`smart-turn-v3.2-cpu.onnx`](https://huggingface.co/pipecat-ai/smart-turn-v3)（8 MB，BSD 2-clause）放入同一个 `models` 文件夹。有了它，Power 能判断一句话是否说完，并在您停顿思考时等待。

### 2. 语音

Power 使用它找到的第一个语音：

1. Supertonic 3，三者中唯一为印度尼西亚语配置的语音。将 `sherpa-onnx-supertonic-3-tts-int8-2026-05-11`（sherpa-onnx 的 [`tts-models`](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models) 版本）解压到 `%LOCALAPPDATA%\power-voice`。
2. [Pocket TTS](https://github.com/kyutai-labs/pocket-tts)（`alba`）。将 Windows 版本（v4.0.1）解压到 `%LOCALAPPDATA%\power-voice\pocket` 下的一个文件夹。首次运行时会从 Hugging Face 下载模型。
3. Windows 内置语音，无需设置。

设置 `POWER_VOICE` 后，英语使用指定的 Pocket TTS 语音，Supertonic 只说印度尼西亚语。普通话有专用语音，请参阅[用户指南](../GUIDE.md#mandarin)。

### 3. Power

1. 克隆本仓库，将 `.env.example` 复制为 `.env`，并填写[配置项](#配置)。
2. 运行 `cargo run --release -- run`。
3. 说“hey Power”，然后说出您的请求。

要在每次登录时启动 Power，请运行 `cargo run --release -- autostart on`。该命令会在 `%LOCALAPPDATA%\power` 中安装一份副本，但它仍从项目文件夹读取 `.env`，因此请勿移动该文件夹。

## 配置

Power 从 `.env` 读取以下配置项：

| 配置项 | 用途 |
|---|---|
| `POWER_API_BASE` | OpenAI 兼容 API 的地址 |
| `POWER_API_KEY` | 该 API 的密钥；使用本机模型时可填任意值，例如 `local` |
| `POWER_MODEL` | 模型名称 |
| `POWER_VISION_MODEL` | 可选：用于读取屏幕的另一个模型 |
| `POWER_LANGUAGE` | 可选：除英语外，再启用印度尼西亚语（`id`）或普通话（`zh`） |
| `POWER_SERVER` | 可选：在本机启动模型服务器的命令 |
| `POWER_FOLLOW_UP` | 可选：回答结束后无需唤醒词的秒数；默认为 30，设为 `0` 则始终需要唤醒词 |
| `POWER_VOICE` | 可选：Pocket TTS 的其他语音，例如 `george`、`paul` 或 `charles`；默认为 `alba` |
| `POWER_MIC` | 可选：麦克风名称的一部分，例如 `AudioRelay`；默认使用 Windows 的默认麦克风 |
| `POWER_CITY` | 可选：用于查询天气的城市；默认使用您告诉过 Power 的居住城市 |
| `POWER_SEARCH_KEY` | 可选：[Tavily](https://tavily.com) 密钥，无需打开浏览器即可获取网上的答案 |
| `POWER_LOG_IGNORED` | 可选：设为 `1` 时，并非对 Power 说的话也会写入 `power.log`，以便查明其被忽略的原因 |
| `POWER_TALK_KEY` | 可选：说话时按住的按键，例如 `ctrl+space` 或 `f9`；此时说的话无需唤醒词 |

### 在本机运行语言模型

按照 `.env.example` 中的示例，将 `POWER_SERVER` 设为 `llama-server` 命令，并让 `POWER_API_BASE` 指向其端口。Power 会启动该服务器，在休眠时将其停止以释放内存，并在退出时将其关闭。读取屏幕需要该模型的 `--mmproj` 文件。此配置已使用 Qwen3.5 4B (Q4_K_M) 在 6 GB 显存的显卡上测试。

## 使用方法

以下命令假定 `target\release` 已加入 `PATH`。否则，请将 `power` 替换为 `cargo run --release --`。

| 命令 | 说明 |
|---|---|
| `power run` | 通过麦克风聆听 |
| `power run --asleep` | 隐藏启动，等待唤醒词 |
| `power stop` | 停止正在运行的助手 |
| `power setup` | 下载语音功能所缺的文件 |
| `power status` | 显示哪些组件已安装、正在运行或缺失 |
| `power settings` | 打开设置页面 |
| `power phone pair` / `off` | 显示手机配对码，或将其撤销 |
| `power autostart on` / `off` | 开启或关闭登录时启动。不带这两个词时，显示当前状态 |
| `power chat` | 以键盘输入请求 |
| `power ask <request>` | 发送一条请求 |
| `power hear <file.wav>` | 将录音当作麦克风输入（16 位 PCM） |
| `power say <text>` | 朗读一句话，用于检查语音 |

先说“hey Power”、“hello Power”或“Peter”，再说出您的请求。回答结束后的 30 秒内，您可以直接继续说，无需唤醒词。要打断回答，请说“stop”或“hey Power”。说“Go to sleep”可隐藏 Power，直到您再次唤醒它。

在设置页面中，您可以更改大小、颜色、字幕、标签语言，以及是否在登录时启动 Power。

## 手机应用

`phone/` 中的 Android 应用（Android 10 或更高版本）可将手机用作 Power 的麦克风，也可以用作扬声器。所有处理仍在电脑上进行。

1. 从最新的[发布版本](https://github.com/Ridzz05/POWER/releases)安装 APK。
2. 在电脑上，允许 Power 通过 Windows 防火墙，然后说“show the QR code”。
3. 在应用中扫描该二维码，之后便可像在电脑前一样与 Power 对话。

任何拥有该二维码的人都可以与您的电脑对话，因此请勿分享。

## 工作原理

```mermaid
flowchart TD
    mic["麦克风或手机应用"] -->|"语音"| whisper["whisper.cpp：语音转文字"]
    whisper -->|"唤醒词、按住按键或后续对话"| rules["简单命令的规则"]
    rules -->|"已识别"| tools["工具"]
    rules -->|"准确答案，例如算术"| voice["语音、字幕和全息球体"]
    rules -->|"其余请求"| model["语言模型，在本机或由服务商提供"]
    model -->|"调用工具"| tools
    tools -->|"结果"| model
    tools -->|"立即执行；有风险时先经您同意"| windows["Windows：应用、文件、屏幕、鼠标、键盘"]
    model -->|"回答"| voice
```

1. **聆听**：Power 将声音切分为语句，静音 0.6 秒后即视为一句结束。
2. **识别**：whisper.cpp 将语句转换为文字并识别其语言。如果没有唤醒词，且已超过回答后的 30 秒，Power 会忽略所听到的内容。
3. **决策**：程序内置的规则会立即执行简单命令。其余请求交给语言模型，它在回答前可以依次调用多个工具。
4. **执行**：工具通过 Windows 本身完成操作。执行有风险的操作前，Power 会先询问，并等待您回答“yes”。
5. **回答**：回答在生成的同时就开始朗读，全息球体会以字幕形式显示内容。

英文版 README 中有[所用的 Windows 组件以及本机端口](../../README.md#how-it-works)。

## 安全与隐私

打开已安装的应用、文件夹和网页无需确认。执行以下操作前，Power 会要求您回答“yes”：

- 运行命令；
- 打开桌面快捷方式、终端或可执行文件；
- 在终端中输入文字；
- 在终端、Claude 窗口或 Tern 窗口中按 Enter 键或粘贴内容；
- 在其他位置按 Enter 键（地址栏、搜索框以及您明确要求的情况除外），因为这可能会发送消息；
- 点击会发送、删除或产生支出的内容；
- 清空您的某个清单。

bypass 模式可用语音开启和关闭，开启后会跳过上述询问。每次启动时该模式均为关闭状态。

屏幕截图和记忆内容会发送给您所配置的语言模型。如果使用服务商托管的模型，这些数据会离开您的电脑。歌曲名称会发送给 YouTube，城市名称会发送给 Open-Meteo，需要联网查询的问题会发送给 Google；如果设置了密钥，则发送给 Tavily。需要换算的货币会发送给 Frankfurter，新闻标题取自 Antara 或 BBC News。语音在本机识别；但如果您设置了 `POWER_STT=groq`，麦克风收到的声音会发送给 Groq。

| 文件 | 内容 |
|---|---|
| `memory.md` | 关于您的长期信息，每行一条，最多 2500 个字符。可以自由编辑或删除。上一个版本保存在 `memory.md.bak`。 |
| `conversations/<date>.md` | 每天的对话和操作记录 |
| `lists.md` | 您的清单和笔记，可以自由编辑 |
| `reminders.json` | 尚未到时间的提醒和计时器 |
| `power.log` | 对话和操作记录，附带耗时和错误信息。超过 1 MB 时，仅保留较新的一半 |

这些文件都是项目文件夹中的纯文本，与 `.env` 一样不会纳入 Git。并非对 Power 说的话不会写入这些文件。如果您设置了 `POWER_LOG_IGNORED`，则属例外。

## 故障排除

| 问题 | 解决方法 |
|---|---|
| Power 无法启动，或缺少某些组件 | 运行 `power status`：标有 `!` 的行会说明需要修复的内容 |
| Power 听错简短的命令 | 使用[安装](#安装)一节中较大的 Whisper 模型，并检查 `POWER_MIC` |
| 显存不足，或回答变慢 | 删除 `ggml-large-v3-q5_0.bin`，使 Power 改用较小的模型 |
| Power 没有打开任何内容，或打开了错误的内容 | 在 `power.log` 中查看它听到了什么、执行了什么 |
| 手机无法连接 | 允许 Power 通过 Windows 防火墙（如果您的网络是公用网络，也需为其放行），并确认两台设备在同一网络中 |
| 重新编译后，Power 的行为仍与旧版相同 | 依次运行 `power stop` 和 `power autostart on`，以更新已安装的副本 |

如果问题仍未解决，请提交 [issue](https://github.com/Ridzz05/POWER/issues)，并附上操作步骤和 `power.log` 中的相关内容。提交前请先删除个人信息。

## 开发与贡献

请参阅英文版 README 中的 [Development](../../README.md#development) 和 [Contributing](../../README.md#contributing)。欢迎对本译文提出更正。

## 团队

M. Rizki Algipari, Muhammad Ilham Fajri, Yonathan Rinfi

## 许可证

[附加 Commons Clause 的 Apache License 2.0](../../LICENSE)：无论在家中还是工作中，您都可以使用、研究、修改和分享本软件，但不得出售本软件，也不得出售其价值主要来源于本软件的服务。无论以何种名称分发，每份副本都必须附带 [NOTICE](../../NOTICE) 和许可证。本软件属于“源代码可用”（source-available），并非 OSI 定义的开源软件。

以上摘要仅供参考，具有约束力的是 `LICENSE` 中的英文文本。whisper.cpp、llama.cpp、sherpa-onnx、各模型、语音和 Rust 库均有各自的许可证。
