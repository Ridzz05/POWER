# Power

[English](../../README.md) | [Bahasa Indonesia](README.id.md) | **Deutsch** | [Español](README.es.md) | [Français](README.fr.md) | [Português (Brasil)](README.pt-BR.md) | [Русский](README.ru.md) | [العربية](README.ar.md) | [हिन्दी](README.hi.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md)

> Dies ist eine Übersetzung. Bei Abweichungen gilt die [englische README](../../README.md).

Power ist ein in Rust geschriebener Sprachassistent für Windows 11. Sagen Sie „hey Power“, und er öffnet Apps, Ordner und Dateien, sucht im Web, liest den Bildschirm, klickt, tippt, führt Befehle aus und richtet Erinnerungen ein. Er antwortet mit gesprochener Stimme und zeigt dabei eine holografische Kugel auf dem Desktop.

Spracherkennung und Sprachausgabe laufen auf Ihrem PC. Auch das Sprachmodell kann dort laufen; alternativ nutzen Sie einen beliebigen Anbieter mit OpenAI-kompatibler API.

**Gesprochene Sprachen:** Englisch, wahlweise zusätzlich Indonesisch oder Mandarin. Sprachbefehle in anderen Sprachen werden nicht unterstützt.

## Inhalt

- [Funktionen](#funktionen)
- [Voraussetzungen](#voraussetzungen)
- [Installation](#installation)
- [Konfiguration](#konfiguration)
- [Verwendung](#verwendung)
- [Smartphone-App](#smartphone-app)
- [Funktionsweise](#funktionsweise)
- [Sicherheit und Datenschutz](#sicherheit-und-datenschutz)
- [Fehlerbehebung](#fehlerbehebung)
- [Entwicklung und Mitarbeit](#entwicklung-und-mitarbeit)
- [Team](#team)
- [Lizenz](#lizenz)

## Funktionen

| Bereich | Beispiele |
|---|---|
| Apps, Ordner und Dateien | "Open Microsoft Word", "open the projects folder", "open the file budget 2026" |
| Browser und Bildschirm | "Search for train tickets", "click Sign in", "close the YouTube tab" |
| Fenster, Lautstärke und Helligkeit | "Switch to Chrome", "set the volume to 50%", "dim the screen" |
| Musik, Wetter und Fragen | "Play the song Bohemian Rhapsody", "will it rain tomorrow?" |
| Schnelle Antworten | "What is 15% of 240?", "how many rupiah is 100 dollars?", "what time is it in Tokyo?" |
| Erinnerungen, Listen und Notizen | "Remind me at 7 pm to call the bank", "add milk to the shopping list", "what's on my agenda today?" |
| Power selbst | "Change color to blue", "open your settings", "go to sleep" |

Das [Benutzerhandbuch](../GUIDE.md) (auf Englisch) beschreibt alle Funktionen ausführlich.

## Voraussetzungen

- Windows 11.
- [Rust](https://www.rust-lang.org/tools/install) 1.95 oder neuer, um Power zu kompilieren.
- Eine NVIDIA-GPU für den CUDA-Build von whisper.cpp. Power wurde mit einer 6-GB-GPU getestet, die sich Spracherkennung und lokales Sprachmodell teilen.
- Ein Sprachmodell, das Tool-Aufrufe und Bilder unterstützt, auf diesem PC oder bei einem Anbieter. Den Bildschirm kann auch ein separates Modell lesen.

## Installation

Der schnelle Weg: Führen Sie Schritt 1 aus Abschnitt 3 aus und dann `cargo run --release -- setup`. Der Befehl fragt nach, lädt dann herunter, was die Abschnitte 1 und 2 beschreiben, und prüft es.

### 1. Spracherkennung

1. Laden Sie `whisper-bin-win-cuda-12.4.0-x64.zip` aus dem whisper.cpp-Release [`b5907`](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907) herunter und entpacken Sie es nach `%LOCALAPPDATA%\power-whisper\bin`.
2. Legen Sie eines dieser [Whisper-Modelle](https://huggingface.co/ggerganov/whisper.cpp/tree/main) in `%LOCALAPPDATA%\power-whisper\models` ab. Sind beide vorhanden, verwendet Power das größere.

   | Modell | GPU-Speicher | Korrekte Befehle: Indonesisch | Korrekte Befehle: Englisch |
   |---|---:|---:|---:|
   | `ggml-large-v3-turbo-q5_0.bin` | 0,9 GB | 89 / 108 | 56 / 60 |
   | `ggml-large-v3-q5_0.bin` | 1,7 GB | 96 / 108 | 59 / 60 |

   Getestet wurden kurze Befehle, gesprochen von synthetischen Stimmen, mit zugefügtem Hall und Rauschen.
3. Optional: Legen Sie [`smart-turn-v3.2-cpu.onnx`](https://huggingface.co/pipecat-ai/smart-turn-v3) (8 MB, BSD 2-clause) in denselben Ordner `models`. Damit erkennt Power, ob ein Satz beendet ist, und wartet, wenn Sie beim Nachdenken eine Pause machen.

### 2. Stimme

Power verwendet die erste Stimme, die es findet:

1. Supertonic 3, die einzige der drei, die für Indonesisch eingerichtet ist. Entpacken Sie `sherpa-onnx-supertonic-3-tts-int8-2026-05-11` (sherpa-onnx-Release [`tts-models`](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models)) nach `%LOCALAPPDATA%\power-voice`.
2. [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (`alba`). Entpacken Sie das Windows-Release (v4.0.1) in einen Ordner unter `%LOCALAPPDATA%\power-voice\pocket`. Beim ersten Start wird das Modell von Hugging Face heruntergeladen.
3. Die integrierte Windows-Stimme, die keine Einrichtung erfordert.

Ist `POWER_VOICE` gesetzt, spricht diese Pocket-TTS-Stimme Englisch und Supertonic nur Indonesisch. Für Mandarin gibt es eine eigene Stimme; siehe [Benutzerhandbuch](../GUIDE.md#mandarin).

### 3. Power

1. Klonen Sie dieses Repository, kopieren Sie `.env.example` nach `.env` und tragen Sie die [Einstellungen](#konfiguration) ein.
2. Führen Sie `cargo run --release -- run` aus.
3. Sagen Sie „hey Power“ und dann Ihre Anfrage.

Damit Power bei jeder Anmeldung startet, führen Sie `cargo run --release -- autostart on` aus. Dadurch wird eine Kopie in `%LOCALAPPDATA%\power` installiert. Sie liest `.env` weiterhin aus dem Projektordner; belassen Sie diesen daher an seinem Ort.

## Konfiguration

Power liest diese Einstellungen aus `.env`:

| Einstellung | Zweck |
|---|---|
| `POWER_API_BASE` | Adresse der OpenAI-kompatiblen API |
| `POWER_API_KEY` | Schlüssel für diese API; bei einem Modell auf diesem PC ein beliebiger Wert, etwa `local` |
| `POWER_MODEL` | Name des Modells |
| `POWER_VISION_MODEL` | Optional: ein anderes Modell zum Lesen des Bildschirms |
| `POWER_LANGUAGE` | Optional: `id` für Indonesisch oder `zh` für Mandarin, zusätzlich zu Englisch |
| `POWER_SERVER` | Optional: der Befehl, der einen Modellserver auf diesem PC startet |
| `POWER_FOLLOW_UP` | Optional: Sekunden nach einer Antwort, in denen kein Aktivierungswort nötig ist; Standard 30, bei `0` ist es immer nötig |
| `POWER_VOICE` | Optional: eine andere Stimme von Pocket TTS, etwa `george`, `paul` oder `charles`; sonst `alba` |
| `POWER_MIC` | Optional: ein Teil des Mikrofonnamens, etwa `AudioRelay`; sonst das Standardmikrofon von Windows |
| `POWER_CITY` | Optional: Ihre Stadt für das Wetter; sonst der Wohnort, den Sie Power genannt haben |
| `POWER_SEARCH_KEY` | Optional: ein Schlüssel für [Tavily](https://tavily.com), um Antworten aus dem Web ohne Browser zu erhalten |
| `POWER_LOG_IGNORED` | Optional: `1` schreibt auch Gespräche, die nicht an Power gerichtet waren, in `power.log`, um herauszufinden, warum sie ignoriert wurden |
| `POWER_TALK_KEY` | Optional: eine Taste, die Sie beim Sprechen gedrückt halten, etwa `ctrl+space` oder `f9`; das Aktivierungswort ist dann nicht nötig |

### Sprachmodell lokal ausführen

Setzen Sie `POWER_SERVER` auf einen `llama-server`-Befehl, wie in `.env.example` gezeigt, und richten Sie `POWER_API_BASE` auf dessen Port. Power startet den Server, hält ihn im Ruhezustand an, um Speicher freizugeben, und beendet ihn beim Schließen. Zum Lesen des Bildschirms wird die `--mmproj`-Datei des Modells benötigt. Getestet wurde diese Konfiguration mit Qwen3.5 4B (Q4_K_M) auf einer 6-GB-GPU.

## Verwendung

Die folgenden Befehle setzen voraus, dass `target\release` im `PATH` liegt. Andernfalls ersetzen Sie `power` durch `cargo run --release --`.

| Befehl | Beschreibung |
|---|---|
| `power run` | Über das Mikrofon zuhören |
| `power run --asleep` | Verborgen starten und auf das Aktivierungswort warten |
| `power stop` | Den laufenden Assistenten beenden |
| `power setup` | Herunterladen, was für die Sprache noch fehlt |
| `power status` | Anzeigen, was installiert ist, läuft oder fehlt |
| `power settings` | Die Einstellungsseite öffnen |
| `power phone pair` / `off` | Den Kopplungscode für das Smartphone anzeigen oder widerrufen |
| `power autostart on` / `off` | Autostart bei der Anmeldung ein- oder ausschalten. Ohne Zusatz wird der aktuelle Zustand angezeigt |
| `power chat` | Anfragen eintippen |
| `power ask <request>` | Eine einzelne Anfrage senden |
| `power hear <file.wav>` | Eine Aufnahme wie das Mikrofon behandeln (16-Bit-PCM) |
| `power say <text>` | Einen Satz sprechen, um die Stimme zu prüfen |

Sagen Sie „hey Power“, „hello Power“ oder „Peter“ und dann Ihre Anfrage. Nach einer Antwort können Sie 30 Sekunden lang ohne Aktivierungswort weitersprechen. Um eine Antwort zu unterbrechen, sagen Sie „stop“ oder „hey Power“. Mit „Go to sleep“ wird Power ausgeblendet, bis Sie es wieder rufen.

Auf der Einstellungsseite ändern Sie Größe, Farben, Untertitel und die Sprache der Beschriftungen und legen fest, ob Power bei der Anmeldung startet.

## Smartphone-App

Die Android-App in `phone/` (Android 10 oder neuer) macht Ihr Smartphone zum Mikrofon und auf Wunsch auch zum Lautsprecher von Power. Verarbeitet wird weiterhin alles auf dem PC.

1. Installieren Sie die APK aus dem neuesten [Release](https://github.com/Ridzz05/POWER/releases).
2. Lassen Sie Power am PC in der Windows-Firewall zu und sagen Sie „show the QR code“.
3. Scannen Sie den Code in der App und sprechen Sie dann mit Power wie am Schreibtisch.

Wer den Code besitzt, kann mit Ihrem PC sprechen. Geben Sie ihn daher nicht weiter.

## Funktionsweise

```mermaid
flowchart TD
    mic["Mikrofon oder Handy-App"] -->|"Sprache"| whisper["whisper.cpp: Sprache zu Text"]
    whisper -->|"Aktivierungswort, gehaltene Taste oder Anschlussfrage"| rules["Regeln für einfache Befehle"]
    rules -->|"erkannt"| tools["Tools"]
    rules -->|"genaue Antwort, etwa eine Rechnung"| voice["Stimme, Untertitel und Hologramm"]
    rules -->|"alles andere"| model["Sprachmodell, auf diesem PC oder bei einem Anbieter"]
    model -->|"Tool-Aufruf"| tools
    tools -->|"Ergebnis"| model
    tools -->|"sofort, bei Risiko erst nach Ihrem Ja"| windows["Windows: Apps, Dateien, Bildschirm, Maus, Tastatur"]
    model -->|"Antwort"| voice
```

1. **Zuhören.** Power teilt den Ton in Äußerungen auf und beendet eine Äußerung nach 0,6 Sekunden Stille.
2. **Erkennen.** whisper.cpp wandelt die Äußerung in Text um und erkennt ihre Sprache. Ohne Aktivierungswort und außerhalb der 30 Sekunden nach einer Antwort ignoriert Power das Gehörte.
3. **Entscheiden.** Einfache Befehle führen feste Regeln im Programm sofort aus. Alles andere geht an das Sprachmodell, das vor der Antwort mehrere Tools nacheinander aufrufen kann.
4. **Handeln.** Die Tools arbeiten über Windows selbst. Vor einer riskanten Aktion fragt Power nach und wartet auf ein „yes“.
5. **Antworten.** Die Antwort wird bereits gesprochen, während sie noch entsteht, und das Hologramm zeigt sie als Untertitel.

Die englische README enthält [die verwendeten Windows-Komponenten und die lokalen Ports](../../README.md#how-it-works).

## Sicherheit und Datenschutz

Installierte Apps, Ordner und Webseiten werden ohne Rückfrage geöffnet. Power verlangt ein „yes“, bevor es:

- einen Befehl ausführt;
- eine Desktopverknüpfung, ein Terminal oder eine ausführbare Datei öffnet;
- in ein Terminal tippt;
- in einem Terminal oder in einem Claude- oder Tern-Fenster die Eingabetaste drückt oder etwas einfügt;
- an anderer Stelle die Eingabetaste drückt, außer in Adressleiste oder Suchfeld oder auf Ihren Wunsch, da dies eine Nachricht senden könnte;
- auf etwas klickt, das sendet, löscht oder Geld ausgibt;
- eine Ihrer Listen leert.

Der Bypass-Modus, den Sie per Sprache ein- und ausschalten, überspringt diese Rückfragen. Er ist bei jedem Start ausgeschaltet.

Bildschirmfotos und das Gedächtnis gehen an das von Ihnen konfigurierte Sprachmodell. Bei einem externen Anbieter verlassen sie Ihren PC. Songtitel gehen an YouTube, der Ort an Open-Meteo und Fragen an das Web an Google oder, mit Schlüssel, an Tavily. Umzurechnende Währungen gehen an Frankfurter, und Schlagzeilen werden von Antara oder BBC News gelesen. Sprache wird auf diesem PC erkannt, es sei denn, Sie setzen `POWER_STT=groq`: Dann geht an Groq, was das Mikrofon aufnimmt.

| Datei | Inhalt |
|---|---|
| `memory.md` | Dauerhafte Angaben über Sie, eine pro Zeile, höchstens 2500 Zeichen. Zeilen können Sie jederzeit ändern oder löschen. Die vorherige Fassung ist `memory.md.bak`. |
| `conversations/<date>.md` | Was an jedem Tag gesagt und getan wurde |
| `lists.md` | Ihre Listen und Notizen; frei bearbeitbar |
| `reminders.json` | Ausstehende Erinnerungen und Timer |
| `power.log` | Was gesagt und getan wurde, mit Laufzeiten und Fehlern. Über 1 MB bleibt nur die neuere Hälfte erhalten |

Diese Dateien liegen als Klartext im Projektordner und sind wie `.env` von Git ausgeschlossen. Gespräche, die nicht an Power gerichtet waren, werden darin nicht festgehalten. Die Ausnahme ist `POWER_LOG_IGNORED`, falls Sie es setzen.

## Fehlerbehebung

| Problem | Lösungsansatz |
|---|---|
| Power startet nicht, oder etwas fehlt | Führen Sie `power status` aus: Eine mit `!` markierte Zeile nennt, was zu beheben ist |
| Power versteht kurze Befehle falsch | Verwenden Sie das größere Whisper-Modell aus [Installation](#installation) und prüfen Sie `POWER_MIC` |
| Der GPU-Speicher reicht nicht aus, oder Antworten werden langsam | Entfernen Sie `ggml-large-v3-q5_0.bin`, damit Power das kleinere Modell verwendet |
| Power öffnet nichts oder das Falsche | Sehen Sie in `power.log` nach, was gehört und ausgeführt wurde |
| Das Smartphone stellt keine Verbindung her | Lassen Sie Power in der Windows-Firewall zu, bei einem öffentlichen Netzwerk auch für dieses, und prüfen Sie, ob beide Geräte im selben Netzwerk sind |
| Ein neu kompiliertes Power verhält sich wie das alte | Führen Sie `power stop` und dann `power autostart on` aus, um die installierte Kopie zu aktualisieren |

Hilft das nicht, eröffnen Sie ein [Issue](https://github.com/Ridzz05/POWER/issues) mit den einzelnen Schritten und den Zeilen aus `power.log`. Entfernen Sie vorher persönliche Angaben.

## Entwicklung und Mitarbeit

Siehe [Development](../../README.md#development) und [Contributing](../../README.md#contributing) in der englischen README. Korrekturen an dieser Übersetzung sind willkommen.

## Team

M. Rizki Algipari, Muhammad Ilham Fajri, Yonathan Rinfi

## Lizenz

[Apache License 2.0 mit Commons Clause](../../LICENSE): Sie dürfen die Software privat und beruflich nutzen, untersuchen, ändern und weitergeben, aber weder sie selbst verkaufen noch einen Dienst, dessen Wert im Wesentlichen auf ihr beruht. Jeder Kopie müssen [NOTICE](../../NOTICE) und die Lizenz beiliegen, unter welchem Namen auch immer. Der Quellcode ist einsehbar („source-available“), aber nicht Open Source im Sinne der OSI.

Diese Zusammenfassung dient nur der Information; verbindlich ist der englische Text in `LICENSE`. whisper.cpp, llama.cpp, sherpa-onnx, die Modelle, die Stimmen und die Rust-Bibliotheken haben eigene Lizenzen.
