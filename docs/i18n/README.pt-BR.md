# Power

[English](../../README.md) | [Bahasa Indonesia](README.id.md) | [Deutsch](README.de.md) | [Español](README.es.md) | [Français](README.fr.md) | **Português (Brasil)** | [Русский](README.ru.md) | [العربية](README.ar.md) | [हिन्दी](README.hi.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md)

> Este documento é uma tradução. Em caso de divergência, prevalece o [README em inglês](../../README.md).

O Power é um assistente de voz para Windows 11 escrito em Rust. Diga "hey Power" e ele abre aplicativos, pastas e arquivos, pesquisa na web, lê a tela, clica, digita, executa comandos e cria lembretes. Ele responde em voz alta, com uma esfera holográfica na área de trabalho.

O reconhecimento e a síntese de voz são executados no seu PC. O modelo de linguagem também pode ser executado nele, ou você pode usar qualquer provedor com uma API compatível com a da OpenAI.

**Idiomas falados:** inglês e, opcionalmente, indonésio ou mandarim. Não há suporte a comandos de voz em outros idiomas.

## Sumário

- [O que ele faz](#o-que-ele-faz)
- [Requisitos](#requisitos)
- [Instalação](#instalação)
- [Configuração](#configuração)
- [Uso](#uso)
- [Aplicativo para celular](#aplicativo-para-celular)
- [Como funciona](#como-funciona)
- [Segurança e privacidade](#segurança-e-privacidade)
- [Solução de problemas](#solução-de-problemas)
- [Desenvolvimento e contribuições](#desenvolvimento-e-contribuições)
- [Equipe](#equipe)
- [Licença](#licença)

## O que ele faz

| Área | Diga, por exemplo |
|---|---|
| Aplicativos, pastas e arquivos | "Open Microsoft Word", "open the projects folder", "open the file budget 2026" |
| Navegador e tela | "Search for train tickets", "click Sign in", "close the YouTube tab" |
| Janelas, volume e brilho | "Switch to Chrome", "set the volume to 50%", "dim the screen" |
| Música, previsão do tempo e perguntas | "Play the song Bohemian Rhapsody", "will it rain tomorrow?" |
| Respostas rápidas | "What is 15% of 240?", "how many rupiah is 100 dollars?", "what time is it in Tokyo?" |
| Lembretes, listas e notas | "Remind me at 7 pm to call the bank", "add milk to the shopping list", "what's on my agenda today?" |
| O próprio Power | "Change color to blue", "open your settings", "go to sleep" |

O [guia do usuário](../GUIDE.md) (em inglês) descreve tudo isso em detalhes.

## Requisitos

- Windows 11.
- [Rust](https://www.rust-lang.org/tools/install) 1.95 ou posterior, para compilar o Power.
- Uma GPU NVIDIA para a versão CUDA do whisper.cpp. O Power foi testado com uma GPU de 6 GB compartilhada entre o reconhecimento de voz e um modelo de linguagem local.
- Um modelo de linguagem com suporte a chamadas de ferramentas e a imagens, neste PC ou em um provedor. Um modelo separado pode ler a tela.

## Instalação

O caminho rápido: siga o passo 1 da seção 3 e execute `cargo run --release -- setup`. O comando pergunta antes e depois baixa e verifica o que as seções 1 e 2 descrevem.

### 1. Reconhecimento de voz

1. Baixe `whisper-bin-win-cuda-12.4.0-x64.zip` da versão [`b5907`](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907) do whisper.cpp e descompacte-o em `%LOCALAPPDATA%\power-whisper\bin`.
2. Coloque um destes [modelos do Whisper](https://huggingface.co/ggerganov/whisper.cpp/tree/main) em `%LOCALAPPDATA%\power-whisper\models`. Se ambos estiverem lá, o Power usa o maior.

   | Modelo | Memória da GPU | Comandos corretos: indonésio | Comandos corretos: inglês |
   |---|---:|---:|---:|
   | `ggml-large-v3-turbo-q5_0.bin` | 0,9 GB | 89 / 108 | 56 / 60 |
   | `ggml-large-v3-q5_0.bin` | 1,7 GB | 96 / 108 | 59 / 60 |

   Os comandos eram curtos, falados por vozes sintéticas, com adição de eco e ruído.
3. Opcional: coloque [`smart-turn-v3.2-cpu.onnx`](https://huggingface.co/pipecat-ai/smart-turn-v3) (8 MB, BSD 2-clause) na mesma pasta `models`. Com ele, o Power percebe se a frase terminou e espera quando você faz uma pausa para pensar.

### 2. Voz

O Power usa a primeira voz que encontrar:

1. Supertonic 3, a única das três preparada para o indonésio. Descompacte `sherpa-onnx-supertonic-3-tts-int8-2026-05-11` (versão [`tts-models`](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models) do sherpa-onnx) em `%LOCALAPPDATA%\power-voice`.
2. [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (`alba`). Descompacte a versão para Windows (v4.0.1) em uma pasta dentro de `%LOCALAPPDATA%\power-voice\pocket`. A primeira execução baixa o modelo do Hugging Face.
3. A voz integrada do Windows, que não exige configuração.

Com `POWER_VOICE` definido, o inglês continua com essa voz do Pocket TTS e o Supertonic fala apenas indonésio. O mandarim tem uma voz própria; consulte o [guia do usuário](../GUIDE.md#mandarin).

### 3. Power

1. Clone este repositório, copie `.env.example` para `.env` e preencha as [configurações](#configuração).
2. Execute `cargo run --release -- run`.
3. Diga "hey Power" e o seu pedido.

Para iniciar o Power sempre que você entrar no Windows, execute `cargo run --release -- autostart on`. Isso instala uma cópia em `%LOCALAPPDATA%\power`, que continua lendo `.env` da pasta do projeto; portanto, mantenha essa pasta no lugar.

## Configuração

O Power lê estas configurações de `.env`:

| Configuração | Finalidade |
|---|---|
| `POWER_API_BASE` | Endereço da API compatível com a da OpenAI |
| `POWER_API_KEY` | Chave dessa API; para um modelo neste PC, qualquer valor, como `local` |
| `POWER_MODEL` | Nome do modelo |
| `POWER_VISION_MODEL` | Opcional: outro modelo para ler a tela |
| `POWER_LANGUAGE` | Opcional: `id` para indonésio ou `zh` para mandarim, além do inglês |
| `POWER_SERVER` | Opcional: o comando que inicia um servidor de modelo neste PC |
| `POWER_FOLLOW_UP` | Opcional: segundos após uma resposta em que a frase de ativação é dispensada; o padrão é 30, e `0` a torna sempre obrigatória |
| `POWER_VOICE` | Opcional: outra voz do Pocket TTS, como `george`, `paul` ou `charles`; caso contrário, `alba` |
| `POWER_MIC` | Opcional: parte do nome de um microfone, como `AudioRelay`; caso contrário, o padrão do Windows |
| `POWER_CITY` | Opcional: sua cidade para a previsão do tempo; caso contrário, aquela em que você disse ao Power que mora |
| `POWER_SEARCH_KEY` | Opcional: uma chave do [Tavily](https://tavily.com), para obter respostas da web sem abrir o navegador |
| `POWER_LOG_IGNORED` | Opcional: `1` também grava em `power.log` o que não foi dirigido ao Power, para descobrir por que foi ignorado |
| `POWER_TALK_KEY` | Opcional: uma tecla para manter pressionada enquanto você fala, como `ctrl+space` ou `f9`; o que é dito assim dispensa a frase de ativação |

### Executar o modelo de linguagem localmente

Defina `POWER_SERVER` com um comando `llama-server`, como mostrado em `.env.example`, e aponte `POWER_API_BASE` para a porta dele. O Power inicia o servidor, interrompe-o enquanto dorme para liberar memória e o encerra ao sair. Para ler a tela, é necessário o arquivo `--mmproj` do modelo. Essa configuração foi testada com o Qwen3.5 4B (Q4_K_M) em uma GPU de 6 GB.

## Uso

Os comandos abaixo pressupõem que `target\release` esteja no `PATH`. Caso contrário, substitua `power` por `cargo run --release --`.

| Comando | Descrição |
|---|---|
| `power run` | Ouvir pelo microfone |
| `power run --asleep` | Iniciar oculto e aguardar a frase de ativação |
| `power stop` | Encerrar o assistente em execução |
| `power setup` | Baixar o que falta para a fala |
| `power status` | Informar o que está instalado, em execução ou ausente |
| `power settings` | Abrir a página de configurações |
| `power phone pair` / `off` | Mostrar o código de pareamento do celular ou revogá-lo |
| `power autostart on` / `off` | Ativar ou desativar a inicialização com o Windows. Sem nenhuma das duas palavras, informa o estado atual |
| `power chat` | Digitar pedidos |
| `power ask <request>` | Enviar um único pedido |
| `power hear <file.wav>` | Tratar uma gravação como o microfone (PCM de 16 bits) |
| `power say <text>` | Falar uma frase, para verificar a voz |

Diga "hey Power", "hello Power" ou "Peter" e, em seguida, o seu pedido. Por 30 segundos após uma resposta, você pode continuar sem a frase de ativação. Para interromper uma resposta, diga "stop" ou "hey Power". "Go to sleep" oculta o Power até que você o chame de novo.

Na página de configurações, você pode alterar o tamanho, as cores, as legendas, o idioma dos rótulos e se o Power inicia com o Windows.

## Aplicativo para celular

O aplicativo Android em `phone/` (Android 10 ou posterior) transforma o celular no microfone do Power e, se você quiser, também no alto-falante. Tudo continua sendo executado no PC.

1. Instale o APK da [versão](https://github.com/Ridzz05/POWER/releases) mais recente.
2. No PC, permita o Power no firewall do Windows e diga "show the QR code".
3. Escaneie o código no aplicativo e fale com o Power como faria em frente ao PC.

Qualquer pessoa com o código pode falar com o seu PC; portanto, não o compartilhe.

## Como funciona

```mermaid
flowchart TD
    mic["Microfone ou aplicativo do celular"] -->|"fala"| whisper["whisper.cpp: de fala para texto"]
    whisper -->|"frase de ativação, tecla pressionada ou continuação"| rules["Regras para comandos simples"]
    rules -->|"reconhecido"| tools["Ferramentas"]
    rules -->|"resposta exata, como uma conta"| voice["Voz, legendas e holograma"]
    rules -->|"todo o restante"| model["Modelo de linguagem, neste PC ou em um provedor"]
    model -->|"chamada de ferramenta"| tools
    tools -->|"resultado"| model
    tools -->|"na hora, ou após o seu sim se houver risco"| windows["Windows: aplicativos, arquivos, tela, mouse, teclado"]
    model -->|"resposta"| voice
```

1. **Escuta.** O Power divide o som em enunciados e encerra cada um após 0,6 segundo de silêncio.
2. **Reconhecimento.** O whisper.cpp converte o enunciado em texto e reconhece o idioma. Sem a frase de ativação, e fora dos 30 segundos após uma resposta, o Power ignora o que ouviu.
3. **Decisão.** Regras do programa executam imediatamente os comandos simples. Todo o restante vai para o modelo de linguagem, que pode chamar várias ferramentas em sequência antes de responder.
4. **Ação.** As ferramentas atuam por meio do próprio Windows. Antes de uma ação arriscada, o Power pergunta e espera por um "yes".
5. **Resposta.** A resposta é falada enquanto ainda está sendo gerada, e o holograma a exibe como legenda.

O README em inglês traz [os componentes do Windows e as portas locais](../../README.md#how-it-works).

## Segurança e privacidade

Aplicativos instalados, pastas e páginas da web são abertos sem confirmação. O Power pede um "yes" antes de:

- executar um comando;
- abrir um atalho da área de trabalho, um terminal ou um arquivo executável;
- digitar em um terminal;
- pressionar Enter ou colar em um terminal, ou em uma janela do Claude ou do Tern;
- pressionar Enter em qualquer outro lugar, exceto na barra de endereços ou em uma caixa de pesquisa, a menos que você tenha pedido, pois isso pode enviar uma mensagem;
- clicar em algo que envie, exclua ou gaste dinheiro;
- esvaziar uma das suas listas.

O modo bypass, ativado e desativado por voz, dispensa essas perguntas. Ele está sempre desativado ao iniciar.

As capturas de tela e a memória são enviadas ao modelo de linguagem que você configurar. Com um provedor externo, elas saem do seu PC. Os nomes das músicas vão para o YouTube, a cidade para o Open-Meteo e as perguntas para a web ao Google, ou ao Tavily, se houver uma chave. As moedas a converter vão para o Frankfurter, e as manchetes são lidas da Antara ou da BBC News. A fala é reconhecida neste PC, a menos que você defina `POWER_STT=groq`: nesse caso, o que o microfone capta vai para a Groq.

| Arquivo | Conteúdo |
|---|---|
| `memory.md` | Fatos duradouros sobre você, um por linha, com no máximo 2500 caracteres. Edite ou exclua linhas livremente. A versão anterior é `memory.md.bak`. |
| `conversations/<date>.md` | O que foi dito e feito a cada dia |
| `lists.md` | Suas listas e notas; edite-as livremente |
| `reminders.json` | Lembretes e temporizadores pendentes |
| `power.log` | O que foi dito e feito, com tempos e erros. Acima de 1 MB, apenas a metade mais recente é mantida |

Esses arquivos são texto simples na pasta do projeto e ficam fora do Git, assim como `.env`. O que não foi dirigido ao Power não é registrado neles. A exceção é `POWER_LOG_IGNORED`, se você a ativar.

## Solução de problemas

| Problema | O que tentar |
|---|---|
| O Power não inicia ou falta alguma coisa | Execute `power status`: uma linha marcada com `!` informa o que corrigir |
| O Power entende mal comandos curtos | Use o modelo maior do Whisper, descrito em [Instalação](#instalação), e verifique `POWER_MIC` |
| A GPU fica sem memória ou as respostas ficam lentas | Remova `ggml-large-v3-q5_0.bin` para que o Power use o modelo menor |
| O Power não abre nada ou abre a coisa errada | Veja em `power.log` o que ele ouviu e o que fez |
| O celular não se conecta | Permita o Power no firewall do Windows, também em redes públicas se for o caso da sua, e verifique se os dois aparelhos estão na mesma rede |
| Depois de recompilado, o Power se comporta como antes | Execute `power stop` e depois `power autostart on` para atualizar a cópia instalada |

Se isso não ajudar, abra uma [issue](https://github.com/Ridzz05/POWER/issues) com os passos e as linhas de `power.log`. Remova antes os dados pessoais.

## Desenvolvimento e contribuições

Consulte [Development](../../README.md#development) e [Contributing](../../README.md#contributing) no README em inglês. Correções a esta tradução são bem-vindas.

## Equipe

M. Rizki Algipari, Muhammad Ilham Fajri, Yonathan Rinfi

## Licença

[Apache License 2.0 com Commons Clause](../../LICENSE): você pode usar, estudar, modificar e compartilhar o software, em casa ou no trabalho, mas não vendê-lo, nem vender um serviço cujo valor venha principalmente dele. Mantenha [NOTICE](../../NOTICE) e a licença em todas as cópias, sob qualquer nome. O código-fonte está disponível ("source-available"), mas não se trata de código aberto segundo a definição da OSI.

Este resumo é apenas informativo; o texto que vale é o inglês de `LICENSE`. whisper.cpp, llama.cpp, sherpa-onnx, os modelos, as vozes e as bibliotecas Rust têm licenças próprias.
