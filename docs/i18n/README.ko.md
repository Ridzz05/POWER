# Power

[English](../../README.md) | [Bahasa Indonesia](README.id.md) | [Deutsch](README.de.md) | [Español](README.es.md) | [Français](README.fr.md) | [Português (Brasil)](README.pt-BR.md) | [Русский](README.ru.md) | [العربية](README.ar.md) | [हिन्दी](README.hi.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | **한국어**

> 이 문서는 번역본입니다. 내용이 서로 다를 경우 [영어 README](../../README.md)가 우선합니다.

Power는 Rust로 작성된 Windows 11용 음성 비서입니다. "hey Power"라고 부르면 앱, 폴더, 파일을 열고, 웹을 검색하고, 화면을 읽고, 클릭하고, 글자를 입력하고, 명령을 실행하고, 미리 알림을 설정합니다. 답변은 음성으로 들려주며, 바탕 화면에 홀로그램 구체를 표시합니다.

음성 인식과 음성 합성은 사용자의 PC에서 실행됩니다. 언어 모델도 같은 PC에서 실행할 수 있고, OpenAI 호환 API를 제공하는 서비스라면 무엇이든 사용할 수 있습니다.

**지원하는 음성 언어:** 영어를 기본으로 하며, 인도네시아어 또는 표준 중국어를 추가로 선택할 수 있습니다. 그 밖의 언어로 된 음성 명령은 지원하지 않습니다.

## 목차

- [주요 기능](#주요-기능)
- [요구 사항](#요구-사항)
- [설치](#설치)
- [설정](#설정)
- [사용 방법](#사용-방법)
- [휴대전화 앱](#휴대전화-앱)
- [작동 방식](#작동-방식)
- [안전과 개인 정보 보호](#안전과-개인-정보-보호)
- [문제 해결](#문제-해결)
- [개발 및 기여](#개발-및-기여)
- [팀](#팀)
- [라이선스](#라이선스)

## 주요 기능

| 분야 | 말하기 예시 |
|---|---|
| 앱, 폴더, 파일 | "Open Microsoft Word", "open the projects folder", "open the file budget 2026" |
| 브라우저와 화면 | "Search for train tickets", "click Sign in", "close the YouTube tab" |
| 창, 음량, 밝기 | "Switch to Chrome", "set the volume to 50%", "dim the screen" |
| 음악, 날씨, 질문 | "Play the song Bohemian Rhapsody", "will it rain tomorrow?" |
| 빠른 답변 | "What is 15% of 240?", "how many rupiah is 100 dollars?", "what time is it in Tokyo?" |
| 미리 알림, 목록, 메모 | "Remind me at 7 pm to call the bank", "add milk to the shopping list", "what's on my agenda today?" |
| Power 자체 | "Change color to blue", "open your settings", "go to sleep" |

각 기능에 대한 자세한 설명은 [사용자 가이드](../GUIDE.md)(영어)에 있습니다.

## 요구 사항

- Windows 11.
- Power를 빌드하기 위한 [Rust](https://www.rust-lang.org/tools/install) 1.95 이상.
- whisper.cpp의 CUDA 빌드를 실행할 NVIDIA GPU. Power는 음성 인식과 로컬 언어 모델이 6 GB GPU를 함께 사용하는 환경에서 테스트했습니다.
- 도구 호출과 이미지를 지원하는 언어 모델. 이 PC에서 실행하거나 서비스 제공업체의 모델을 사용할 수 있습니다. 화면 읽기에는 별도의 모델을 지정할 수 있습니다.

## 설치

빠른 방법: 섹션 3의 1단계를 마친 다음 `cargo run --release -- setup`을 실행하세요. 먼저 동의를 구한 뒤 섹션 1과 2에서 설명하는 파일을 다운로드하고 검증합니다.

### 1. 음성 인식

1. whisper.cpp 릴리스 [`b5907`](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907)에서 `whisper-bin-win-cuda-12.4.0-x64.zip`을 내려받아 `%LOCALAPPDATA%\power-whisper\bin`에 압축을 풉니다.
2. 다음 [Whisper 모델](https://huggingface.co/ggerganov/whisper.cpp/tree/main) 중 하나를 `%LOCALAPPDATA%\power-whisper\models`에 넣습니다. 둘 다 있으면 Power는 더 큰 모델을 사용합니다.

   | 모델 | GPU 메모리 | 올바르게 인식한 명령: 인도네시아어 | 올바르게 인식한 명령: 영어 |
   |---|---:|---:|---:|
   | `ggml-large-v3-turbo-q5_0.bin` | 0.9 GB | 89 / 108 | 56 / 60 |
   | `ggml-large-v3-q5_0.bin` | 1.7 GB | 96 / 108 | 59 / 60 |

   테스트에는 합성 음성으로 말한 짧은 명령에 울림과 잡음을 더해 사용했습니다.
3. 선택 사항: [`smart-turn-v3.2-cpu.onnx`](https://huggingface.co/pipecat-ai/smart-turn-v3)(8 MB, BSD 2-clause)를 같은 `models` 폴더에 넣습니다. 그러면 Power가 문장이 끝났는지 판단하고, 생각하느라 잠시 멈추면 기다립니다.

### 2. 음성

Power는 다음 순서에서 가장 먼저 찾은 음성을 사용합니다.

1. Supertonic 3. 세 가지 중 유일하게 인도네시아어용으로 설정된 음성입니다. `sherpa-onnx-supertonic-3-tts-int8-2026-05-11`(sherpa-onnx 릴리스 [`tts-models`](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models))을 `%LOCALAPPDATA%\power-voice`에 압축을 풉니다.
2. [Pocket TTS](https://github.com/kyutai-labs/pocket-tts)(`alba`). Windows용 릴리스(v4.0.1)를 `%LOCALAPPDATA%\power-voice\pocket` 아래의 폴더에 압축을 풉니다. 처음 실행할 때 Hugging Face에서 모델을 내려받습니다.
3. Windows 기본 음성. 설정이 필요 없습니다.

`POWER_VOICE`를 설정하면 영어는 지정한 Pocket TTS 음성을 사용하고 Supertonic은 인도네시아어만 말합니다. 표준 중국어에는 전용 음성이 있습니다. [사용자 가이드](../GUIDE.md#mandarin)를 참고하십시오.

### 3. Power

1. 이 저장소를 복제하고 `.env.example`을 `.env`로 복사한 다음 [설정](#설정)을 입력합니다.
2. `cargo run --release -- run`을 실행합니다.
3. "hey Power"라고 부른 뒤 요청을 말합니다.

로그온할 때마다 Power를 시작하려면 `cargo run --release -- autostart on`을 실행하십시오. `%LOCALAPPDATA%\power`에 사본이 설치되지만 `.env`는 계속 프로젝트 폴더에서 읽으므로 해당 폴더를 옮기지 마십시오.

## 설정

Power는 `.env`에서 다음 설정을 읽습니다.

| 설정 항목 | 용도 |
|---|---|
| `POWER_API_BASE` | OpenAI 호환 API의 주소 |
| `POWER_API_KEY` | 해당 API의 키. 이 PC의 모델을 사용할 때는 `local` 등 임의의 값 |
| `POWER_MODEL` | 모델 이름 |
| `POWER_VISION_MODEL` | 선택 사항: 화면 읽기에 사용할 다른 모델 |
| `POWER_LANGUAGE` | 선택 사항: 영어 외에 추가할 언어. 인도네시아어는 `id`, 표준 중국어는 `zh` |
| `POWER_SERVER` | 선택 사항: 이 PC에서 모델 서버를 시작하는 명령 |
| `POWER_FOLLOW_UP` | 선택 사항: 답변 후 호출어 없이 말할 수 있는 시간(초). 기본값은 30이며, `0`이면 항상 호출어가 필요합니다 |
| `POWER_VOICE` | 선택 사항: `george`, `paul`, `charles` 등 다른 Pocket TTS 음성. 지정하지 않으면 `alba` |
| `POWER_MIC` | 선택 사항: `AudioRelay` 등 마이크 이름의 일부. 지정하지 않으면 Windows 기본 마이크 |
| `POWER_CITY` | 선택 사항: 날씨를 확인할 도시. 지정하지 않으면 Power에게 거주지로 알려 준 도시 |
| `POWER_SEARCH_KEY` | 선택 사항: [Tavily](https://tavily.com) 키. 브라우저를 열지 않고 웹에서 답을 가져옵니다 |
| `POWER_LOG_IGNORED` | 선택 사항: `1`로 설정하면 Power에게 한 말이 아닌 대화도 `power.log`에 기록하여 무시된 이유를 확인할 수 있습니다 |
| `POWER_TALK_KEY` | 선택 사항: 말하는 동안 누르고 있을 키(예: `ctrl+space`, `f9`). 이때 하는 말에는 호출어가 필요 없습니다 |

### 언어 모델을 로컬에서 실행하기

`.env.example`에 나온 것처럼 `POWER_SERVER`에 `llama-server` 명령을 지정하고 `POWER_API_BASE`가 그 포트를 가리키게 하십시오. Power는 서버를 시작하고, 절전 상태에서는 메모리를 비우기 위해 중지하며, 종료할 때 함께 종료합니다. 화면을 읽으려면 모델의 `--mmproj` 파일이 필요합니다. 이 구성은 6 GB GPU에서 Qwen3.5 4B(Q4_K_M)로 테스트했습니다.

## 사용 방법

아래 명령은 `target\release`가 `PATH`에 있다고 가정합니다. 그렇지 않으면 `power`를 `cargo run --release --`로 바꾸십시오.

| 명령 | 설명 |
|---|---|
| `power run` | 마이크로 듣기 시작 |
| `power run --asleep` | 숨겨진 상태로 시작하여 호출어 대기 |
| `power stop` | 실행 중인 비서 중지 |
| `power setup` | 음성 기능에 필요하지만 아직 없는 파일 다운로드 |
| `power status` | 설치된 항목, 실행 중인 항목, 누락된 항목 표시 |
| `power settings` | 설정 페이지 열기 |
| `power phone pair` / `off` | 휴대전화 연결 코드 표시 또는 취소 |
| `power autostart on` / `off` | 로그온 시 시작을 켜거나 끄기. 두 단어 없이 실행하면 현재 상태 표시 |
| `power chat` | 요청을 글자로 입력 |
| `power ask <request>` | 요청 하나를 전송 |
| `power hear <file.wav>` | 녹음 파일을 마이크 입력으로 처리(16비트 PCM) |
| `power say <text>` | 음성을 확인하기 위해 문장 말하기 |

"hey Power", "hello Power" 또는 "Peter"라고 부른 뒤 요청을 말합니다. 답변 후 30초 동안은 호출어 없이 이어서 말할 수 있습니다. 답변을 중단하려면 "stop" 또는 "hey Power"라고 말하십시오. "Go to sleep"이라고 하면 다시 부를 때까지 Power가 숨겨집니다.

설정 페이지에서는 크기, 색상, 자막, 라벨 언어, 로그온 시 시작 여부를 변경할 수 있습니다.

## 휴대전화 앱

`phone/`에 있는 Android 앱(Android 10 이상)을 사용하면 휴대전화를 Power의 마이크로, 원한다면 스피커로도 쓸 수 있습니다. 모든 처리는 계속 PC에서 이루어집니다.

1. 최신 [릴리스](https://github.com/Ridzz05/POWER/releases)에서 APK를 설치합니다.
2. PC의 Windows 방화벽에서 Power를 허용하고 "show the QR code"라고 말합니다.
3. 앱에서 코드를 스캔한 다음 PC 앞에 있을 때처럼 Power에게 말합니다.

코드를 가진 사람은 누구나 사용자의 PC에 말할 수 있으므로 공유하지 마십시오.

## 작동 방식

```mermaid
flowchart TD
    mic["마이크 또는 휴대폰 앱"] -->|"음성"| whisper["whisper.cpp: 음성을 텍스트로"]
    whisper -->|"호출어, 누르고 있는 키 또는 이어지는 말"| rules["간단한 명령용 규칙"]
    rules -->|"인식됨"| tools["도구"]
    rules -->|"계산 같은 정확한 답"| voice["음성, 자막, 홀로그램"]
    rules -->|"그 외"| model["언어 모델, 이 PC 또는 제공업체"]
    model -->|"도구 호출"| tools
    tools -->|"결과"| model
    tools -->|"즉시, 위험하면 동의한 뒤"| windows["Windows: 앱, 파일, 화면, 마우스, 키보드"]
    model -->|"답변"| voice
```

1. **듣기.** Power는 소리를 발화 단위로 나누고, 0.6초 동안 조용하면 발화가 끝난 것으로 봅니다.
2. **인식.** whisper.cpp가 발화를 텍스트로 변환하고 언어를 식별합니다. 호출어가 없고 답변 후 30초도 지났다면 Power는 들은 내용을 무시합니다.
3. **판단.** 간단한 명령은 프로그램에 내장된 규칙이 즉시 실행합니다. 나머지는 언어 모델로 전달되며, 모델은 답변하기 전에 여러 도구를 차례로 호출할 수 있습니다.
4. **실행.** 도구는 Windows 자체 기능을 통해 작동합니다. 위험할 수 있는 작업을 하기 전에 Power는 질문하고 "yes"라는 대답을 기다립니다.
5. **답변.** 답변은 생성되는 동안 바로 음성으로 재생되며, 홀로그램이 자막으로 표시합니다.

[사용하는 Windows 구성 요소와 로컬 포트](../../README.md#how-it-works)는 영어 README에 있습니다.

## 안전과 개인 정보 보호

설치된 앱, 폴더, 웹 페이지는 확인 없이 열립니다. 다음 작업을 하기 전에는 Power가 "yes"라는 대답을 요청합니다.

- 명령 실행
- 바탕 화면 바로 가기, 터미널 또는 실행 가능한 파일 열기
- 터미널에 입력하기
- 터미널이나 Claude 또는 Tern 창에서 Enter 키를 누르거나 붙여넣기
- 그 밖의 위치에서 Enter 키 누르기(메시지가 전송될 수 있으므로). 단, 주소 표시줄과 검색창, 사용자가 직접 요청한 경우는 제외
- 전송, 삭제 또는 지출로 이어지는 항목 클릭하기
- 목록 비우기

bypass 모드는 음성으로 켜고 끌 수 있으며, 켜면 이러한 질문을 건너뜁니다. 시작할 때는 항상 꺼져 있습니다.

스크린샷과 메모리 내용은 사용자가 설정한 언어 모델로 전송됩니다. 외부 서비스의 모델을 사용하면 이 데이터가 PC 밖으로 나갑니다. 노래 제목은 YouTube로, 도시 이름은 Open-Meteo로, 웹에서 찾을 질문은 Google로 전송되며, 키가 설정되어 있으면 Tavily로 전송됩니다. 환산할 통화는 Frankfurter로 전송되며, 뉴스 제목은 Antara 또는 BBC News에서 가져옵니다. 음성은 이 PC에서 인식됩니다. 단, `POWER_STT=groq`를 설정하면 마이크에 들어온 소리가 Groq로 전송됩니다.

| 파일 | 내용 |
|---|---|
| `memory.md` | 사용자에 관한 장기적인 정보. 한 줄에 하나씩, 최대 2500자. 자유롭게 수정하거나 삭제할 수 있습니다. 이전 버전은 `memory.md.bak`입니다. |
| `conversations/<date>.md` | 날짜별 대화와 작업 기록 |
| `lists.md` | 사용자의 목록과 메모. 자유롭게 수정할 수 있습니다 |
| `reminders.json` | 아직 시간이 되지 않은 미리 알림과 타이머 |
| `power.log` | 대화와 작업 기록, 소요 시간 및 오류. 1 MB를 넘으면 최신 절반만 유지됩니다 |

이 파일들은 프로젝트 폴더에 있는 일반 텍스트이며, `.env`와 마찬가지로 Git에서 제외됩니다. Power에게 한 말이 아닌 대화는 이 파일에 기록되지 않습니다. `POWER_LOG_IGNORED`를 설정한 경우는 예외입니다.

## 문제 해결

| 문제 | 해결 방법 |
|---|---|
| Power가 시작되지 않거나 누락된 항목이 있음 | `power status`를 실행하십시오. `!` 표시가 있는 줄에서 고쳐야 할 내용을 알 수 있습니다 |
| Power가 짧은 명령을 잘못 알아들음 | [설치](#설치) 항목의 더 큰 Whisper 모델을 사용하고 `POWER_MIC`를 확인하십시오 |
| GPU 메모리가 부족하거나 답변이 느려짐 | `ggml-large-v3-q5_0.bin`을 삭제하여 Power가 더 작은 모델을 사용하게 하십시오 |
| Power가 아무것도 열지 않거나 엉뚱한 것을 엶 | `power.log`에서 Power가 무엇을 듣고 무엇을 했는지 확인하십시오 |
| 휴대전화가 연결되지 않음 | Windows 방화벽에서 Power를 허용하고(공용 네트워크를 사용한다면 공용 네트워크도 포함), 두 기기가 같은 네트워크에 있는지 확인하십시오 |
| 다시 빌드한 Power가 이전과 똑같이 동작함 | `power stop`을 실행한 다음 `power autostart on`을 실행하여 설치된 사본을 업데이트하십시오 |

그래도 해결되지 않으면 재현 단계와 `power.log`의 관련 줄을 적어 [이슈](https://github.com/Ridzz05/POWER/issues)를 등록하십시오. 개인 정보는 먼저 삭제하십시오.

## 개발 및 기여

영어 README의 [Development](../../README.md#development) 및 [Contributing](../../README.md#contributing) 항목을 참고하십시오. 이 번역에 대한 수정 제안을 환영합니다.

## 팀

M. Rizki Algipari, Muhammad Ilham Fajri, Yonathan Rinfi

## 라이선스

[Commons Clause가 추가된 Apache License 2.0](../../LICENSE): 가정과 직장에서 자유롭게 사용하고, 연구하고, 수정하고, 공유할 수 있습니다. 다만 이 소프트웨어 자체나, 그 가치가 주로 이 소프트웨어에서 나오는 서비스를 판매할 수는 없습니다. 어떤 이름으로 배포하든 모든 사본에 [NOTICE](../../NOTICE)와 라이선스를 포함하십시오. 소스 코드는 공개되어 있으나(source-available), OSI가 정의하는 오픈 소스는 아닙니다.

이 요약은 참고용이며, 법적 효력은 `LICENSE`의 영어 원문에 있습니다. whisper.cpp, llama.cpp, sherpa-onnx, 모델, 음성, Rust 라이브러리에는 각각 별도의 라이선스가 적용됩니다.
