# Power

[English](../../README.md) | [Bahasa Indonesia](README.id.md) | [Deutsch](README.de.md) | [Español](README.es.md) | **Français** | [Português (Brasil)](README.pt-BR.md) | [Русский](README.ru.md) | [العربية](README.ar.md) | [हिन्दी](README.hi.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md)

> Ce document est une traduction. En cas de divergence, le [README en anglais](../../README.md) fait foi.

Power est un assistant vocal pour Windows 11, écrit en Rust. Dites « hey Power » et il ouvre des applications, des dossiers et des fichiers, cherche sur le web, lit l'écran, clique, saisit du texte, exécute des commandes et programme des rappels. Il répond à voix haute, avec une sphère holographique sur le bureau.

La reconnaissance et la synthèse vocales s'exécutent sur votre PC. Le modèle de langage peut aussi y fonctionner, ou vous pouvez utiliser n'importe quel fournisseur doté d'une API compatible avec OpenAI.

**Langues parlées :** l'anglais et, en option, l'indonésien ou le mandarin. Les commandes vocales dans d'autres langues ne sont pas prises en charge.

## Sommaire

- [Fonctionnalités](#fonctionnalités)
- [Prérequis](#prérequis)
- [Installation](#installation)
- [Configuration](#configuration)
- [Utilisation](#utilisation)
- [Application pour téléphone](#application-pour-téléphone)
- [Fonctionnement](#fonctionnement)
- [Sécurité et confidentialité](#sécurité-et-confidentialité)
- [Dépannage](#dépannage)
- [Développement et contributions](#développement-et-contributions)
- [Équipe](#équipe)
- [Licence](#licence)

## Fonctionnalités

| Domaine | Dites, par exemple |
|---|---|
| Applications, dossiers et fichiers | "Open Microsoft Word", "open the projects folder", "open the file budget 2026" |
| Navigateur et écran | "Search for train tickets", "click Sign in", "close the YouTube tab" |
| Fenêtres, volume et luminosité | "Switch to Chrome", "set the volume to 50%", "dim the screen" |
| Musique, météo et questions | "Play the song Bohemian Rhapsody", "will it rain tomorrow?" |
| Réponses rapides | "What is 15% of 240?", "how many rupiah is 100 dollars?", "what time is it in Tokyo?" |
| Rappels, listes et notes | "Remind me at 7 pm to call the bank", "add milk to the shopping list", "what's on my agenda today?" |
| Power lui-même | "Change color to blue", "open your settings", "go to sleep" |

Le [guide de l'utilisateur](../GUIDE.md) (en anglais) décrit chacune de ces fonctions en détail.

## Prérequis

- Windows 11.
- [Rust](https://www.rust-lang.org/tools/install) 1.95 ou version ultérieure, pour compiler Power.
- Un GPU NVIDIA pour la version CUDA de whisper.cpp. Power a été testé avec un GPU de 6 Go partagé entre la reconnaissance vocale et un modèle de langage local.
- Un modèle de langage prenant en charge les appels d'outils et les images, sur ce PC ou chez un fournisseur. La lecture de l'écran peut être confiée à un modèle distinct.

## Installation

Le plus rapide : suivez l'étape 1 de la section 3, puis exécutez `cargo run --release -- setup`. La commande demande votre accord, puis télécharge et vérifie ce que décrivent les sections 1 et 2.

### 1. Reconnaissance vocale

1. Téléchargez `whisper-bin-win-cuda-12.4.0-x64.zip` depuis la version [`b5907`](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907) de whisper.cpp et décompressez-le dans `%LOCALAPPDATA%\power-whisper\bin`.
2. Placez l'un de ces [modèles Whisper](https://huggingface.co/ggerganov/whisper.cpp/tree/main) dans `%LOCALAPPDATA%\power-whisper\models`. Si les deux sont présents, Power utilise le plus grand.

   | Modèle | Mémoire GPU | Commandes correctes : indonésien | Commandes correctes : anglais |
   |---|---:|---:|---:|
   | `ggml-large-v3-turbo-q5_0.bin` | 0,9 Go | 89 / 108 | 56 / 60 |
   | `ggml-large-v3-q5_0.bin` | 1,7 Go | 96 / 108 | 59 / 60 |

   Il s'agissait de commandes courtes, prononcées par des voix de synthèse, avec ajout d'écho et de bruit.
3. Facultatif : placez [`smart-turn-v3.2-cpu.onnx`](https://huggingface.co/pipecat-ai/smart-turn-v3) (8 Mo, BSD 2-clause) dans le même dossier `models`. Power reconnaît alors si une phrase est terminée et attend lorsque vous marquez une pause pour réfléchir.

### 2. Voix

Power utilise la première voix qu'il trouve :

1. Supertonic 3, la seule des trois configurée pour l'indonésien. Décompressez `sherpa-onnx-supertonic-3-tts-int8-2026-05-11` (version [`tts-models`](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models) de sherpa-onnx) dans `%LOCALAPPDATA%\power-voice`.
2. [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (`alba`). Décompressez la version Windows (v4.0.1) dans un dossier sous `%LOCALAPPDATA%\power-voice\pocket`. Le premier lancement télécharge le modèle depuis Hugging Face.
3. La voix intégrée de Windows, qui ne demande aucune configuration.

Si `POWER_VOICE` est défini, l'anglais utilise cette voix de Pocket TTS et Supertonic ne parle qu'indonésien. Le mandarin a sa propre voix ; consultez le [guide de l'utilisateur](../GUIDE.md#mandarin).

### 3. Power

1. Clonez ce dépôt, copiez `.env.example` vers `.env` et renseignez les [paramètres](#configuration).
2. Exécutez `cargo run --release -- run`.
3. Dites « hey Power », puis votre demande.

Pour lancer Power à chaque ouverture de session, exécutez `cargo run --release -- autostart on`. Une copie est alors installée dans `%LOCALAPPDATA%\power` ; elle lit toujours `.env` dans le dossier du projet, qu'il faut donc laisser en place.

## Configuration

Power lit ces paramètres dans `.env` :

| Paramètre | Rôle |
|---|---|
| `POWER_API_BASE` | Adresse de l'API compatible avec OpenAI |
| `POWER_API_KEY` | Clé de cette API ; pour un modèle sur ce PC, une valeur quelconque, comme `local` |
| `POWER_MODEL` | Nom du modèle |
| `POWER_VISION_MODEL` | Facultatif : un autre modèle pour lire l'écran |
| `POWER_LANGUAGE` | Facultatif : `id` pour l'indonésien ou `zh` pour le mandarin, en plus de l'anglais |
| `POWER_SERVER` | Facultatif : la commande qui démarre un serveur de modèle sur ce PC |
| `POWER_FOLLOW_UP` | Facultatif : durée en secondes, après une réponse, pendant laquelle la phrase d'activation est inutile ; 30 par défaut, `0` pour toujours l'exiger |
| `POWER_VOICE` | Facultatif : une autre voix de Pocket TTS, comme `george`, `paul` ou `charles` ; sinon `alba` |
| `POWER_MIC` | Facultatif : une partie du nom d'un microphone, comme `AudioRelay` ; sinon celui par défaut de Windows |
| `POWER_CITY` | Facultatif : votre ville pour la météo ; sinon celle où vous avez dit à Power que vous habitez |
| `POWER_SEARCH_KEY` | Facultatif : une clé [Tavily](https://tavily.com), pour obtenir des réponses du web sans ouvrir le navigateur |
| `POWER_LOG_IGNORED` | Facultatif : `1` écrit aussi dans `power.log` les paroles qui ne s'adressaient pas à Power, pour savoir pourquoi elles ont été ignorées |
| `POWER_TALK_KEY` | Facultatif : une touche à maintenir enfoncée pendant que vous parlez, comme `ctrl+space` ou `f9` ; la phrase d'activation n'est alors pas nécessaire |

### Exécuter le modèle de langage en local

Attribuez à `POWER_SERVER` une commande `llama-server`, comme dans `.env.example`, et faites pointer `POWER_API_BASE` vers son port. Power démarre le serveur, l'arrête pendant la veille pour libérer la mémoire, et l'arrête à la fermeture. La lecture de l'écran nécessite le fichier `--mmproj` du modèle. Cette configuration a été testée avec Qwen3.5 4B (Q4_K_M) sur un GPU de 6 Go.

## Utilisation

Les commandes ci-dessous supposent que `target\release` figure dans le `PATH`. Sinon, remplacez `power` par `cargo run --release --`.

| Commande | Description |
|---|---|
| `power run` | Écouter le microphone |
| `power run --asleep` | Démarrer masqué et attendre la phrase d'activation |
| `power stop` | Arrêter l'assistant en cours d'exécution |
| `power setup` | Télécharger ce qui manque pour la parole |
| `power status` | Indiquer ce qui est installé, en cours d'exécution ou manquant |
| `power settings` | Ouvrir la page des paramètres |
| `power phone pair` / `off` | Afficher le code d'association du téléphone, ou le révoquer |
| `power autostart on` / `off` | Activer ou désactiver le lancement à l'ouverture de session. Sans l'un de ces mots, indique l'état actuel |
| `power chat` | Saisir des demandes au clavier |
| `power ask <request>` | Envoyer une seule demande |
| `power hear <file.wav>` | Traiter un enregistrement comme le microphone (PCM 16 bits) |
| `power say <text>` | Prononcer une phrase, pour vérifier la voix |

Dites « hey Power », « hello Power » ou « Peter », puis votre demande. Pendant les 30 secondes qui suivent une réponse, vous pouvez poursuivre sans la phrase d'activation. Pour interrompre une réponse, dites « stop » ou « hey Power ». « Go to sleep » masque Power jusqu'à votre prochain appel.

La page des paramètres permet de modifier la taille, les couleurs, les sous-titres et la langue des libellés, et de choisir si Power se lance à l'ouverture de session.

## Application pour téléphone

L'application Android du dossier `phone/` (Android 10 ou version ultérieure) fait de votre téléphone le microphone de Power et, si vous le souhaitez, son haut-parleur. Tout continue de s'exécuter sur le PC.

1. Installez l'APK de la dernière [version](https://github.com/Ridzz05/POWER/releases).
2. Sur le PC, autorisez Power dans le pare-feu Windows et dites « show the QR code ».
3. Scannez le code dans l'application, puis parlez à Power comme devant le PC.

Toute personne disposant du code peut parler à votre PC ; ne le partagez donc pas.

## Fonctionnement

```mermaid
flowchart TD
    mic["Microphone ou application mobile"] -->|"parole"| whisper["whisper.cpp : de la parole au texte"]
    whisper -->|"phrase d'activation, touche maintenue ou suite"| rules["Règles pour les commandes simples"]
    rules -->|"reconnue"| tools["Outils"]
    rules -->|"réponse exacte, comme un calcul"| voice["Voix, sous-titres et hologramme"]
    rules -->|"tout le reste"| model["Modèle de langage, sur ce PC ou chez un fournisseur"]
    model -->|"appel d'outil"| tools
    tools -->|"résultat"| model
    tools -->|"aussitôt, ou après votre oui en cas de risque"| windows["Windows : applications, fichiers, écran, souris, clavier"]
    model -->|"réponse"| voice
```

1. **Écoute.** Power découpe le son en énoncés et clôt un énoncé après 0,6 seconde de silence.
2. **Reconnaissance.** whisper.cpp convertit l'énoncé en texte et en reconnaît la langue. Sans phrase d'activation, et au-delà des 30 secondes qui suivent une réponse, Power ignore ce qu'il a entendu.
3. **Décision.** Des règles intégrées au programme exécutent immédiatement les commandes simples. Le reste est transmis au modèle de langage, qui peut appeler plusieurs outils à la suite avant de répondre.
4. **Action.** Les outils passent par Windows lui-même. Avant une action risquée, Power pose la question et attend un « yes ».
5. **Réponse.** La réponse est prononcée pendant qu'elle est encore générée, et l'hologramme l'affiche en sous-titres.

Le README en anglais contient [les composants Windows utilisés et les ports locaux](../../README.md#how-it-works).

## Sécurité et confidentialité

Les applications installées, les dossiers et les pages web s'ouvrent sans confirmation. Power demande un « yes » avant :

- d'exécuter une commande ;
- d'ouvrir un raccourci du bureau, un terminal ou un fichier exécutable ;
- de saisir du texte dans un terminal ;
- d'appuyer sur Entrée ou de coller du texte dans un terminal, ou dans une fenêtre Claude ou Tern ;
- d'appuyer sur Entrée ailleurs que dans la barre d'adresse ou un champ de recherche, sauf si vous l'avez demandé, car cela peut envoyer un message ;
- de cliquer sur un élément qui envoie, supprime ou dépense ;
- de vider l'une de vos listes.

Le mode bypass, que vous activez et désactivez à la voix, supprime ces questions. Il est désactivé à chaque démarrage.

Les captures d'écran et la mémoire sont transmises au modèle de langage que vous configurez. Avec un fournisseur externe, elles quittent votre PC. Les titres de chansons sont envoyés à YouTube, la ville à Open-Meteo, et les questions destinées au web à Google, ou à Tavily si une clé est définie. Les devises à convertir sont envoyées à Frankfurter, et les titres de presse proviennent d'Antara ou de BBC News. La parole est reconnue sur ce PC, sauf si vous définissez `POWER_STT=groq` : ce que capte le microphone est alors envoyé à Groq.

| Fichier | Contenu |
|---|---|
| `memory.md` | Informations durables à votre sujet, une par ligne, 2500 caractères au maximum. Vous pouvez modifier ou supprimer des lignes librement. La version précédente est `memory.md.bak`. |
| `conversations/<date>.md` | Ce qui a été dit et fait chaque jour |
| `lists.md` | Vos listes et notes, librement modifiables |
| `reminders.json` | Rappels et minuteurs à venir |
| `power.log` | Ce qui a été dit et fait, avec les durées et les erreurs. Au-delà de 1 Mo, seule la moitié la plus récente est conservée |

Ces fichiers sont en texte brut dans le dossier du projet et exclus de Git, tout comme `.env`. Les paroles qui ne s'adressaient pas à Power n'y sont pas enregistrées. L'exception est `POWER_LOG_IGNORED`, si vous l'activez.

## Dépannage

| Problème | Que faire |
|---|---|
| Power ne démarre pas, ou il manque quelque chose | Exécutez `power status` : une ligne marquée `!` indique ce qu'il faut corriger |
| Power comprend mal les commandes courtes | Utilisez le plus grand modèle Whisper de la section [Installation](#installation) et vérifiez `POWER_MIC` |
| La mémoire du GPU est saturée, ou les réponses deviennent lentes | Supprimez `ggml-large-v3-q5_0.bin` pour que Power utilise le plus petit modèle |
| Power n'ouvre rien, ou pas ce qu'il faut | Consultez `power.log` pour savoir ce qu'il a entendu et fait |
| Le téléphone ne se connecte pas | Autorisez Power dans le pare-feu Windows, y compris pour les réseaux publics si le vôtre en est un, et vérifiez que les deux appareils sont sur le même réseau |
| Après recompilation, Power se comporte comme avant | Exécutez `power stop`, puis `power autostart on`, pour mettre à jour la copie installée |

Si le problème persiste, ouvrez un [ticket](https://github.com/Ridzz05/POWER/issues) en indiquant les étapes et les lignes de `power.log`. Retirez d'abord les données personnelles.

## Développement et contributions

Consultez [Development](../../README.md#development) et [Contributing](../../README.md#contributing) dans le README en anglais. Les corrections apportées à cette traduction sont les bienvenues.

## Équipe

M. Rizki Algipari, Muhammad Ilham Fajri, Yonathan Rinfi

## Licence

[Apache License 2.0 avec Commons Clause](../../LICENSE) : vous pouvez l'utiliser, l'étudier, le modifier et le partager, à la maison comme au travail, mais pas le vendre, ni vendre un service dont la valeur en provient principalement. Conservez [NOTICE](../../NOTICE) et la licence avec chaque copie, quel qu'en soit le nom. Le code source est accessible (« source-available »), mais ce n'est pas un logiciel open source au sens de l'OSI.

Ce résumé est fourni à titre indicatif ; seul le texte anglais de `LICENSE` fait foi. whisper.cpp, llama.cpp, sherpa-onnx, les modèles, les voix et les bibliothèques Rust ont leurs propres licences.
