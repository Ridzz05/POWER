# Power

[English](../../README.md) | [Bahasa Indonesia](README.id.md) | [Deutsch](README.de.md) | [Español](README.es.md) | [Français](README.fr.md) | [Português (Brasil)](README.pt-BR.md) | [Русский](README.ru.md) | [العربية](README.ar.md) | [हिन्दी](README.hi.md) | [简体中文](README.zh-CN.md) | **日本語** | [한국어](README.ko.md)

> この文書は翻訳です。内容に相違がある場合は、[英語版 README](../../README.md) が優先されます。

Power は、Rust で書かれた Windows 11 用の音声アシスタントです。「hey Power」と呼びかけると、アプリ、フォルダー、ファイルを開く、ウェブを検索する、画面を読み取る、クリックする、文字を入力する、コマンドを実行する、リマインダーを設定するといった操作を行います。回答は音声で返され、デスクトップにはホログラム風の球体が表示されます。

音声認識と音声合成はお使いの PC 上で動作します。言語モデルも同じ PC で動かせるほか、OpenAI 互換 API を提供する任意のプロバイダーを利用できます。

**対応する音声言語:** 英語。オプションでインドネシア語または標準中国語を追加できます。その他の言語による音声コマンドには対応していません。

## 目次

- [できること](#できること)
- [必要な環境](#必要な環境)
- [インストール](#インストール)
- [設定](#設定)
- [使い方](#使い方)
- [スマートフォンアプリ](#スマートフォンアプリ)
- [仕組み](#仕組み)
- [安全性とプライバシー](#安全性とプライバシー)
- [トラブルシューティング](#トラブルシューティング)
- [開発と貢献](#開発と貢献)
- [チーム](#チーム)
- [ライセンス](#ライセンス)

## できること

| 分野 | 話しかける例 |
|---|---|
| アプリ、フォルダー、ファイル | "Open Microsoft Word", "open the projects folder", "open the file budget 2026" |
| ブラウザーと画面 | "Search for train tickets", "click Sign in", "close the YouTube tab" |
| ウィンドウ、音量、明るさ | "Switch to Chrome", "set the volume to 50%", "dim the screen" |
| 音楽、天気、質問 | "Play the song Bohemian Rhapsody", "will it rain tomorrow?" |
| すぐに返る答え | "What is 15% of 240?", "how many rupiah is 100 dollars?", "what time is it in Tokyo?" |
| リマインダー、リスト、メモ | "Remind me at 7 pm to call the bank", "add milk to the shopping list", "what's on my agenda today?" |
| Power 自体の操作 | "Change color to blue", "open your settings", "go to sleep" |

各機能の詳細は[ユーザーガイド](../GUIDE.md)(英語)をご覧ください。

## 必要な環境

- Windows 11。
- Power のビルドに使用する [Rust](https://www.rust-lang.org/tools/install) 1.95 以降。
- whisper.cpp の CUDA 版を動かすための NVIDIA 製 GPU。音声認識とローカルの言語モデルで 6 GB の GPU を共有する構成で動作を確認しています。
- ツール呼び出しと画像に対応した言語モデル。この PC で動かすことも、プロバイダーのものを使うこともできます。画面の読み取りには別のモデルを指定できます。

## インストール

手早い方法: セクション 3 の手順 1 を済ませてから、`cargo run --release -- setup` を実行します。確認のうえで、セクション 1 と 2 で説明しているファイルをダウンロードして検証します。

### 1. 音声認識

1. whisper.cpp のリリース [`b5907`](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907) から `whisper-bin-win-cuda-12.4.0-x64.zip` をダウンロードし、`%LOCALAPPDATA%\power-whisper\bin` に展開します。
2. 次の [Whisper モデル](https://huggingface.co/ggerganov/whisper.cpp/tree/main)のいずれかを `%LOCALAPPDATA%\power-whisper\models` に置きます。両方ある場合は、大きい方が使用されます。

   | モデル | GPU メモリ | 正しく認識したコマンド: インドネシア語 | 正しく認識したコマンド: 英語 |
   |---|---:|---:|---:|
   | `ggml-large-v3-turbo-q5_0.bin` | 0.9 GB | 89 / 108 | 56 / 60 |
   | `ggml-large-v3-q5_0.bin` | 1.7 GB | 96 / 108 | 59 / 60 |

   テストには、合成音声が話す短いコマンドに反響とノイズを加えたものを使用しました。
3. 任意: [`smart-turn-v3.2-cpu.onnx`](https://huggingface.co/pipecat-ai/smart-turn-v3) (8 MB、BSD 2-clause) を同じ `models` フォルダーに置きます。文が終わったかどうかを Power が声から判断し、考えるために間を置いたときは待つようになります。

### 2. 音声

Power は、次の順で最初に見つかった音声を使用します。

1. Supertonic 3。三つのうち、インドネシア語用に設定されている唯一の音声です。`sherpa-onnx-supertonic-3-tts-int8-2026-05-11` (sherpa-onnx のリリース [`tts-models`](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models)) を `%LOCALAPPDATA%\power-voice` に展開します。
2. [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (`alba`)。Windows 版のリリース (v4.0.1) を `%LOCALAPPDATA%\power-voice\pocket` 内のフォルダーに展開します。初回起動時に Hugging Face からモデルがダウンロードされます。
3. Windows 標準の音声。設定は不要です。

`POWER_VOICE` を設定すると、英語には指定した Pocket TTS の音声が使われ、Supertonic はインドネシア語のみを担当します。標準中国語には専用の音声があります。[ユーザーガイド](../GUIDE.md#mandarin)をご覧ください。

### 3. Power

1. このリポジトリをクローンし、`.env.example` を `.env` にコピーして[設定](#設定)を記入します。
2. `cargo run --release -- run` を実行します。
3. 「hey Power」に続けて、依頼内容を話します。

ログオンのたびに Power を起動するには、`cargo run --release -- autostart on` を実行します。`%LOCALAPPDATA%\power` にコピーがインストールされますが、`.env` は引き続きプロジェクトのフォルダーから読み込まれるため、このフォルダーは移動しないでください。

## 設定

Power は `.env` から次の設定を読み込みます。

| 設定項目 | 用途 |
|---|---|
| `POWER_API_BASE` | OpenAI 互換 API のアドレス |
| `POWER_API_KEY` | その API のキー。この PC 上のモデルの場合は、`local` など任意の値 |
| `POWER_MODEL` | モデル名 |
| `POWER_VISION_MODEL` | 任意: 画面の読み取りに使う別のモデル |
| `POWER_LANGUAGE` | 任意: 英語に加えて使う言語。インドネシア語は `id`、標準中国語は `zh` |
| `POWER_SERVER` | 任意: この PC でモデルサーバーを起動するコマンド |
| `POWER_FOLLOW_UP` | 任意: 回答後にウェイクワードなしで話せる秒数。既定値は 30、`0` にすると常に必要 |
| `POWER_VOICE` | 任意: `george`、`paul`、`charles` など、Pocket TTS の別の音声。未設定の場合は `alba` |
| `POWER_MIC` | 任意: `AudioRelay` など、マイク名の一部。未設定の場合は Windows の既定のマイク |
| `POWER_CITY` | 任意: 天気を調べる都市。未設定の場合は、お住まいの場所として Power に伝えた都市 |
| `POWER_SEARCH_KEY` | 任意: [Tavily](https://tavily.com) のキー。ブラウザーを開かずにウェブから回答を得られます |
| `POWER_LOG_IGNORED` | 任意: `1` にすると、Power に向けたものではない発話も `power.log` に書き込み、無視された理由を調べられます |
| `POWER_TALK_KEY` | 任意: 話している間押し続けるキー（`ctrl+space` や `f9` など）。その間の発話にはウェイクフレーズが不要です |

### 言語モデルをローカルで動かす

`.env.example` の例に従って `POWER_SERVER` に `llama-server` のコマンドを設定し、`POWER_API_BASE` にそのポートを指定します。Power はサーバーを起動し、スリープ中はメモリを空けるために停止し、終了時にも停止します。画面の読み取りには、モデルの `--mmproj` ファイルが必要です。この構成は、6 GB の GPU 上の Qwen3.5 4B (Q4_K_M) で動作を確認しています。

## 使い方

以下のコマンドは、`target\release` が `PATH` に含まれていることを前提としています。含まれていない場合は、`power` を `cargo run --release --` に置き換えてください。

| コマンド | 説明 |
|---|---|
| `power run` | マイクで聞き取りを開始する |
| `power run --asleep` | 非表示で起動し、ウェイクワードを待つ |
| `power stop` | 実行中のアシスタントを停止する |
| `power setup` | 音声に必要で、まだないファイルをダウンロードする |
| `power status` | インストール済み、実行中、不足しているものを表示する |
| `power settings` | 設定ページを開く |
| `power phone pair` / `off` | スマートフォンのペアリングコードを表示する、または無効にする |
| `power autostart on` / `off` | ログオン時の起動を有効または無効にする。どちらも付けない場合は現在の状態を表示する |
| `power chat` | 依頼を文字で入力する |
| `power ask <request>` | 単一の依頼を送信する |
| `power hear <file.wav>` | 録音をマイク入力として扱う (16 ビット PCM) |
| `power say <text>` | 文を読み上げて音声を確認する |

「hey Power」、「hello Power」、または「Peter」に続けて依頼内容を話します。回答後の 30 秒間は、ウェイクワードなしで続けて話せます。回答を途中で止めるには、「stop」または「hey Power」と言います。「Go to sleep」と言うと、次に呼びかけるまで Power は非表示になります。

設定ページでは、大きさ、色、字幕、ラベルの言語、ログオン時に起動するかどうかを変更できます。

## スマートフォンアプリ

`phone/` にある Android アプリ (Android 10 以降) を使うと、スマートフォンを Power のマイクとして、必要に応じてスピーカーとしても利用できます。処理はすべて PC 上で行われます。

1. 最新の[リリース](https://github.com/Ridzz05/POWER/releases)から APK をインストールします。
2. PC で Power を Windows ファイアウォールで許可し、「show the QR code」と言います。
3. アプリでコードを読み取り、PC の前にいるときと同じように Power に話しかけます。

このコードを持つ人は誰でもお使いの PC に話しかけられます。共有しないでください。

## 仕組み

```mermaid
flowchart TD
    mic["マイクまたはスマホアプリ"] -->|"音声"| whisper["whisper.cpp：音声を文字に変換"]
    whisper -->|"ウェイクワード、キーの長押し、または続けての発話"| rules["簡単なコマンドのルール"]
    rules -->|"認識済み"| tools["ツール"]
    rules -->|"計算などの正確な答え"| voice["音声、字幕、ホログラム"]
    rules -->|"それ以外"| model["言語モデル（この PC またはプロバイダー）"]
    model -->|"ツール呼び出し"| tools
    tools -->|"結果"| model
    tools -->|"すぐに実行、リスクがあれば同意の後"| windows["Windows：アプリ、ファイル、画面、マウス、キーボード"]
    model -->|"回答"| voice
```

1. **聞き取り。** Power は音声を発話ごとに区切り、0.6 秒の無音で発話の終わりと判断します。
2. **認識。** whisper.cpp が発話を文字に変換し、言語を判別します。ウェイクワードがなく、回答後の 30 秒も過ぎている場合、Power は聞き取った内容を無視します。
3. **判断。** 簡単なコマンドは、プログラム内のルールによってすぐに実行されます。それ以外は言語モデルに渡され、モデルは回答する前に複数のツールを順に呼び出すことがあります。
4. **実行。** ツールは Windows の機能を通じて動作します。リスクのある操作の前には Power が確認し、「yes」という返事を待ちます。
5. **回答。** 回答は生成と並行して読み上げられ、ホログラムに字幕として表示されます。

[使用する Windows コンポーネントとローカルポート](../../README.md#how-it-works)については、英語版 README をご覧ください。

## 安全性とプライバシー

インストール済みのアプリ、フォルダー、ウェブページは確認なしで開きます。次の操作の前には、Power が「yes」という返事を求めます。

- コマンドの実行
- デスクトップのショートカット、ターミナル、または実行可能ファイルを開くこと
- ターミナルへの入力
- ターミナル、または Claude や Tern のウィンドウで Enter キーを押すことや貼り付けること
- その他の場所で Enter キーを押すこと (メッセージが送信される可能性があるため。アドレスバーと検索ボックス、および利用者が依頼した場合を除く)
- 送信、削除、または支払いにつながる項目のクリック
- リストを空にすること

bypass モードは音声で切り替えられ、有効にするとこれらの確認を省略します。起動時には常に無効です。

スクリーンショットとメモリの内容は、設定した言語モデルに送信されます。プロバイダーのモデルを使う場合、これらのデータは PC の外に出ます。曲名は YouTube に、都市名は Open-Meteo に、ウェブで調べる質問は Google に送信されます。キーを設定している場合、質問は Tavily に送信されます。換算する通貨は Frankfurter に送信され、ニュースの見出しは Antara または BBC News から取得されます。音声はこの PC 上で認識されます。ただし `POWER_STT=groq` を設定すると、マイクが拾った音声は Groq に送信されます。

| ファイル | 内容 |
|---|---|
| `memory.md` | 利用者に関する長期的な情報。各行に一件ずつ、最大 2500 文字。自由に編集、削除できます。以前の版は `memory.md.bak` です。 |
| `conversations/<date>.md` | 日ごとの会話と操作の記録 |
| `lists.md` | リストとメモ。自由に編集できます |
| `reminders.json` | これから通知されるリマインダーとタイマー |
| `power.log` | 会話と操作の記録。所要時間とエラーを含みます。1 MB を超えると、新しい方の半分だけが残ります |

これらはプロジェクトのフォルダーにあるプレーンテキストで、`.env` と同様に Git の対象外です。Power に向けたものではない発話は書き込まれません。例外は、`POWER_LOG_IGNORED` を設定した場合です。

## トラブルシューティング

| 問題 | 対処方法 |
|---|---|
| Power が起動しない、または不足しているものがある | `power status` を実行します。`!` の付いた行に修正すべき点が示されます |
| 短いコマンドを聞き間違える | [インストール](#インストール)に記載の大きい方の Whisper モデルを使い、`POWER_MIC` を確認します |
| GPU メモリが不足する、または回答が遅くなる | `ggml-large-v3-q5_0.bin` を削除し、小さい方のモデルを使うようにします |
| 何も開かない、または違うものが開く | 聞き取った内容と実行した操作を `power.log` で確認します |
| スマートフォンが接続できない | Windows ファイアウォールで Power を許可し (パブリックネットワークの場合はそれも含めて)、両方が同じネットワークにあることを確認します |
| 再ビルドしても以前と同じ動作をする | `power stop`、`power autostart on` の順に実行し、インストール済みのコピーを更新します |

それでも解決しない場合は、手順と `power.log` の該当行を添えて [issue](https://github.com/Ridzz05/POWER/issues) を作成してください。個人情報は事前に削除してください。

## 開発と貢献

英語版 README の [Development](../../README.md#development) と [Contributing](../../README.md#contributing) をご覧ください。この翻訳の修正も歓迎します。

## チーム

M. Rizki Algipari, Muhammad Ilham Fajri, Yonathan Rinfi

## ライセンス

[Commons Clause 付き Apache License 2.0](../../LICENSE)。家庭でも職場でも、使用、調査、変更、共有ができます。ただし、本ソフトウェア自体や、その価値が主に本ソフトウェアに由来するサービスを販売することはできません。名称にかかわらず、すべてのコピーに [NOTICE](../../NOTICE) とライセンスを添付してください。ソースコードは公開されていますが (source-available)、OSI の定義するオープンソースではありません。

この要約は参考情報であり、法的拘束力を持つのは `LICENSE` の英語の本文です。whisper.cpp、llama.cpp、sherpa-onnx、各モデル、音声、Rust ライブラリには、それぞれ独自のライセンスがあります。
