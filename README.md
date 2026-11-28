# sixmoon

**sixmoon** é a camada de compatibilidade do **srmoon** que roda no PC jogos da versão de Xbox Series, a partir do seu próprio dump. Ela roda o código x64 do jogo direto no processador. No lugar do sistema do console, ela traz as próprias versões das bibliotecas, traduz o Direct3D 12 do Xbox para o do PC e recompila os shaders do console para o formato do PC.

Por cima disso vêm DLSS e geração de quadros da NVIDIA, um menu próprio (F1) no estilo dos menus do jogo, teclado e mouse no padrão dos jogos de ação de PC, e um modo que economiza memória.

## O que precisa

- Windows 10 ou 11 (x64) e um processador com AVX2.
- **32 GB de RAM.** Com 16 GB fica no limite, só com "Economizar memória" ligado e o arquivo de paginação do Windows no automático, e vai engasgar.
- Um SSD.
- Uma placa NVIDIA GeForce RTX com driver recente. Geração de quadros precisa de RTX 40 ou mais nova, com o agendamento de GPU acelerado por hardware ligado. Mais que 2x precisa de RTX 50.
- Resizable BAR ligado na BIOS, para o modo que põe cópias na memória da placa.
- [Rust](https://rustup.rs) (a versão é fixada pelo projeto) e o Visual Studio Build Tools com "Desenvolvimento para desktop com C++".
- **O seu próprio dump** da versão de Xbox Series v1.0.2.1 (a pasta com `game_scarlett_master.exe`). O sixmoon não traz nada do jogo.

## Como abrir

Uma vez só:

```powershell
copy sixmoon.example.toml sixmoon.toml      # e ponha em game_dir a pasta do seu dump
.\Get-NVIDIA-DLSS.cmd                        # arquivos de DLSS e geração de quadros da NVIDIA, uns 70 MB
cargo build --release --locked -p sixmoon
```

Para jogar:

```powershell
scripts\play-nvidia.ps1 -Exe 'D:\Jogos\MeuDump\game_scarlett_master.exe'
```

No PC do srmoon, `_compat\sixmoon.ps1` já faz isso com a pasta certa.

### Na primeira vez

1. Uns segundos depois de abrir, aparece a **configuração recomendada**. Ela lê o processador, a RAM, a placa de vídeo e a VRAM, e mostra o que vai ficar para o melhor desempenho: console, DLSS, geração de quadros, Economizar memória e mouse na câmera. SIM aplica e reinicia o jogo.
2. Depois ela pergunta se quer **pré-traduzir os shaders**. Vantagem: sem engasgos quando um efeito ou lugar aparece pela primeira vez. Demora uns 15 a 20 minutos; o jogo fecha, traduz tudo e abre de novo sozinho. Só pergunta de novo se mudar uma configuração que altera a tradução.

## Menu F1

F1 abre e fecha. Também abre com **View + Menu** juntos no controle.

| Aba | O que tem |
|---|---|
| IMAGEM | DLSS, geração de quadros, limite de fps, console (Series X ou S), tamanho da imagem, modelo do DLSS |
| LUZ | luz indireta estimada, reflexos, neblina, ray tracing do jogo (lento), luz da água, passes que borram a imagem |
| VELOCIDADE | Economizar memória e as chaves de desempenho da camada |
| CONTROLES | mouse na câmera, e todas as teclas (dá para trocar) |
| SISTEMA | idioma do menu, FPS no canto, aviso no início, painel F3, tela cheia |
| AÇÕES | salvar, pré-traduzir shaders, configuração recomendada, voltar aos padrões |

- Funciona com mouse (passar, clicar, roda rola a lista), teclado (setas, Tab, Enter, Esc) ou controle (direcional, A, B, LB e RB).
- Textos em português, inglês e espanhol.
- SALVAR grava. Se algo só vale depois de reiniciar, ele pergunta "Reiniciar agora?".
- O idioma do jogo se troca no menu do próprio jogo.

## Controles

O jogo só entende controle. O sixmoon transforma teclado e mouse num controle de Xbox, com as teclas no padrão dos jogos de ação de PC:

| Tecla | Ação | Botão |
|---|---|---|
| W A S D | andar | stick esquerdo |
| Mouse | girar a câmera (com "Mouse na câmera") | stick direito |
| Botão esquerdo | atirar | RT |
| Botão direito | mirar / interagir | LT |
| Shift | correr | A |
| Espaço | pular | X |
| R | recarregar, golpe | B |
| F | entrar ou sair do veículo | Y |
| Q | cobertura | RB |
| Tab | roda de armas | LB |
| Ctrl | agachar | L3 |
| C | olhar para trás | R3 |
| V | trocar a câmera | View |
| Esc | pausa | Menu |
| Setas | direcional (↑ celular) | direcional |

Enter e Backspace também valem como A e B, para os menus do jogo. Em F1, CONTROLES, cada linha troca de tecla: Enter (ou clique) e aperte a tecla ou o botão novo. Vale na hora e fica salvo.

## Memória

Medido no PC do srmoon (Ryzen 9 9950X3D, RTX 5090, 64 GB), dentro da cidade:

| Modo | RAM usada | fps |
|---|---|---|
| Normal | 21 GB | 21 a 33 |
| Economizar memória | 16 a 17 GB | 22 a 34 |

"Economizar memória" faz menos cópias da memória do jogo, libera sobras e põe as cópias que sobram na memória da placa de vídeo (com Resizable BAR). A VRAM se ajusta sozinha ao tamanho da placa.

## Onde está hoje

- Abre, joga e salva. Uns 25 a 33 quadros renderizados por segundo, e de 2x a 4x isso com geração de quadros.
- **O limite é o processador**: a camada gasta uns 20 a 27 ms por quadro copiando e conferindo a memória do jogo, enquanto a placa de vídeo fica quase parada. Por isso mudar a qualidade da imagem muda pouco o fps.
- Sem ray tracing de verdade. O do jogo pode ser ligado, mas fica lento e com a imagem quebrada; uma estimativa de luz indireta e de reflexos fica no lugar.
- A primeira vez de cada efeito engasga se os shaders não foram pré-traduzidos.

## Opções do launcher

| Opção | O que faz |
|---|---|
| *(nenhuma)* | o que o menu F1 salvou |
| `-FrameGen`, `-FrameGenX 4` | geração de quadros ligada desde o início, de 2 a 6 quadros mostrados por quadro feito |
| `-Dlss off` / `dlaa` / `balanced` / `performance` | o upscale do próprio jogo, ou outro modo do DLSS |
| `-Fps 60` | limite de fps (30 é o do jogo) |
| `-SeriesS` | perfil Series S: 1280x720 por dentro, mais leve |
| `-Res 1080to1440` / `4k` | cena em 1080p ampliada pelo jogo, ou a saída 4K original |
| `-Build diag` | a build de diagnóstico (mais lenta; capturas e perfilador) |
| `-Preload` | pré-traduz os shaders antes de abrir |

O que o menu F1 salvou (`sixmoon-settings.txt`) vale por cima dessas opções. Apagar esse arquivo volta para elas.

## Onde ficam as coisas

- Logs: `%LOCALAPPDATA%\sixmoon\logs`
- Saves: `%LOCALAPPDATA%\sixmoon\data`
- Cache de shaders e pipelines: `%LOCALAPPDATA%\sixmoon\cache`
- Arquivos da NVIDIA: `%LOCALAPPDATA%\sixmoon\nvidia-sdk`

## Origem e licença

O sixmoon é uma versão modificada (desde 28/11/2026) de software livre sob GPL-3.0-or-later. Ele foi feito sobre o foxhound e os projetos em que o foxhound se baseia. A licença é a mesma, e está em [LICENSE](LICENSE). O único arquivo fora dela está em [docs/asset-policy.md](docs/asset-policy.md).

DLSS, geração de quadros, Reflex e Streamline são da NVIDIA, sob as licenças da NVIDIA. O sixmoon não traz esses arquivos; `Get-NVIDIA-DLSS.cmd` baixa eles da NVIDIA.
