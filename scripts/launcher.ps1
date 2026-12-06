# sixmoon's launcher: the window a double click on sixmoon.exe opens (`sixmoon launcher`, which
# writes this script out and runs it with Windows PowerShell's WPF). Play, every setting of the F1
# menu (taken from the program itself: `sixmoon launcher-data`), the controls, the settings
# recommended for this PC, preloading the shaders, the saves, the downloads the game can use,
# the logs, installing sixmoon as an app of this PC, and the project's page. Portuguese (Brazil),
# English and Spanish. Nothing here is from any game: the pictures are sixmoon's own art.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [string]$Pictures = '',
    # For checking the launcher's look: every page drawn into PNGs in this folder, then out.
    [string]$Snapshot = ''
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Windows.Forms
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)

# ---------------------------------------------------------------- data ---------------------------

function Get-LauncherData {
    $text = (& $Exe launcher-data 2>$null | Out-String)
    return ($text | ConvertFrom-Json)
}

$script:Data = Get-LauncherData
$script:Running = $null       # the game (or a preload, a download) started from here
$script:RunningKind = ''

function Read-Settings {
    $map = [ordered]@{}
    if ($Data.settings -and (Test-Path -LiteralPath $Data.settings)) {
        foreach ($line in [IO.File]::ReadAllLines($Data.settings)) {
            $i = $line.IndexOf('=')
            if ($line.Trim().StartsWith('#') -or $i -lt 1) { continue }
            $map[$line.Substring(0, $i).Trim()] = $line.Substring($i + 1).Trim()
        }
    }
    return $map
}

# The lines of `$Vars` taken out of the settings file: each switch back to the build's default.
function Remove-Settings([string[]]$Vars) {
    $file = $Data.settings
    if (-not (Test-Path -LiteralPath $file) -or -not $Vars) { return }
    $kept = foreach ($line in [IO.File]::ReadAllLines($file)) {
        $i = $line.IndexOf('=')
        if ($i -gt 0 -and $Vars -contains $line.Substring(0, $i).Trim()) { continue }
        $line
    }
    [IO.File]::WriteAllLines($file, [string[]]@($kept), [Text.UTF8Encoding]::new($false))
}

function Write-Setting([string]$Var, [string]$Value) {
    $file = $Data.settings
    $dir = Split-Path -Parent $file
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    $lines = New-Object System.Collections.Generic.List[string]
    $found = $false
    if (Test-Path -LiteralPath $file) {
        foreach ($line in [IO.File]::ReadAllLines($file)) {
            $i = $line.IndexOf('=')
            if ($i -gt 0 -and $line.Substring(0, $i).Trim() -eq $Var) {
                if (-not $found) { $lines.Add("$Var=$Value"); $found = $true }
            } else { $lines.Add($line) }
        }
    }
    if (-not $found) { $lines.Add("$Var=$Value") }
    [IO.File]::WriteAllLines($file, $lines, [Text.UTF8Encoding]::new($false))
}

# A file of sixmoon's folder (%LOCALAPPDATA%\sixmoon), made first on a PC that has none yet, in
# UTF-8 without a byte order mark (Set-Content's UTF8 writes one, and sixmoon read a path that
# began with it: the game picked here was not found).
function Write-HomeFile([string]$Name, [string]$Text) {
    if (-not (Test-Path -LiteralPath $Data.home)) { New-Item -ItemType Directory -Force -Path $Data.home | Out-Null }
    [IO.File]::WriteAllText((Join-Path $Data.home $Name), $Text, [Text.UTF8Encoding]::new($false))
}

function Get-Setting([string]$Var) {
    $s = Read-Settings
    if ($s.Contains($Var)) { return [string]$s[$Var] }
    return $null
}

# ---------------------------------------------------------------- language -----------------------

function Get-LangIndex {
    $s = Read-Settings
    $l = ''
    if ($s.Contains('SIXMOON_MENU_UI_LANG') -and $s['SIXMOON_MENU_UI_LANG']) { $l = $s['SIXMOON_MENU_UI_LANG'] }
    elseif ($s.Contains('SIXMOON_MENU_LANG') -and $s['SIXMOON_MENU_LANG']) { $l = $s['SIXMOON_MENU_LANG'] }
    else { $l = (Get-UICulture).Name }
    if ($l -like 'pt*') { return 0 }
    if ($l -like 'es*') { return 2 }
    return 1
}
$script:Lang = Get-LangIndex

# Every text of the launcher: Portuguese (Brazil), English, Spanish.
$script:Words = @{
    Play          = @('JOGAR', 'PLAY', 'JUGAR')
    Playing       = @('JOGO ABERTO', 'GAME RUNNING', 'JUEGO ABIERTO')
    Tagline       = @('O seu dump de Xbox Series rodando nativo no PC', 'Your own Xbox Series dump running natively on PC', 'Tu propio dump de Xbox Series corriendo nativo en PC')
    NavHome       = @('Início', 'Home', 'Inicio')
    NavSettings   = @('Configurações', 'Settings', 'Ajustes')
    NavControls   = @('Controles', 'Controls', 'Controles')
    NavSaves      = @('Saves', 'Saves', 'Partidas')
    NavRequire    = @('Requisitos', 'Requirements', 'Requisitos')
    NavTools      = @('Ferramentas', 'Tools', 'Herramientas')
    NavAbout      = @('Sobre', 'About', 'Acerca de')
    KeyMain       = @('Principal', 'Main', 'Principal')
    KeyAlt        = @('Alternativa', 'Second', 'Alternativa')
    KeyNone       = @('(nenhuma)', '(none)', '(ninguna)')
    KeyClear      = @('Tirar a alternativa', 'Clear the second key', 'Quitar la alternativa')
    KeyClash      = @('Também usada em: {0}', 'Also used for: {0}', 'También usada en: {0}')
    KeysHelp2     = @('Cada ação tem uma tecla principal e uma alternativa. Clique numa e aperte a nova tecla, um botão do mouse ou gire a rodinha. Esc cancela. Uma tecla usada em duas ações fica em amarelo.', 'Each action has a main key and a second one. Click one and press the new key, a mouse button or turn the wheel. Esc cancels. A key used for two actions shows in yellow.', 'Cada acción tiene una tecla principal y una alternativa. Haz clic en una y pulsa la nueva tecla, un botón del ratón o gira la rueda. Esc cancela. Una tecla usada en dos acciones sale en amarillo.')
    KeysWhere     = @('As teclas ficam em {0}. Trocar aqui vale na próxima vez que o jogo abrir.', 'The keys are kept in {0}. A change here applies the next time the game starts.', 'Las teclas se guardan en {0}. Un cambio aquí vale la próxima vez que se abra el juego.')
    MouseTitle    = @('Mouse', 'Mouse', 'Ratón')
    ChecksTitle   = @('Antes de jogar', 'Before you play', 'Antes de jugar')
    ChecksText    = @('O sixmoon conferiu o que deixa o jogo melhor neste PC e achou o que está abaixo. Resolva primeiro (cada item diz onde fica) ou jogue assim mesmo.', 'sixmoon checked what makes the game run better on this PC and found what is below. Sort it out first (each item says where) or play anyway.', 'sixmoon revisó lo que hace que el juego vaya mejor en este PC y encontró lo de abajo. Resuélvelo primero (cada punto dice dónde) o juega igual.')
    ChecksPlay    = @('Jogar mesmo assim', 'Play anyway', 'Jugar igual')
    ChecksCancel  = @('Cancelar e resolver', 'Cancel and sort it out', 'Cancelar y resolver')
    ChecksGo      = @('Ir para lá', 'Go there', 'Ir allí')
    ChecksWhere   = @('Onde: {0}', 'Where: {0}', 'Dónde: {0}')
    ChecksImportant = @('Importante', 'Important', 'Importante')
    ChecksTip     = @('Dica', 'Tip', 'Consejo')
    CkUpdate      = @('Versão nova do sixmoon disponível ({0}): correções e melhorias.', 'A new sixmoon version is out ({0}): fixes and improvements.', 'Hay una versión nueva de sixmoon ({0}): correcciones y mejoras.')
    CkUpdateWhere = @('Início > Atualizar agora', 'Home > Update now', 'Inicio > Actualizar ahora')
    CkPreload     = @('Os shaders ainda não foram pré-traduzidos: o jogo vai travar a primeira vez que cada efeito aparecer (uns 15 a 20 minutos, uma vez só).', 'The shaders are not preloaded yet: the game will stutter the first time each effect shows (about 15 to 20 minutes, once).', 'Los shaders aún no están pretraducidos: el juego se trabará la primera vez que aparezca cada efecto (unos 15 a 20 minutos, una sola vez).')
    CkPreloadWhere = @('Início > Pré-traduzir shaders', 'Home > Preload shaders', 'Inicio > Pretraducir shaders')
    CkCopy        = @('A sua cópia do jogo não é a versão que o sixmoon conhece (v1.0.2.1): pode não abrir ou ter erros.', 'Your copy of the game is not the build sixmoon knows (v1.0.2.1): it may not start or may have errors.', 'Tu copia del juego no es la versión que sixmoon conoce (v1.0.2.1): puede no abrir o tener errores.')
    CkCopyWhere   = @('Início > Sua cópia do jogo', 'Home > Your copy of the game', 'Inicio > Tu copia del juego')
    CkDownload    = @('Falta baixar: {0}.', 'Not downloaded yet: {0}.', 'Falta descargar: {0}.')
    CkDownloadWhere = @('Requisitos > Downloads', 'Requirements > Downloads', 'Requisitos > Descargas')
    CkMode        = @('Nenhum modo nem configuração recomendada escolhidos: o sixmoon pode estar com opções que não combinam com este PC.', 'No mode and no recommended settings picked: sixmoon may be on settings that do not suit this PC.', 'Ningún modo ni ajustes recomendados elegidos: sixmoon puede tener opciones que no van con este PC.')
    CkModeWhere   = @('Configurações > Modo (Equilibrado é o recomendado)', 'Settings > Mode (Balanced is the recommended one)', 'Ajustes > Modo (Equilibrado es el recomendado)')
    CkRam         = @('Este PC tem {0} GB de RAM e o sixmoon pede 32: ele já economiza memória sozinho, mas use o modo Desempenho e feche outros programas antes de jogar.', 'This PC has {0} GB of RAM and sixmoon asks for 32: it already saves memory by itself, but use the Performance mode and close other programs before playing.', 'Este PC tiene {0} GB de RAM y sixmoon pide 32: ya ahorra memoria solo, pero usa el modo Rendimiento y cierra otros programas antes de jugar.')
    CkRamWhere    = @('Configurações > Modo > Desempenho', 'Settings > Mode > Performance', 'Ajustes > Modo > Rendimiento')
    CkMods        = @('{0} mod(s) ligado(s): {1}. Confira na página de cada um se há versão nova, e desligue se o jogo der problema.', '{0} mod(s) on: {1}. Check each one''s page for a new version, and turn it off if the game misbehaves.', '{0} mod(s) activado(s): {1}. Mira en la página de cada uno si hay versión nueva, y desactívalo si el juego falla.')
    CkModsWhere   = @('Mods', 'Mods', 'Mods')
    CkKeys        = @('Mouse e teclado desligados: o jogo só vai aceitar controle.', 'Mouse and keyboard are off: the game will only take a pad.', 'Ratón y teclado desactivados: el juego solo aceptará mando.')
    CkKeysWhere   = @('Controles > Teclado e mouse', 'Controls > Mouse and keyboard', 'Controles > Teclado y ratón')
    NavMods       = @('Mods', 'Mods', 'Mods')
    NavNews       = @('Novidades', 'What''s new', 'Novedades')
    NavAchieve    = @('Conquistas', 'Achievements', 'Logros')
    NavCheats     = @('Cheats', 'Cheats', 'Trucos')
    CheatsText    = @('Os cheats ficam no F4 (ou no F1, aba Cheats), durante o jogo. Aqui você escolhe quais já começam ligados quando o jogo abrir.', 'The cheats are in F4 (or F1, Cheats tab), while playing. Here you pick which are already on when the game starts.', 'Los trucos están en F4 (o F1, pestaña Trucos), durante el juego. Aquí eliges cuáles ya empiezan activados al abrir el juego.')
    CheatsStart   = @('Ligados ao abrir o jogo', 'On when the game starts', 'Activados al abrir el juego')
    CheatsInGame  = @('O resto (teleporte, carros, armas, dinheiro, clima, hora, personagem e mais) fica só no F1, durante o jogo. Lá a aba começa trancada: aperte "Ativar cheats" para liberar.', 'The rest (teleport, cars, weapons, money, weather, time, character and more) is only in F1, while playing. There the tab starts locked: press "Turn on cheats" to unlock it.', 'El resto (teletransporte, coches, armas, dinero, clima, hora, personaje y más) está solo en F1, durante el juego. Allí la pestaña empieza bloqueada: pulsa "Activar trucos" para desbloquearla.')
    CheatsSaved   = @('Salvo: vale na próxima vez que o jogo abrir.', 'Saved: it applies the next time the game starts.', 'Guardado: vale la próxima vez que se abra el juego.')
    AchText       = @('As conquistas do jogo, marcadas quando você ganha. Ficam guardadas neste PC e numa cópia em Documentos\sixmoon saves: desinstalar o sixmoon não apaga nenhuma.', 'The game''s achievements, marked when you earn them. They are kept on this PC and in a copy in Documents\sixmoon saves: uninstalling sixmoon removes none of them.', 'Los logros del juego, marcados cuando los ganas. Se guardan en este PC y en una copia en Documentos\sixmoon saves: desinstalar sixmoon no borra ninguno.')
    AchTotals     = @('{0} de {1} ganhas  ·  {2} de {3} pontos', '{0} of {1} earned  ·  {2} of {3} points', '{0} de {1} ganados  ·  {2} de {3} puntos')
    AchGot        = @('Ganha em {0}', 'Earned on {0}', 'Ganado el {0}')
    AchNotYet     = @('Ainda não ganha', 'Not earned yet', 'Aún no ganado')
    AchNone       = @('A lista de conquistas não está neste PC.', 'The achievements list is not on this PC.', 'La lista de logros no está en este PC.')
    AchSecret     = @('SECRETA', 'SECRET', 'SECRETO')
    AchPlatinum   = @('PLATINA', 'PLATINUM', 'PLATINO')
    AchPoints     = @('{0} pontos', '{0} points', '{0} puntos')
    AchFolder     = @('Abrir a pasta da cópia', 'Open the copy''s folder', 'Abrir la carpeta de la copia')
    ModsText      = @('Mods são arquivos .dll que o sixmoon carrega ao abrir o jogo, da pasta de mods. Aqui você liga, desliga, adiciona ou tira cada um; vale na próxima vez que o jogo abrir.', 'Mods are .dll files sixmoon loads when the game starts, from the mods folder. Turn each one on or off, add or remove it here; it applies the next time the game starts.', 'Los mods son archivos .dll que sixmoon carga al abrir el juego, desde la carpeta de mods. Aquí activas, desactivas, añades o quitas cada uno; vale la próxima vez que se abra el juego.')
    ModsWarn      = @('Mods são feitos por outras pessoas: o sixmoon não confere o que eles fazem. Baixe só de quem você confia e passe o arquivo no VirusTotal antes. Use só no modo história. Com um mod ligado, as conquistas ficam desligadas e o save gravado fica sem conquistas.', 'Mods are made by other people: sixmoon does not check what they do. Download only from people you trust and scan the file on VirusTotal first. Use them in story mode only. With a mod on, achievements are off and the save written gives none.', 'Los mods los hacen otras personas: sixmoon no revisa lo que hacen. Descarga solo de quien confíes y pasa el archivo por VirusTotal antes. Úsalos solo en el modo historia. Con un mod activado, los logros quedan desactivados y la partida guardada ya no da logros.')
    ModsInstalled = @('Instalados', 'Installed', 'Instalados')
    ModsNone      = @('Nenhum mod na pasta.', 'No mods in the folder.', 'No hay mods en la carpeta.')
    ModsFolder    = @('Abrir a pasta de mods', 'Open the mods folder', 'Abrir la carpeta de mods')
    ModsAdd       = @('Adicionar um mod (.dll)', 'Add a mod (.dll)', 'Añadir un mod (.dll)')
    ModsAdded     = @('Mod adicionado. Vale na próxima vez que o jogo abrir.', 'Mod added. It applies the next time the game starts.', 'Mod añadido. Vale la próxima vez que se abra el juego.')
    ModOn         = @('Ligado', 'On', 'Activado')
    ModOff        = @('Desligado', 'Off', 'Desactivado')
    ModTurnOn     = @('Ligar', 'Turn on', 'Activar')
    ModTurnOff    = @('Desligar', 'Turn off', 'Desactivar')
    ModRemove     = @('Tirar', 'Remove', 'Quitar')
    ModRemoveAsk  = @('Tirar o mod {0}? Ele vai para a Lixeira.', 'Remove the mod {0}? It goes to the Recycle Bin.', '¿Quitar el mod {0}? Va a la Papelera.')
    ModsCommunity = @('Mods da comunidade', 'Community mods', 'Mods de la comunidad')
    ModsCommText  = @('Feitos por outras pessoas para a base do sixmoon (VIctory). O sixmoon não traz nem baixa nenhum: abra a página, leia e baixe você mesmo.', 'Made by other people for sixmoon''s base (VIctory). sixmoon carries and downloads none of them: open the page, read it and download it yourself.', 'Hechos por otras personas para la base de sixmoon (VIctory). sixmoon no trae ni descarga ninguno: abre la página, léela y descárgalo tú mismo.')
    ModPage       = @('Abrir a página', 'Open the page', 'Abrir la página')
    ModGhst       = @('Menu de trapaças no F4: personagem, veículo e armas. Quase tudo dele já está na aba Cheats do F1, sem baixar nada. É um .dll: baixe na página e use "Adicionar um mod".', 'A trainer menu on F4: the character, vehicles and weapons. Almost all of it is already in the F1 Cheats tab, with nothing to download. It is a .dll: download it from the page and use "Add a mod".', 'Menú de trucos en F4: personaje, vehículos y armas. Casi todo ya está en la pestaña Trucos del F1, sin descargar nada. Es un .dll: descárgalo de la página y usa "Añadir un mod".')
    ModMandy      = @('Menu de mods no F5. Vem como xinput1_4.dll, que vai ao lado do sixmoon.exe (não na pasta de mods).', 'A mod menu on F5. It comes as xinput1_4.dll, which goes beside sixmoon.exe (not in the mods folder).', 'Menú de mods en F5. Viene como xinput1_4.dll, que va junto a sixmoon.exe (no en la carpeta de mods).')
    ModHook       = @('Carregador de scripts .asi, para usar ou criar scripts. Avançado: feito para outro fork, pode precisar de ajustes.', 'A loader of .asi scripts, to use or make scripts. Advanced: made for another fork, it may need work.', 'Cargador de scripts .asi, para usar o crear scripts. Avanzado: hecho para otro fork, puede necesitar ajustes.')
    NewsText      = @('O que mudou em cada versão do sixmoon, no programa e no launcher.', 'What changed in each version of sixmoon, the program and the launcher.', 'Lo que cambió en cada versión de sixmoon, en el programa y en el launcher.')
    NewsAll       = @('Ver todas no GitHub', 'See them all on GitHub', 'Verlas todas en GitHub')
    NewsVersion   = @('Versão {0}', 'Version {0}', 'Versión {0}')
    NewsInstalled = @('instalada', 'installed', 'instalada')
    GitHub        = @('Página no GitHub', 'GitHub page', 'Página en GitHub')
    Discord       = @('Discord do sixmoon', 'sixmoon on Discord', 'Discord de sixmoon')
    DiscordText   = @('Bugs, dúvidas e sugestões: entre no Discord e fale direto com o srmoon. Mande print, vídeo e o log.', 'Bugs, questions and ideas: join the Discord and talk to srmoon directly. Send a picture, a video and the log.', 'Errores, dudas e ideas: entra en el Discord y habla directo con srmoon. Manda captura, video y el log.')
    Game          = @('Sua cópia do jogo', 'Your copy of the game', 'Tu copia del juego')
    NoGame        = @('Nenhuma cópia escolhida ainda.', 'No copy picked yet.', 'Ninguna copia elegida aún.')
    Change        = @('Escolher...', 'Pick...', 'Elegir...')
    Verified      = @('Cópia verificada: build {0}', 'Verified copy: build {0}', 'Copia verificada: build {0}')
    Unknown       = @('Cópia que o sixmoon não conhece: pode não funcionar.', 'A copy sixmoon does not know: it may not work.', 'Una copia que sixmoon no conoce: puede no funcionar.')
    PickGame      = @('Escolha o game_scarlett_master.exe do seu dump', 'Pick the game_scarlett_master.exe of your dump', 'Elige el game_scarlett_master.exe de tu dump')
    Shaders       = @('Shaders pré-traduzidos', 'Preloaded shaders', 'Shaders pretraducidos')
    ShadersDone   = @('Feito em {0}. Uma versão nova ou outro driver pode pedir de novo.', 'Done on {0}. A new version or another driver may ask again.', 'Hecho el {0}. Una versión nueva u otro driver puede pedirlo otra vez.')
    ShadersNever  = @('Ainda não: sem isso o jogo engasga quando algo aparece pela primeira vez.', 'Not yet: without it the game stutters when something shows for the first time.', 'Aún no: sin esto el juego da tirones cuando algo aparece por primera vez.')
    Preload       = @('Pré-traduzir shaders', 'Preload shaders', 'Pretraducir shaders')
    PreloadBusy   = @('Pré-traduzindo... (a janela de progresso mostra quanto falta)', 'Preloading... (the progress window shows the time left)', 'Pretraduciendo... (la ventana de progreso muestra cuánto falta)')
    RecTitle      = @('Configuração recomendada para este PC', 'Recommended settings for this PC', 'Ajustes recomendados para este PC')
    RecText       = @('O sixmoon leu o seu PC e sugere as configurações de melhor desempenho para ele.', 'sixmoon read your PC and suggests the best-performing settings for it.', 'sixmoon leyó tu PC y sugiere los ajustes de mejor rendimiento para él.')
    Apply         = @('Aplicar', 'Apply', 'Aplicar')
    NotNow        = @('Agora não', 'Not now', 'Ahora no')
    Applied       = @('Configuração recomendada aplicada.', 'Recommended settings applied.', 'Ajustes recomendados aplicados.')
    InstallTitle  = @('Instalar o sixmoon neste PC', 'Install sixmoon on this PC', 'Instalar sixmoon en este PC')
    InstallText   = @('Atalho no menu Iniciar (e na área de trabalho) e o sixmoon na lista de aplicativos do Windows, de onde dá para desinstalar. Saves e configurações ficam onde estão.', 'A shortcut in the Start menu (and on the desktop) and sixmoon in Windows'' list of apps, where it can be uninstalled. Saves and settings stay where they are.', 'Acceso directo en el menú Inicio (y en el escritorio) y sixmoon en la lista de aplicaciones de Windows, desde donde se puede desinstalar. Las partidas y los ajustes quedan donde están.')
    Install       = @('Instalar', 'Install', 'Instalar')
    Uninstall     = @('Desinstalar', 'Uninstall', 'Desinstalar')
    Installed     = @('Instalado em {0}', 'Installed in {0}', 'Instalado en {0}')
    DesktopToo    = @('Atalho na área de trabalho também', 'Desktop shortcut too', 'Acceso directo en el escritorio también')
    InstallDone   = @('Pronto! O sixmoon está no menu Iniciar e na lista de aplicativos. Abra por lá daqui pra frente.', 'Done! sixmoon is in the Start menu and the list of apps. Open it from there from now on.', '¡Listo! sixmoon está en el menú Inicio y en la lista de aplicaciones. Ábrelo desde ahí de ahora en adelante.')
    Wine          = @('Você está no Linux (Wine/Proton). O sixmoon é feito para Windows e pode não funcionar aqui.', 'You are on Linux (Wine/Proton). sixmoon is made for Windows and may not work here.', 'Estás en Linux (Wine/Proton). sixmoon está hecho para Windows y puede no funcionar aquí.')
    NotNvidia     = @('Placa de vídeo não suportada: o sixmoon só roda em placas NVIDIA', 'Graphics card not supported: sixmoon runs on NVIDIA cards only', 'Tarjeta gráfica no soportada: sixmoon solo funciona en tarjetas NVIDIA')
    NotNvidiaText = @('Esta placa é {0}. O sixmoon é feito e testado só em placas NVIDIA (GeForce RTX); placas AMD e Intel (Arc) não são otimizadas nem têm suporte, então o jogo não abre nelas.', 'This card is {0}. sixmoon is made and tested on NVIDIA cards only (GeForce RTX); AMD and Intel (Arc) cards are not optimised for or supported, so the game does not start on them.', 'Esta tarjeta es {0}. sixmoon se hace y se prueba solo en tarjetas NVIDIA (GeForce RTX); las tarjetas AMD e Intel (Arc) no están optimizadas ni tienen soporte, así que el juego no se abre en ellas.')
    FgNeedsDlss   = @('Precisa do DLSS ligado: sem o DLSS a geração de quadros fica desligada.', 'Needs DLSS on: without DLSS, frame generation stays off.', 'Necesita el DLSS activado: sin el DLSS la generación de cuadros queda desactivada.')
    Update        = @('Versão nova disponível: {0}', 'New version available: {0}', 'Nueva versión disponible: {0}')
    Download      = @('Baixar', 'Download', 'Descargar')
    ModeTitle     = @('Modo', 'Mode', 'Modo')
    ModeText      = @('Qualidade dá o máximo de imagem e Desempenho o máximo de fps, em qualquer PC; Equilibrado escolhe pelo seu PC. Desempenho máximo é o Desempenho sem a luz das partículas, por mais fps. Teste do Portwatch é o que o site pede para os testes: Series X, saída 4K com DLSS Qualidade (1440p por dentro), sem geração de quadros e sem a luz das partículas, por mais fps. Os cinco travam Imagem e Luz. O que dá velocidade fica sempre ligado em todos. Personalizado deixa mexer em tudo. Controles e Sistema ficam sempre livres.', 'Quality gives the most picture and Performance the most frame rate, on any PC; Balanced picks for your PC. Max performance is Performance without the particle light, for more fps. Portwatch test is what the site asks for its tests: Series X, 4K output with DLSS Quality (1440p inside), no frame generation and no particle light, for more fps. The five lock Picture and Light. Everything for speed is always on in all of them. Custom lets you change everything. Controls and System are always yours.', 'Calidad da la mejor imagen y Rendimiento los máximos fps, en cualquier PC; Equilibrado elige según tu PC. Rendimiento máximo es Rendimiento sin la luz de partículas, por más fps. Prueba de Portwatch es lo que el sitio pide para sus pruebas: Series X, salida 4K con DLSS Calidad (1440p por dentro), sin generación de fotogramas y sin la luz de partículas, por más fps. Los cinco bloquean Imagen y Luz. Todo lo que da velocidad queda siempre activado en todos. Personalizado te deja cambiarlo todo. Controles y Sistema siempre quedan libres.')
    ModeQuality   = @('Qualidade', 'Quality', 'Calidad')
    ModeBalanced  = @('Equilibrado', 'Balanced', 'Equilibrado')
    ModePerform   = @('Desempenho', 'Performance', 'Rendimiento')
    ModeMax       = @('Desempenho máximo', 'Max performance', 'Rendimiento máximo')
    ModePortwatch = @('Teste do Portwatch', 'Portwatch test', 'Prueba de Portwatch')
    ModeCustom    = @('Personalizado', 'Custom', 'Personalizado')
    ModeQualityAbout  = @('O máximo de imagem do sixmoon, em qualquer PC: saída 4K com DLAA, Series X. Pesado.', 'sixmoon''s best picture, on any PC: 4K output with DLAA, Series X. Heavy.', 'La mejor imagen de sixmoon, en cualquier PC: salida 4K con DLAA, Series X. Pesado.')
    ModeBalancedAbout = @('A configuração recomendada para este PC.', 'The settings recommended for this PC.', 'Los ajustes recomendados para este PC.')
    ModePerformAbout  = @('Tudo pelo fps, em qualquer PC: perfil Series S (540p por dentro), DLSS Desempenho e geração de quadros.', 'All for frame rate, on any PC: the Series S profile (540p inside), DLSS Performance and frame generation.', 'Todo por los fps, en cualquier PC: perfil Series S (540p por dentro), DLSS Rendimiento y generación de fotogramas.')
    ModePortwatchAbout = @('O que o site Portwatch pede para os testes: Series X, saída 4K com DLSS Qualidade (1440p por dentro), sem geração de quadros. Luz das partículas dentro de casa desligada, por mais fps.', 'What the Portwatch site asks for its tests: Series X, 4K output with DLSS Quality (1440p inside), no frame generation. Particle light indoors off, for more fps.', 'Lo que el sitio Portwatch pide para sus pruebas: Series X, salida 4K con DLSS Calidad (1440p por dentro), sin generación de fotogramas. Luz de partículas en interiores desactivada, por más fps.')
    ModeCustomAbout   = @('Você escolhe cada opção abaixo, por sua conta.', 'You pick every setting below, at your own risk.', 'Eliges cada ajuste abajo, por tu cuenta.')
    ModeQualityFps    = @('~11-23 fps nativo · ~45-90 na tela com 4x', '~11-23 fps native · ~45-90 shown with 4x', '~11-23 fps nativos · ~45-90 en pantalla con 4x')
    ModeBalancedFps   = @('~16-28 fps nativo · ~65-110 na tela com 4x', '~16-28 fps native · ~65-110 shown with 4x', '~16-28 fps nativos · ~65-110 en pantalla con 4x')
    ModeMaxAbout      = @('O Desempenho sem a luz das partículas dentro de casa: o máximo de fps. Fumaça e poeira dentro de casa podem ficar claras demais.', 'Performance without the particle light indoors: the most frame rate. Smoke and dust indoors may come out too bright.', 'Rendimiento sin la luz de partículas en interiores: el máximo de fps. El humo y el polvo en interiores pueden quedar demasiado claros.')
    ModeMaxFps        = @('uns 25% mais fps que o Desempenho', 'about 25% more fps than Performance', 'unos 25% más fps que Rendimiento')
    ModePerformFps    = @('~23-30 fps nativo · ~90-120 na tela com 4x', '~23-30 fps native · ~90-120 shown with 4x', '~23-30 fps nativos · ~90-120 en pantalla con 4x')
    ModePortwatchFps  = @('~15-23 fps nativo · sem geração de quadros', '~15-23 fps native · no frame generation', '~15-23 fps nativos · sin generación de fotogramas')
    ModeCustomFps     = @('depende do que você escolher', 'depends on what you pick', 'depende de lo que elijas')
    ModeMeasured  = @('fps medidos num PC com RTX 5090 e Ryzen 9 9950X3D, andando na cidade; em lugares cheios cai uns 3-4, e PCs mais fracos dão menos.', 'fps measured on a PC with an RTX 5090 and a Ryzen 9 9950X3D, walking in the city; crowded places take 3-4 off, and weaker PCs give less.', 'fps medidos en un PC con RTX 5090 y Ryzen 9 9950X3D, andando por la ciudad; en lugares llenos bajan unos 3-4, y los PC más débiles dan menos.')
    ModeUse       = @('Usar', 'Use', 'Usar')
    ModeInUse     = @('Em uso', 'In use', 'En uso')
    GuardConfirm  = @('Desligar a trava de memória?`n`nUse só se o jogo fica em tela preta a 1 fps logo ao abrir. Isso acontece quando o Windows está sem memória reservada livre: feche antes os programas pesados (navegador com muitas abas, outros jogos, launchers).`n`nCom a trava desligada o jogo não espera mais, mas pode fechar sozinho se a memória acabar de verdade. Para voltar, ligue de novo aqui.', 'Turn the memory guard off?`n`nUse it only if the game stays on a black screen at 1 fps right after opening. That happens when Windows is short of free committed memory: close heavy programs first (a browser with many tabs, other games, launchers).`n`nWith the guard off the game no longer waits, but it may close by itself if memory really runs out. To go back, turn it on again here.', '¿Desactivar el seguro de memoria?`n`nÚselo solo si el juego queda en pantalla negra a 1 fps al abrir. Eso pasa cuando Windows no tiene memoria reservada libre: cierre antes los programas pesados (navegador con muchas pestañas, otros juegos, launchers).`n`nCon el seguro desactivado el juego ya no espera, pero puede cerrarse solo si la memoria se acaba de verdad. Para volver, actívelo de nuevo aquí.')
    Standard      = @('padrão', 'default', 'predeterminado')
    ModeLocked    = @('Travado pelo modo {0}. Para mexer, escolha Personalizado.', 'Locked by the {0} mode. To change it, pick Custom.', 'Bloqueado por el modo {0}. Para cambiarlo, elige Personalizado.')
    UpdateNow     = @('Atualizar agora', 'Update now', 'Actualizar ahora')
    UpdateText    = @('O sixmoon fecha, baixa a versão nova do GitHub, troca o programa e abre de novo. Saves, configurações e teclas ficam como estão.', 'sixmoon closes, downloads the new version from GitHub, replaces the program and opens again. Saves, settings and keys stay as they are.', 'sixmoon se cierra, descarga la versión nueva de GitHub, cambia el programa y se abre de nuevo. Las partidas, los ajustes y las teclas quedan como están.')
    WhatsNew      = @('Ver novidades', 'See what is new', 'Ver novedades')
    Restore       = @('Voltar aos padrões', 'Reset to defaults', 'Volver a los predeterminados')
    RestoreAsk    = @('Apagar todas as configurações e voltar aos padrões?', 'Erase every setting and go back to the defaults?', '¿Borrar todos los ajustes y volver a los predeterminados?')
    ApplyRec      = @('Aplicar recomendado', 'Apply recommended', 'Aplicar recomendado')
    SavedNext     = @('Salvo. Vale na próxima vez que o jogo abrir.', 'Saved. Applies the next time the game starts.', 'Guardado. Vale la próxima vez que abra el juego.')
    KeysOff       = @('Ligue "Teclado e mouse" acima para trocar as teclas e a sensibilidade do mouse.', 'Turn "Mouse and keyboard" on above to change the keys and the mouse sensitivity.', 'Activa "Teclado y ratón" arriba para cambiar las teclas y la sensibilidad del ratón.')
    KeysTitle     = @('Teclas', 'Keys', 'Teclas')
    PressKey      = @('Aperte uma tecla...', 'Press a key...', 'Pulsa una tecla...')
    KeysHelp      = @('Clique numa tecla e aperte a nova (ou um botão do mouse). Esc cancela.', 'Click a key and press the new one (or a mouse button). Esc cancels.', 'Haz clic en una tecla y pulsa la nueva (o un botón del ratón). Esc cancela.')
    KeysReset     = @('Teclas padrão', 'Default keys', 'Teclas predeterminadas')
    Sens          = @('Sensibilidade do mouse', 'Mouse sensitivity', 'Sensibilidad del ratón')
    SavesTitle    = @('Seus saves', 'Your saves', 'Tus partidas')
    Export        = @('Fazer cópia do save agora', 'Back up the save now', 'Copiar la partida ahora')
    Exported      = @('Cópia feita em {0}', 'Backed up to {0}', 'Copia hecha en {0}')
    NoSave        = @('Ainda não há save para copiar.', 'No save to back up yet.', 'Aún no hay partida para copiar.')
    OpenSaves     = @('Abrir pasta do save', 'Open the save folder', 'Abrir la carpeta de la partida')
    OpenExports   = @('Abrir pasta das cópias', 'Open the backups folder', 'Abrir la carpeta de las copias')
    AutoBackup    = @('Fazer uma cópia do save toda vez antes de jogar (guarda as 10 últimas)', 'Back up the save every time before playing (keeps the last 10)', 'Copiar la partida cada vez antes de jugar (guarda las 10 últimas)')
    Backups       = @('Cópias guardadas', 'Kept backups', 'Copias guardadas')
    Import        = @('Usar esta', 'Use this one', 'Usar esta')
    ImportAsk     = @('Trocar o save atual por esta cópia? O save atual é guardado antes numa cópia "antes-de-importar".', 'Replace the current save with this backup? The current one is kept first in an "antes-de-importar" backup.', '¿Cambiar la partida actual por esta copia? La actual se guarda antes en una copia "antes-de-importar".')
    ImportDone    = @('Save trocado. Vale quando o jogo abrir.', 'Save replaced. It is used when the game starts.', 'Partida cambiada. Vale cuando abra el juego.')
    CloseGame     = @('Feche o jogo antes.', 'Close the game first.', 'Cierra el juego antes.')
    ReqTitle      = @('O que o seu PC precisa', 'What your PC needs', 'Lo que tu PC necesita')
    ReqWindows    = @('Windows 10 ou 11 de 64 bits', 'Windows 10 or 11, 64-bit', 'Windows 10 u 11 de 64 bits')
    ReqGpu        = @('Placa de vídeo com DirectX 12 (shader model 6.6): NVIDIA RTX recomendada', 'A DirectX 12 graphics card (shader model 6.6): NVIDIA RTX recommended', 'Tarjeta gráfica con DirectX 12 (shader model 6.6): NVIDIA RTX recomendada')
    ReqRam        = @('16 GB de RAM no mínimo, 32 GB recomendados', '16 GB of RAM at least, 32 GB recommended', '16 GB de RAM como mínimo, 32 GB recomendados')
    ReqDump       = @('O seu próprio dump do jogo (não vem com o sixmoon)', 'Your own dump of the game (not included with sixmoon)', 'Tu propio dump del juego (no viene con sixmoon)')
    ThisPc        = @('Este PC: {0} · {1} GB de RAM · {2} ({3} GB)', 'This PC: {0} · {1} GB of RAM · {2} ({3} GB)', 'Este PC: {0} · {1} GB de RAM · {2} ({3} GB)')
    DlTitle       = @('Downloads opcionais', 'Optional downloads', 'Descargas opcionales')
    DlDlss        = @('NVIDIA DLSS e geração de quadros (Streamline)', 'NVIDIA DLSS and frame generation (Streamline)', 'NVIDIA DLSS y generación de fotogramas (Streamline)')
    DlDlssAbout   = @('Arquivos da NVIDIA, da licença dela, do GitHub da NVIDIA (~70 MB). Placas RTX.', 'NVIDIA''s files, under its licence, from NVIDIA''s GitHub (~70 MB). RTX cards.', 'Archivos de NVIDIA, bajo su licencia, del GitHub de NVIDIA (~70 MB). Tarjetas RTX.')
    DlD3d         = @('Direct3D 12 novo da Microsoft (Agility SDK)', 'Microsoft''s newer Direct3D 12 (Agility SDK)', 'Direct3D 12 nuevo de Microsoft (Agility SDK)')
    DlD3dAbout    = @('Da Microsoft, do nuget.org (~22 MB). O Windows 10 precisa dele.', 'Microsoft''s, from nuget.org (~22 MB). Windows 10 needs it.', 'De Microsoft, de nuget.org (~22 MB). Windows 10 lo necesita.')
    DlMfg         = @('MFG Unlocker (mod de outra pessoa)', 'MFG Unlocker (someone else''s mod)', 'MFG Unlocker (mod de otra persona)')
    DlCheats      = @('Listas e dados dos cheats (F4)', 'Cheat lists and data (F4)', 'Listas y datos de los trucos (F4)')
    DlCheatsAbout = @('Carros, armas, personagens e o que os cheats precisam. O sixmoon monta neste PC a partir do código aberto do GHST Trainer, no GitHub (~0,5 MB).', 'Cars, weapons, characters and what the cheats need. sixmoon makes them on this PC from GHST Trainer''s open source, on GitHub (~0.5 MB).', 'Coches, armas, personajes y lo que necesitan los trucos. sixmoon los arma en este PC desde el código abierto de GHST Trainer, en GitHub (~0,5 MB).')
    DlFailed      = @('O download não deu certo. Veja a internet e tente de novo.', 'The download did not work. Check the internet and try again.', 'La descarga no funcionó. Revisa internet e inténtalo de nuevo.')
    DlMfgAbout    = @('Geração de quadros DLSS nas RTX 20 e 30. A NVIDIA não dá suporte (~5 MB).', 'DLSS frame generation on RTX 20 and 30 cards. NVIDIA does not support it (~5 MB).', 'Generación de fotogramas DLSS en RTX 20 y 30. NVIDIA no lo soporta (~5 MB).')
    Have          = @('Instalado', 'Installed', 'Instalado')
    Missing       = @('Não baixado', 'Not downloaded', 'No descargado')
    Wanted        = @('Recomendado para este PC', 'Recommended for this PC', 'Recomendado para este PC')
    Downloading   = @('Baixando...', 'Downloading...', 'Descargando...')
    ToolsTitle    = @('Ferramentas', 'Tools', 'Herramientas')
    ClearCache    = @('Limpar shaders traduzidos', 'Clear translated shaders', 'Borrar shaders traducidos')
    ClearAsk      = @('Apagar os shaders e pipelines guardados? Saves e configurações ficam. Depois é bom pré-traduzir de novo.', 'Delete the stored shaders and pipelines? Saves and settings stay. A new preload is a good idea afterwards.', '¿Borrar los shaders y pipelines guardados? Partidas y ajustes quedan. Después conviene pretraducir de nuevo.')
    Cleared       = @('Shaders apagados.', 'Shaders cleared.', 'Shaders borrados.')
    OpenLogs      = @('Abrir logs (para relatar um bug)', 'Open the logs (for a bug report)', 'Abrir los logs (para informar un error)')
    Report        = @('Relatar um bug', 'Report a bug', 'Informar un error')
    ShowConsole   = @('Mostrar as janelas de comandos (para quem quer ver o que acontece por dentro)', 'Show the command windows (to see what happens inside)', 'Mostrar las ventanas de comandos (para ver qué pasa por dentro)')
    Language      = @('Idioma do launcher e do menu F1', 'Language of the launcher and the F1 menu', 'Idioma del launcher y del menú F1')
    Auto          = @('Automático (o do Windows)', 'Automatic (Windows'')', 'Automático (el de Windows)')
    Shortcut      = @('Criar atalho na área de trabalho', 'Make a desktop shortcut', 'Crear acceso directo en el escritorio')
    ShortcutMenu  = @('Criar atalho no menu Iniciar', 'Make a Start menu shortcut', 'Crear acceso directo en el menú Inicio')
    PlayLinks     = @('Jogar direto, sem o launcher', 'Play straight away, without the launcher', 'Jugar directo, sin el launcher')
    PlayLinksText = @('Atalhos que abrem o jogo na hora, com as configurações que você salvou aqui (o mesmo que "sixmoon.exe play"). Não fazem o backup automático do save antes de jogar.', 'Shortcuts that open the game at once, with the settings you saved here (the same as "sixmoon.exe play"). They do not make the automatic save backup before playing.', 'Accesos directos que abren el juego al instante, con los ajustes que guardaste aquí (lo mismo que "sixmoon.exe play"). No hacen la copia automática de la partida antes de jugar.')
    PlayLinksLater = @('Disponível depois de pré-traduzir os shaders (na Início ou aqui em cima).', 'There once the shaders are preloaded (on Home or above here).', 'Disponible después de pretraducir los shaders (en Inicio o aquí arriba).')
    PlayLinkName  = @('sixmoon - jogar direto', 'sixmoon - play now', 'sixmoon - jugar directo')
    ShortcutDone  = @('Atalho criado.', 'Shortcut made.', 'Acceso directo creado.')
    AboutText     = @('O sixmoon roda o executável do próprio jogo do seu dump de Xbox Series direto no Windows, sem emular processador: os pedidos do console viram os do Windows e os shaders da placa do console são traduzidos para a do PC. Código aberto (GPL-3.0). Nada do jogo vem junto: você usa a sua cópia.', 'sixmoon runs the game''s own executable from your Xbox Series dump straight on Windows, with no CPU emulation: the console''s calls become Windows'' and the console GPU''s shaders are translated for the PC''s. Open source (GPL-3.0). Nothing of the game comes with it: you use your own copy.', 'sixmoon ejecuta el ejecutable del propio juego de tu dump de Xbox Series directamente en Windows, sin emular el procesador: las llamadas de la consola se vuelven las de Windows y los shaders de la GPU de la consola se traducen a la del PC. Código abierto (GPL-3.0). Nada del juego viene incluido: usas tu propia copia.')
    Credits       = @('Feito por srmoon. Base: foxhound / VIctory e seus colaboradores (GPL-3.0). Melhorias de shaders e opções de luz vindas do Darner (TrustNo1 e colaboradores, GPL-3.0).', 'Made by srmoon. Based on foxhound / VIctory and their contributors (GPL-3.0). Shader improvements and light options from Darner (TrustNo1 and contributors, GPL-3.0).', 'Hecho por srmoon. Basado en foxhound / VIctory y sus colaboradores (GPL-3.0). Mejoras de shaders y opciones de luz de Darner (TrustNo1 y colaboradores, GPL-3.0).')
    Version       = @('Versão {0}', 'Version {0}', 'Versión {0}')
    Releases      = @('Versões e novidades', 'Releases and news', 'Versiones y novedades')
    GameClosed    = @('O jogo fechou com um erro (código {0}). Os logs mostram o motivo.', 'The game closed with an error (code {0}). The logs say why.', 'El juego se cerró con un error (código {0}). Los logs dicen por qué.')
    SendLog       = @('Enviar log para o srmoon', 'Send the log to srmoon', 'Enviar el log a srmoon')
    RepTitle      = @('Enviar log para o srmoon', 'Send the log to srmoon', 'Enviar el log a srmoon')
    RepCrash      = @('O jogo fechou com um erro (código {0}).', 'The game closed with an error (code {0}).', 'El juego se cerró con un error (código {0}).')
    RepIntro      = @('Mandar o log ajuda a achar e corrigir o problema. Você escolhe: nada sai do seu PC sem você clicar em Enviar.', 'Sending the log helps find and fix the problem. Your call: nothing leaves your PC until you click Send.', 'Enviar el log ayuda a encontrar y corregir el problema. Tú decides: nada sale de tu PC hasta que hagas clic en Enviar.')
    RepWhy        = @('O QUE PROVAVELMENTE ACONTECEU', 'WHAT MOST LIKELY HAPPENED', 'LO QUE PROBABLEMENTE PASÓ')
    RepUnknown    = @('O log não diz claramente o motivo. Mandando o log, o srmoon consegue ver o que houve.', 'The log does not say clearly why. With the log, srmoon can see what happened.', 'El log no dice claramente el motivo. Con el log, srmoon puede ver qué pasó.')
    CauseGpu      = @('A placa de vídeo parou de responder (o driver reiniciou ela). Atualize o driver da placa, tire overclock se tiver e, se acontecer de novo, mande o log.', 'The graphics card stopped responding (the driver reset it). Update the card''s driver, remove any overclock and, if it happens again, send the log.', 'La tarjeta gráfica dejó de responder (el driver la reinició). Actualiza el driver de la tarjeta, quita el overclock si tienes y, si vuelve a pasar, envía el log.')
    CauseCommit   = @('O Windows ficou sem memória livre. Feche programas pesados antes de jogar (navegador com muitas abas, outros jogos) e aumente a memória virtual do Windows.', 'Windows ran out of free memory. Close heavy programs before playing (a browser with many tabs, other games) and make Windows'' virtual memory bigger.', 'Windows se quedó sin memoria libre. Cierra programas pesados antes de jugar (navegador con muchas pestañas, otros juegos) y aumenta la memoria virtual de Windows.')
    CauseRam      = @('A memória RAM encheu e o Windows passou a usar o disco no lugar. Feche programas pesados e ligue o Resizable BAR na BIOS (o sixmoon já economiza memória sozinho e põe cópias na placa de vídeo com ele).', 'The RAM filled up and Windows used the disk in its place. Close heavy programs and turn Resizable BAR on in the BIOS (sixmoon already saves memory by itself and puts copies on the graphics card with it).', 'La RAM se llenó y Windows usó el disco en su lugar. Cierra programas pesados y activa Resizable BAR en la BIOS (sixmoon ya ahorra memoria solo y pone copias en la tarjeta gráfica con él).')
    CauseCard     = @('Outros programas estavam usando muita memória da placa de vídeo (OBS, navegador, Discord com vídeo). Feche o que não precisa enquanto joga.', 'Other programs were using a lot of the graphics card''s memory (OBS, a browser, Discord with video). Close what you don''t need while you play.', 'Otros programas usaban mucha memoria de la tarjeta gráfica (OBS, navegador, Discord con video). Cierra lo que no necesites mientras juegas.')
    RepWhat       = @('O QUE VAI JUNTO', 'WHAT IS SENT', 'QUÉ SE ENVÍA')
    RepWhat1      = @('O log da última vez que o jogo rodou: o que o sixmoon fez, a placa de vídeo, a memória e a versão do Windows.', 'The log of the last time the game ran: what sixmoon did, the graphics card, the memory and the Windows version.', 'El log de la última vez que se ejecutó el juego: qué hizo sixmoon, la tarjeta gráfica, la memoria y la versión de Windows.')
    RepWhat2      = @('Seu nome de usuário do Windows e o nome do PC são tirados do log antes de sair.', 'Your Windows user name and the PC''s name are taken out of the log before it leaves.', 'Tu nombre de usuario de Windows y el nombre del PC se quitan del log antes de salir.')
    RepWhat3      = @('Só o que você escrever abaixo vai junto. Seus saves e arquivos não.', 'Only what you write below goes with it. Not your saves or files.', 'Solo lo que escribas abajo va con él. Tus partidas y archivos no.')
    RepNote       = @('O que aconteceu? (opcional)', 'What happened? (optional)', '¿Qué pasó? (opcional)')
    RepContact    = @('Seu nome no Discord, para o srmoon saber de quem é o log e te responder', 'Your Discord name, so srmoon knows whose log it is and can answer you', 'Tu nombre en Discord, para que srmoon sepa de quién es el log y pueda responderte')
    RepNeedName   = @('Escreva seu nome no Discord para enviar o log.', 'Write your Discord name to send the log.', 'Escribe tu nombre en Discord para enviar el log.')
    RepSend       = @('Enviar log', 'Send the log', 'Enviar el log')
    RepSave       = @('Salvar o log na área de trabalho', 'Save the log on the desktop', 'Guardar el log en el escritorio')
    RepSaveText   = @('Isso salva o log já limpo na sua área de trabalho. Depois mande o arquivo no Discord do sixmoon.', 'This saves the cleaned log on your desktop. Then send the file on the sixmoon Discord.', 'Esto guarda el log ya limpio en tu escritorio. Luego envía el archivo en el Discord de sixmoon.')
    RepLater      = @('Agora não', 'Not now', 'Ahora no')
    RepWorking    = @('Preparando e enviando o log...', 'Getting the log ready and sending it...', 'Preparando y enviando el log...')
    RepSaving     = @('Preparando o log...', 'Getting the log ready...', 'Preparando el log...')
    RepSent       = @('Enviado! Obrigado. Código do envio: {0} (se for falar com o srmoon, diga esse código).', 'Sent! Thank you. Report code: {0} (say it if you talk to srmoon).', '¡Enviado! Gracias. Código del envío: {0} (dilo si hablas con srmoon).')
    RepFailed     = @('Não deu para enviar ({0}). O log foi salvo na área de trabalho: mande o arquivo no Discord do sixmoon.', 'It could not be sent ({0}). The log was saved on the desktop: send the file on the sixmoon Discord.', 'No se pudo enviar ({0}). El log se guardó en el escritorio: envía el archivo en el Discord de sixmoon.')
    RepSaved      = @('Salvo na área de trabalho: {0}. Mande esse arquivo no Discord do sixmoon.', 'Saved on the desktop: {0}. Send that file on the sixmoon Discord.', 'Guardado en el escritorio: {0}. Envía ese archivo en el Discord de sixmoon.')
    RepNoNet      = @('sem conexão com a internet', 'no internet connection', 'sin conexión a internet')
    RepNoLog      = @('Ainda não há log: jogue uma vez primeiro.', 'There is no log yet: play once first.', 'Aún no hay log: juega una vez primero.')
    RepWhen       = @('Log de {0}', 'Log of {0}', 'Log del {0}')
    Yes           = @('Sim', 'Yes', 'Sí')
    No            = @('Não', 'No', 'No')
}
function Tx([string]$Key) { return $Words[$Key][$Lang] }

# ---------------------------------------------------------------- window -------------------------

[xml]$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="sixmoon" Width="1180" Height="760" MinWidth="980" MinHeight="620"
        WindowStartupLocation="CenterScreen" Background="#0E0B1A" Foreground="#EDE7FF"
        FontFamily="Segoe UI" FontSize="14" UseLayoutRounding="True">
  <WindowChrome.WindowChrome>
    <WindowChrome CaptionHeight="38" ResizeBorderThickness="6" GlassFrameThickness="0" CornerRadius="0" UseAeroCaptionButtons="False"/>
  </WindowChrome.WindowChrome>
  <Window.Resources>
    <Style x:Key="Cap" TargetType="Button">
      <Setter Property="Foreground" Value="#CFC5F0"/>
      <Setter Property="FontFamily" Value="Segoe MDL2 Assets"/>
      <Setter Property="FontSize" Value="10"/>
      <Setter Property="WindowChrome.IsHitTestVisibleInChrome" Value="True"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="b" Background="#00000000" Width="46" Height="38">
              <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Background" Value="#251E44"/></Trigger>
              <Trigger Property="IsPressed" Value="True"><Setter TargetName="b" Property="Background" Value="#33285C"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style x:Key="CapClose" TargetType="Button" BasedOn="{StaticResource Cap}">
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="b" Background="#00000000" Width="46" Height="38">
              <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Background" Value="#E11D48"/><Setter Property="Foreground" Value="#FFFFFF"/></Trigger>
              <Trigger Property="IsPressed" Value="True"><Setter TargetName="b" Property="Background" Value="#BE123C"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <SolidColorBrush x:Key="Card" Color="#1A1530"/>
    <SolidColorBrush x:Key="Line" Color="#2E2650"/>
    <SolidColorBrush x:Key="Dim" Color="#A79CC9"/>
    <SolidColorBrush x:Key="Pink" Color="#F472B6"/>
    <LinearGradientBrush x:Key="PinkGrad" StartPoint="0,0" EndPoint="1,1">
      <GradientStop Color="#F9A8D4" Offset="0"/>
      <GradientStop Color="#EC4899" Offset="1"/>
    </LinearGradientBrush>
    <Style x:Key="Nav" TargetType="Button">
      <Setter Property="Foreground" Value="#CFC5F0"/>
      <Setter Property="FontSize" Value="15"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="b" Background="Transparent" CornerRadius="10" Padding="16,10" Margin="10,2">
              <ContentPresenter HorizontalAlignment="Left" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Background" Value="#251E44"/></Trigger>
              <Trigger Property="Tag" Value="on"><Setter TargetName="b" Property="Background" Value="#33285C"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style x:Key="Btn" TargetType="Button">
      <Setter Property="Foreground" Value="#EDE7FF"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Margin" Value="0,0,10,0"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="b" Background="#2A2248" BorderBrush="#3D3370" BorderThickness="1" CornerRadius="9" Padding="16,8">
              <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Background" Value="#382D62"/></Trigger>
              <Trigger Property="IsEnabled" Value="False"><Setter TargetName="b" Property="Opacity" Value="0.45"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style x:Key="Primary" TargetType="Button">
      <Setter Property="Foreground" Value="#2A0A1E"/>
      <Setter Property="FontWeight" Value="Bold"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="b" Background="{StaticResource PinkGrad}" CornerRadius="14" Padding="34,14">
              <Border.Effect><DropShadowEffect Color="#EC4899" BlurRadius="28" ShadowDepth="0" Opacity="0.55"/></Border.Effect>
              <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Opacity" Value="0.9"/></Trigger>
              <Trigger Property="IsEnabled" Value="False"><Setter TargetName="b" Property="Opacity" Value="0.5"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style x:Key="Arrow" TargetType="Button">
      <Setter Property="Foreground" Value="#F9A8D4"/>
      <Setter Property="FontSize" Value="16"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="b" Background="#241D40" CornerRadius="7" Width="30" Height="30">
              <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Background" Value="#3A2F66"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style TargetType="CheckBox">
      <Setter Property="Foreground" Value="#EDE7FF"/>
      <Setter Property="Margin" Value="0,6"/>
    </Style>
  </Window.Resources>
  <Grid x:Name="Root">
    <Grid.ColumnDefinitions>
      <ColumnDefinition Width="240"/>
      <ColumnDefinition Width="*"/>
    </Grid.ColumnDefinitions>
    <Border Grid.Column="0" Background="#130F24" BorderBrush="#221B3D" BorderThickness="0,0,1,0">
      <DockPanel LastChildFill="False">
        <StackPanel DockPanel.Dock="Top" Margin="0,22,0,10">
          <Image x:Name="Logo" Height="46" Margin="22,0,22,22" HorizontalAlignment="Left"/>
          <Button x:Name="NavHome" Style="{StaticResource Nav}"/>
          <Button x:Name="NavSettings" Style="{StaticResource Nav}"/>
          <Button x:Name="NavControls" Style="{StaticResource Nav}"/>
          <Button x:Name="NavSaves" Style="{StaticResource Nav}"/>
          <Button x:Name="NavRequire" Style="{StaticResource Nav}"/>
          <Button x:Name="NavTools" Style="{StaticResource Nav}"/>
          <Button x:Name="NavMods" Style="{StaticResource Nav}"/>
          <Button x:Name="NavAchieve" Style="{StaticResource Nav}"/>
          <Button x:Name="NavCheats" Style="{StaticResource Nav}"/>
          <Button x:Name="NavNews" Style="{StaticResource Nav}"/>
          <Button x:Name="NavAbout" Style="{StaticResource Nav}"/>
        </StackPanel>
        <StackPanel DockPanel.Dock="Bottom" Margin="22,10,22,20">
          <TextBlock x:Name="GitHubLink" Foreground="#F9A8D4" Cursor="Hand" TextDecorations="Underline" Margin="0,0,0,6"/>
          <TextBlock x:Name="VersionText" Foreground="#7E73A6" FontSize="12"/>
        </StackPanel>
      </DockPanel>
    </Border>
    <Grid Grid.Column="1">
      <Grid.RowDefinitions>
        <RowDefinition Height="38"/>
        <RowDefinition Height="*"/>
      </Grid.RowDefinitions>
      <StackPanel Grid.Row="0" Orientation="Horizontal" HorizontalAlignment="Right" VerticalAlignment="Top">
        <Button x:Name="CapMin" Style="{StaticResource Cap}" Content="&#xE921;"/>
        <Button x:Name="CapMax" Style="{StaticResource Cap}" Content="&#xE922;"/>
        <Button x:Name="CapClose" Style="{StaticResource CapClose}" Content="&#xE8BB;"/>
      </StackPanel>
      <ScrollViewer x:Name="Scroll" Grid.Row="1" VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
        <StackPanel x:Name="Page" Margin="34,2,34,34"/>
      </ScrollViewer>
      <Border x:Name="Toast" Grid.Row="1" VerticalAlignment="Bottom" HorizontalAlignment="Center" Margin="0,0,0,24" Padding="18,10" CornerRadius="10" Background="#EC4899" Visibility="Collapsed">
        <TextBlock x:Name="ToastText" Foreground="#2A0A1E" FontWeight="SemiBold" TextWrapping="Wrap" MaxWidth="700"/>
      </Border>
    </Grid>
  </Grid>
</Window>
'@

$reader = New-Object System.Xml.XmlNodeReader $xaml
$Win = [Windows.Markup.XamlReader]::Load($reader)
function Find([string]$Name) { return $Win.FindName($Name) }
$Page = Find 'Page'

# No title bar of Windows' (white, 1.2.2): the window draws its own (WindowChrome above, the
# buttons at the top right), and Windows still moves, sizes and snaps it. What Windows draws
# around it is in the launcher's colours: on Windows 11 a round-cornered (DWMWA_WINDOW_CORNER_
# PREFERENCE 33) dark purple border (DWMWA_BORDER_COLOR 34), and for the moment the frame shows
# while it is drawn the caption's colours (35, 36) and dark mode (20, Windows 10 since 20H1).
# Older Windows ignores what it does not know.
try {
    Add-Type -Namespace Sixmoon -Name Dwm -ErrorAction Stop -MemberDefinition '[System.Runtime.InteropServices.DllImport("dwmapi.dll")] public static extern int DwmSetWindowAttribute(System.IntPtr window, int attribute, ref int value, int size);'
} catch {}
function Set-DarkTitle($Window) {
    try {
        $handle = (New-Object Windows.Interop.WindowInteropHelper $Window).EnsureHandle()
        $dark = 1; $round = 2; $border = 0x0050262E; $caption = 0x001A0B0E; $text = 0x00FFE7ED   # COLORREF 0x00BBGGRR: #2E2650, #0E0B1A, #EDE7FF
        [void][Sixmoon.Dwm]::DwmSetWindowAttribute($handle, 20, [ref]$dark, 4)
        [void][Sixmoon.Dwm]::DwmSetWindowAttribute($handle, 33, [ref]$round, 4)
        [void][Sixmoon.Dwm]::DwmSetWindowAttribute($handle, 34, [ref]$border, 4)
        [void][Sixmoon.Dwm]::DwmSetWindowAttribute($handle, 35, [ref]$caption, 4)
        [void][Sixmoon.Dwm]::DwmSetWindowAttribute($handle, 36, [ref]$text, 4)
    } catch {}
}
Set-DarkTitle $Win

# The window belongs to Windows PowerShell, so the Windows 11 taskbar (and Alt+Tab) showed
# PowerShell's icon and grouped the launcher with any other PowerShell window, whatever icon the
# window set (1.3.2). The window's own property store gives it an app identity of its own, with
# sixmoon.exe's icon, name and relaunch command, as an app hosted by another program does
# (SHGetPropertyStoreForWindow, PKEY_AppUserModel_*: the relaunch keys before the ID).
try {
    Add-Type -ErrorAction Stop -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace Sixmoon {
    [StructLayout(LayoutKind.Sequential, Pack = 4)]
    public struct PropKey { public Guid Fmtid; public uint Pid; }
    [StructLayout(LayoutKind.Explicit, Size = 24)]
    public struct PropVar { [FieldOffset(0)] public ushort Vt; [FieldOffset(8)] public IntPtr Ptr; }
    [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface IPropStore {
        int GetCount(out uint count);
        int GetAt(uint index, out PropKey key);
        int GetValue(ref PropKey key, out PropVar value);
        int SetValue(ref PropKey key, ref PropVar value);
        int Commit();
    }
    public static class Taskbar {
        [DllImport("shell32.dll")]
        static extern int SHGetPropertyStoreForWindow(IntPtr window, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out IPropStore store);
        static readonly Guid AppModel = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3");
        static void Put(IPropStore store, uint pid, string text) {
            PropKey key = new PropKey(); key.Fmtid = AppModel; key.Pid = pid;
            PropVar value = new PropVar(); value.Vt = 31; value.Ptr = Marshal.StringToCoTaskMemUni(text);
            try { store.SetValue(ref key, ref value); } finally { Marshal.FreeCoTaskMem(value.Ptr); }
        }
        public static void Identify(IntPtr window, string id, string exe, string name) {
            Guid iid = typeof(IPropStore).GUID;
            IPropStore store;
            if (SHGetPropertyStoreForWindow(window, ref iid, out store) != 0 || store == null) return;
            try {
                Put(store, 2, "\"" + exe + "\"");
                Put(store, 3, exe + ",0");
                Put(store, 4, name);
                Put(store, 5, id);
                store.Commit();
            } finally { Marshal.ReleaseComObject(store); }
        }
    }
}
'@
} catch {}
try {
    [Sixmoon.Taskbar]::Identify((New-Object Windows.Interop.WindowInteropHelper $Win).EnsureHandle(), 'srmoon.sixmoon.launcher', $Exe, 'sixmoon')
} catch {}
(Find 'CapMin').Add_Click({ $Win.WindowState = 'Minimized' })
(Find 'CapMax').Add_Click({ if ($Win.WindowState -eq 'Maximized') { $Win.WindowState = 'Normal' } else { $Win.WindowState = 'Maximized' } })
(Find 'CapClose').Add_Click({ $Win.Close() })
# Maximized, Windows puts the frame it no longer draws past the screen's edges: the window's
# content is pulled in by as much, so nothing of it is cut off.
$Win.Add_StateChanged({
    $max = $Win.WindowState -eq 'Maximized'
    $edge = [Windows.SystemParameters]::WindowResizeBorderThickness
    $pad = 4
    if ($max) { (Find 'Root').Margin = New-Object Windows.Thickness ($edge.Left + $pad), ($edge.Top + $pad), ($edge.Right + $pad), ($edge.Bottom + $pad) } else { (Find 'Root').Margin = 0 }
    (Find 'CapMax').Content = if ($max) { [string][char]0xE923 } else { [string][char]0xE922 }
})

function New-Bitmap([string]$Name) {
    $path = Join-Path $Pictures $Name
    if (-not $Pictures -or -not (Test-Path -LiteralPath $path)) { return $null }
    $b = New-Object Windows.Media.Imaging.BitmapImage
    $b.BeginInit(); $b.CacheOption = 'OnLoad'; $b.UriSource = [Uri]::new($path); $b.EndInit()
    return $b
}
$icon = New-Bitmap 'icon.png'
if ($icon) { $Win.Icon = $icon }
$logo = New-Bitmap 'logo.png'
if ($logo) { (Find 'Logo').Source = $logo }

# ---------------------------------------------------------------- small builders -----------------

function New-Text([string]$Text, [double]$Size = 14, [string]$Weight = 'Normal', [string]$Color = '#EDE7FF') {
    $t = New-Object Windows.Controls.TextBlock
    $t.Text = $Text; $t.FontSize = $Size; $t.FontWeight = $Weight
    $t.Foreground = [Windows.Media.BrushConverter]::new().ConvertFromString($Color)
    $t.TextWrapping = 'Wrap'
    return $t
}
function New-Title([string]$Text) { $t = New-Text $Text 26 'SemiBold'; $t.Margin = '0,0,0,18'; return $t }
function New-Sub([string]$Text) { $t = New-Text $Text 17 'SemiBold' '#F9A8D4'; $t.Margin = '0,22,0,10'; return $t }
function New-Dim([string]$Text) { $t = New-Text $Text 13 'Normal' '#A79CC9'; $t.Margin = '0,4,0,0'; return $t }

function New-Button([string]$Text, [scriptblock]$OnClick, [string]$Style = 'Btn') {
    $b = New-Object Windows.Controls.Button
    $b.Content = $Text
    $b.Style = $Win.Resources[$Style]
    $b.Add_Click($OnClick)
    return $b
}
function New-Row { $p = New-Object Windows.Controls.WrapPanel; $p.Margin = '0,12,0,0'; return $p }

function New-Card([string]$Accent = '') {
    $c = New-Object Windows.Controls.Border
    $c.Background = $Win.Resources['Card']
    $c.BorderBrush = if ($Accent) { [Windows.Media.BrushConverter]::new().ConvertFromString($Accent) } else { $Win.Resources['Line'] }
    $c.BorderThickness = 1
    $c.CornerRadius = 14
    $c.Padding = '20,16'
    $c.Margin = '0,0,0,14'
    $s = New-Object Windows.Controls.StackPanel
    $c.Child = $s
    return $c
}

function Show-Toast([string]$Text) {
    (Find 'ToastText').Text = $Text
    $t = Find 'Toast'
    $t.Visibility = 'Visible'
    $timer = New-Object Windows.Threading.DispatcherTimer
    $timer.Interval = [TimeSpan]::FromSeconds(4)
    $timer.Add_Tick({ (Find 'Toast').Visibility = 'Collapsed'; $this.Stop() })
    $timer.Start()
}

function Ask([string]$Text) {
    $r = [Windows.MessageBox]::Show($Win, $Text, 'sixmoon', 'YesNo', 'Question')
    return ($r -eq 'Yes')
}

function Open-Path([string]$Path) {
    if (-not $Path) { return }
    if (-not (Test-Path -LiteralPath $Path)) { New-Item -ItemType Directory -Force -Path $Path | Out-Null }
    Start-Process explorer.exe -ArgumentList "`"$Path`""
}
function Open-Url([string]$Url) { Start-Process $Url }
# The project's Discord (an invite that does not expire): bug reports, help and news.
$DiscordUrl = 'https://discord.gg/bxB7v6ghkU'

# ---------------------------------------------------------------- running things -----------------

function Test-GameRunning {
    return [bool](Get-Process -Name 'sixmoon' -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $PID -and $_.Path -and $_.MainWindowTitle -like '*sixmoon*' })
}

function Start-Sixmoon([string[]]$Arguments, [string]$Kind) {
    $style = if ((Get-Setting 'SIXMOON_SHOW_CONSOLE') -eq '1') { 'Normal' } else { 'Hidden' }
    $script:Running = Start-Process -FilePath $Exe -ArgumentList $Arguments -WindowStyle $style -PassThru
    $script:RunningKind = $Kind
    Show-Page $script:Current
}

$watch = New-Object Windows.Threading.DispatcherTimer
$watch.Interval = [TimeSpan]::FromMilliseconds(700)
$watch.Add_Tick({
    if ($script:Running -and $script:Running.HasExited) {
        $code = $script:Running.ExitCode
        $kind = $script:RunningKind
        $script:Running = $null
        $script:RunningKind = ''
        $next = $script:Current
        if ($kind -eq 'play') {
            $Win.WindowState = 'Normal'; $Win.Activate() | Out-Null
            if ($code -ne 0) { Open-Report $code; $next = 'report' }
        }
        if ($kind -like 'dl-*' -and $code -ne 0) { Show-Toast (Tx 'DlFailed') }
        $script:Data = Get-LauncherData
        Show-Page $next
    }
})
$watch.Start()

function Backup-Save([string]$Prefix = 'save') {
    $from = $Data.data
    if (-not $from -or -not (Test-Path -LiteralPath (Join-Path $from 'saves'))) { return $null }
    $root = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'sixmoon saves'
    $to = Join-Path $root ("{0}-{1}" -f $Prefix, (Get-Date -Format 'yyyyMMdd-HHmmss'))
    foreach ($part in 'saves', 'storage') {
        $src = Join-Path $from $part
        if (Test-Path -LiteralPath $src) { Copy-Item -LiteralPath $src -Destination (Join-Path $to $part) -Recurse -Force }
    }
    return $to
}

function Get-Backups {
    $root = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'sixmoon saves'
    if (-not (Test-Path -LiteralPath $root)) { return @() }
    return @(Get-ChildItem -LiteralPath $root -Directory | Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'saves') } | Sort-Object LastWriteTime -Descending)
}

function Invoke-Play([switch]$Anyway) {
    if ($script:Running) { return }
    # NVIDIA's cards only (sixmoon.exe refuses the others too).
    if (-not $Data.nvidia) { Show-Toast (Tx 'NotNvidia'); return }
    # What would make it run better, first: a list to sort out or play past.
    if (-not $Anyway) {
        $checks = @(Get-PlayChecks)
        if ($checks.Count -gt 0) { $script:Checks = $checks; Show-Page 'checks'; return }
    }
    if ((Get-Setting 'SIXMOON_LAUNCHER_BACKUP') -eq '1') {
        Backup-Save 'auto' | Out-Null
        $autos = @(Get-Backups | Where-Object { $_.Name -like 'auto-*' })
        if ($autos.Count -gt 10) { $autos | Select-Object -Skip 10 | Remove-Item -Recurse -Force }
    }
    Start-Sixmoon @('play') 'play'
    $Win.WindowState = 'Minimized'
}

# The update: `sixmoon update` starts the updater on its own, and this window closes so that it
# can replace the program (it waits for every sixmoon.exe of the folder to end).
function Invoke-Update {
    if ($script:Running -or (Test-GameRunning)) { Show-Toast (Tx 'CloseGame'); return }
    $code = @('pt-BR', 'en', 'es')[$Lang]
    Start-Process -FilePath $Exe -ArgumentList 'update', '--lang', $code -WindowStyle Hidden
    $Win.Close()
}

function Invoke-Preload { if (-not $script:Running) { Start-Sixmoon @('play', '--preload', '--preload-only') 'preload' } }

function Set-Recommended {
    foreach ($pair in $Data.menu.recommended) { Write-Setting $pair[0] $pair[1] }
    Write-Setting 'SIXMOON_PRESET' 'balanced'
    Write-HomeFile 'recommended' 'offered by the launcher'
    $script:Data = Get-LauncherData
    Show-Toast (Tx 'Applied')
    Show-Page $script:Current
}

# ---------------------------------------------------------------- a setting row ------------------

function Get-ItemLabel($Item) { return [string]$Item.label[$Lang] }

# One step of a setting row's value.
function Step-Setting($State, [int]$Delta) {
    $n = $State.Values.Count
    $next = ($State.Index + $Delta + $n) % $n
    $value = [string]$State.Values[$next][0]
    # The memory guard is off only on purpose: the game may then close when memory runs out.
    if ($State.Var -eq 'SIXMOON_COMMIT_FLOOR_MB' -and $value -eq '0') {
        $r = [Windows.MessageBox]::Show($Win, ((Tx 'GuardConfirm') -replace '`n', [Environment]::NewLine), 'sixmoon', 'YesNo', 'Warning')
        if ($r -ne 'Yes') { return }
    }
    $State.Index = $next
    $State.Label.Text = [string]$State.Values[$next][1][$Lang]
    Write-Setting $State.Var $value
    if ($State.Changed) { & $State.Changed }
}

function New-SettingRow($Item, [scriptblock]$Changed = $null, [bool]$Locked = $false, [string]$Why = '') {
    $settings = Read-Settings
    $values = @($Item.values)
    $saved = if ($settings.Contains($Item.var)) { [string]$settings[$Item.var] } else { '' }
    $index = 0
    for ($i = 0; $i -lt $values.Count; $i++) { if ([string]$values[$i][0] -eq $saved) { $index = $i; break } }

    $grid = New-Object Windows.Controls.Grid
    $grid.Margin = '0,8,0,8'
    $c1 = New-Object Windows.Controls.ColumnDefinition; $c1.Width = '*'
    $c2 = New-Object Windows.Controls.ColumnDefinition; $c2.Width = 'Auto'
    $grid.ColumnDefinitions.Add($c1); $grid.ColumnDefinitions.Add($c2)
    $left = New-Object Windows.Controls.StackPanel
    $left.Children.Add((New-Text (Get-ItemLabel $Item) 15 'SemiBold')) | Out-Null
    $about = New-Dim ([string]$Item.about[$Lang])
    $about.Margin = '0,3,24,0'
    $left.Children.Add($about) | Out-Null
    if ($Why) { $w = New-Text $Why 13 'SemiBold' '#FCD34D'; $w.Margin = '0,4,24,0'; $w.TextWrapping = 'Wrap'; $left.Children.Add($w) | Out-Null }
    [Windows.Controls.Grid]::SetColumn($left, 0)
    $grid.Children.Add($left) | Out-Null

    $right = New-Object Windows.Controls.StackPanel
    $right.Orientation = 'Horizontal'
    $right.VerticalAlignment = 'Center'
    $label = New-Text '' 14 'SemiBold'
    $label.Width = 190; $label.TextAlignment = 'Center'; $label.VerticalAlignment = 'Center'; $label.TextWrapping = 'NoWrap'
    $label.TextTrimming = 'CharacterEllipsis'
    $state = @{ Index = $index; Values = $values; Var = $Item.var; Label = $label; Changed = $Changed }
    $label.Text = [string]$values[$index][1][$Lang]
    # Not in the file: the build's default (a mode puts its tabs back to it).
    if (-not $settings.Contains($Item.var) -and -not ($values | Where-Object { [string]$_[0] -eq '' })) { $label.Text = Tx 'Standard' }
    $step = {
        param($delta)
        $s = $this.Tag
        $n = $s.Values.Count
        $s.Index = ($s.Index + $delta + $n) % $n
        $s.Label.Text = [string]$s.Values[$s.Index][1][$Lang]
        Write-Setting $s.Var ([string]$s.Values[$s.Index][0])
        if ($s.Changed) { & $s.Changed }
    }
    $less = New-Object Windows.Controls.Button; $less.Content = '‹'; $less.Style = $Win.Resources['Arrow']; $less.Tag = $state
    $more = New-Object Windows.Controls.Button; $more.Content = '›'; $more.Style = $Win.Resources['Arrow']; $more.Tag = $state
    $less.Add_Click({ Step-Setting $this.Tag -1 })
    $more.Add_Click({ Step-Setting $this.Tag 1 })
    if ($Locked) { $less.IsEnabled = $false; $more.IsEnabled = $false; $less.Opacity = 0.35; $more.Opacity = 0.35; $label.Opacity = 0.6 }
    $right.Children.Add($less) | Out-Null
    $right.Children.Add($label) | Out-Null
    $right.Children.Add($more) | Out-Null
    [Windows.Controls.Grid]::SetColumn($right, 1)
    $grid.Children.Add($right) | Out-Null
    return $grid
}

function New-Separator {
    $b = New-Object Windows.Controls.Border
    $b.Height = 1; $b.Background = $Win.Resources['Line']; $b.Margin = '0,4,0,4'
    return $b
}

# ---------------------------------------------------------------- pages --------------------------

function Show-Home {
    $hero = New-Object Windows.Controls.Border
    $hero.CornerRadius = 18; $hero.Height = 300; $hero.Margin = '0,0,0,18'; $hero.ClipToBounds = $true
    $bd = New-Bitmap 'backdrop.jpg'
    if ($bd) { $brush = New-Object Windows.Media.ImageBrush $bd; $brush.Stretch = 'UniformToFill'; $hero.Background = $brush } else { $hero.Background = $Win.Resources['Card'] }
    $grid = New-Object Windows.Controls.Grid
    $shade = New-Object Windows.Controls.Border
    $shade.Background = New-Object Windows.Media.LinearGradientBrush ([Windows.Media.Color]::FromArgb(230, 14, 11, 26)), ([Windows.Media.Color]::FromArgb(20, 14, 11, 26)), 0.0
    $grid.Children.Add($shade) | Out-Null
    $inner = New-Object Windows.Controls.StackPanel
    $inner.VerticalAlignment = 'Center'; $inner.Margin = '36,0,0,0'
    if ($logo) { $img = New-Object Windows.Controls.Image; $img.Source = $logo; $img.Height = 70; $img.HorizontalAlignment = 'Left'; $inner.Children.Add($img) | Out-Null }
    $tag = New-Text (Tx 'Tagline') 17 'Normal' '#E9DDFF'; $tag.Margin = '4,10,0,22'; $tag.MaxWidth = 460; $tag.HorizontalAlignment = 'Left'
    $inner.Children.Add($tag) | Out-Null
    $playText = if ($script:RunningKind -eq 'play') { Tx 'Playing' } else { Tx 'Play' }
    $play = New-Button $playText { Invoke-Play } 'Primary'
    $play.FontSize = 22; $play.HorizontalAlignment = 'Left'
    $play.IsEnabled = (-not $script:Running) -and [bool]$Data.game -and [bool]$Data.nvidia
    $inner.Children.Add($play) | Out-Null
    $disc = New-Button (Tx 'Discord') { Open-Url $DiscordUrl }
    $disc.HorizontalAlignment = 'Left'; $disc.Margin = '0,12,0,0'; $disc.ToolTip = (Tx 'DiscordText')
    $inner.Children.Add($disc) | Out-Null
    $grid.Children.Add($inner) | Out-Null
    $hero.Child = $grid
    $Page.Children.Add($hero) | Out-Null

    if (-not $Data.nvidia) {
        $card = if ($Data.card) { [string]$Data.card } else { '?' }
        $c = New-Card '#EF4444'
        $c.Child.Children.Add((New-Text (Tx 'NotNvidia') 17 'SemiBold' '#FCA5A5')) | Out-Null
        $c.Child.Children.Add((New-Dim ((Tx 'NotNvidiaText') -f $card))) | Out-Null
        $Page.Children.Add($c) | Out-Null
    }
    if ($Data.wine) {
        $c = New-Card '#F59E0B'; $c.Child.Children.Add((New-Text (Tx 'Wine') 14 'SemiBold' '#FCD34D')) | Out-Null
        $Page.Children.Add($c) | Out-Null
    }
    if ($script:Update) {
        $c = New-Card '#F472B6'
        $c.Child.Children.Add((New-Text ((Tx 'Update') -f $script:Update) 17 'SemiBold' '#F9A8D4')) | Out-Null
        $c.Child.Children.Add((New-Dim (Tx 'UpdateText'))) | Out-Null
        $r = New-Row
        $up = New-Button (Tx 'UpdateNow') { Invoke-Update }
        $up.IsEnabled = -not $script:Running
        $r.Children.Add($up) | Out-Null
        $r.Children.Add((New-Button (Tx 'WhatsNew') { Open-Url "$($Data.repo)/releases/latest" })) | Out-Null
        $c.Child.Children.Add($r) | Out-Null
        $Page.Children.Add($c) | Out-Null
    }
    if (-not $Data.recommended_offered) {
        $c = New-Card '#F472B6'
        $c.Child.Children.Add((New-Text (Tx 'RecTitle') 17 'SemiBold' '#F9A8D4')) | Out-Null
        $c.Child.Children.Add((New-Dim (Tx 'RecText'))) | Out-Null
        $pc = $Data.menu.pc
        $c.Child.Children.Add((New-Dim ((Tx 'ThisPc') -f $pc.cpu, [math]::Round($pc.ram_mb / 1024), $pc.gpu, [math]::Round($pc.vram_mb / 1024)))) | Out-Null
        $names = @()
        foreach ($pair in $Data.menu.recommended) {
            $item = $Data.menu.items | Where-Object { $_.var -eq $pair[0] } | Select-Object -First 1
            if ($item) {
                $v = $item.values | Where-Object { [string]$_[0] -eq [string]$pair[1] } | Select-Object -First 1
                if ($v) { $names += ("{0}: {1}" -f $item.label[$Lang], $v[1][$Lang]) }
            }
        }
        $list = New-Text ($names -join '   ·   ') 13 'Normal' '#EDE7FF'; $list.Margin = '0,10,0,0'
        $c.Child.Children.Add($list) | Out-Null
        $r = New-Row
        $r.Children.Add((New-Button (Tx 'Apply') { Set-Recommended })) | Out-Null
        $r.Children.Add((New-Button (Tx 'NotNow') { Write-HomeFile 'recommended' 'declined in the launcher'; $script:Data = Get-LauncherData; Show-Page 'home' })) | Out-Null
        $c.Child.Children.Add($r) | Out-Null
        $Page.Children.Add($c) | Out-Null
    }
    if (-not $Data.installed -and -not $Data.registered) {
        $c = New-Card
        $c.Child.Children.Add((New-Text (Tx 'InstallTitle') 17 'SemiBold')) | Out-Null
        $c.Child.Children.Add((New-Dim (Tx 'InstallText'))) | Out-Null
        $check = New-Object Windows.Controls.CheckBox; $check.Content = Tx 'DesktopToo'; $check.IsChecked = $true; $check.Margin = '0,10,0,0'
        $c.Child.Children.Add($check) | Out-Null
        $r = New-Row
        $btn = New-Button (Tx 'Install') { Invoke-Install ([bool]$this.Tag.IsChecked) }
        $btn.Tag = $check
        $r.Children.Add($btn) | Out-Null
        $c.Child.Children.Add($r) | Out-Null
        $Page.Children.Add($c) | Out-Null
    }

    # the copy of the game
    $c = New-Card
    $c.Child.Children.Add((New-Text (Tx 'Game') 17 'SemiBold')) | Out-Null
    if ($Data.game) {
        $c.Child.Children.Add((New-Dim ([string]$Data.game))) | Out-Null
        if ($Data.build -and $Data.build -ne 'unknown') { $c.Child.Children.Add((New-Text ('✓  ' + ((Tx 'Verified') -f $Data.build)) 14 'SemiBold' '#86EFAC')) | Out-Null }
        else { $c.Child.Children.Add((New-Text ('!  ' + (Tx 'Unknown')) 14 'SemiBold' '#FCD34D')) | Out-Null }
    } else { $c.Child.Children.Add((New-Text (Tx 'NoGame') 14 'SemiBold' '#FCD34D')) | Out-Null }
    $r = New-Row; $r.Children.Add((New-Button (Tx 'Change') { Select-Game })) | Out-Null
    $c.Child.Children.Add($r) | Out-Null
    $Page.Children.Add($c) | Out-Null

    # the shaders
    $c = New-Card
    $c.Child.Children.Add((New-Text (Tx 'Shaders') 17 'SemiBold')) | Out-Null
    if ($script:RunningKind -eq 'preload') { $c.Child.Children.Add((New-Text (Tx 'PreloadBusy') 14 'SemiBold' '#F9A8D4')) | Out-Null }
    elseif ($Data.preloaded) {
        $when = [DateTimeOffset]::FromUnixTimeSeconds([int64]$Data.preloaded).LocalDateTime.ToString('g')
        $c.Child.Children.Add((New-Dim ((Tx 'ShadersDone') -f $when))) | Out-Null
    } else { $c.Child.Children.Add((New-Text (Tx 'ShadersNever') 14 'Normal' '#FCD34D')) | Out-Null }
    $r = New-Row
    $b = New-Button (Tx 'Preload') { Invoke-Preload }; $b.IsEnabled = (-not $script:Running) -and [bool]$Data.game
    $r.Children.Add($b) | Out-Null
    $c.Child.Children.Add($r) | Out-Null
    $Page.Children.Add($c) | Out-Null
}

function Select-Game {
    $dlg = New-Object Microsoft.Win32.OpenFileDialog
    $dlg.Title = Tx 'PickGame'
    $dlg.Filter = 'game_scarlett_master.exe|game_scarlett_master.exe'
    if ($dlg.ShowDialog($Win)) {
        Write-HomeFile 'game-path.txt' $dlg.FileName
        $script:Data = Get-LauncherData
        Show-Page 'home'
    }
}

function Invoke-Install([bool]$Desktop) {
    $what = @('install'); if ($Desktop) { $what += '--desktop' }
    $p = Start-Process -FilePath $Exe -ArgumentList $what -WindowStyle Hidden -PassThru -Wait
    $script:Data = Get-LauncherData
    if ($p.ExitCode -eq 0) { [Windows.MessageBox]::Show($Win, (Tx 'InstallDone'), 'sixmoon') | Out-Null }
    Show-Page $script:Current
}

function Show-Settings {
    $Page.Children.Add((New-Title (Tx 'NavSettings'))) | Out-Null
    $r = New-Row; $r.Margin = '0,0,0,6'
    $r.Children.Add((New-Button (Tx 'ApplyRec') { Set-Recommended })) | Out-Null
    $r.Children.Add((New-Button (Tx 'Restore') {
        if (Ask (Tx 'RestoreAsk')) { if (Test-Path -LiteralPath $Data.settings) { Remove-Item -LiteralPath $Data.settings -Force }; Show-Page 'settings' }
    })) | Out-Null
    $Page.Children.Add($r) | Out-Null
    $Page.Children.Add((New-Dim (Tx 'SavedNext'))) | Out-Null

    # The modes: Quality, Balanced, Performance and Portwatch test lock the picture and light tabs.
    $mode = [string](Get-Setting 'SIXMOON_PRESET')
    $Page.Children.Add((New-Sub (Tx 'ModeTitle'))) | Out-Null
    $Page.Children.Add((New-Dim (Tx 'ModeText'))) | Out-Null
    $grid = New-Object Windows.Controls.Primitives.UniformGrid
    $grid.Columns = 6; $grid.Margin = '0,10,0,4'
    foreach ($m in @(@('quality', 'ModeQuality'), @('balanced', 'ModeBalanced'), @('performance', 'ModePerform'), @('max', 'ModeMax'), @('portwatch', 'ModePortwatch'), @('', 'ModeCustom'))) {
        $on = ($mode -eq $m[0])
        $card = New-Card $(if ($on) { '#F472B6' } else { '' })
        $card.Margin = '0,0,10,0'
        $card.Child.Children.Add((New-Text (Tx $m[1]) 16 'SemiBold' $(if ($on) { '#F9A8D4' } else { '#EDE7FF' }))) | Out-Null
        $card.Child.Children.Add((New-Dim (Tx ($m[1] + 'About')))) | Out-Null
        $fps = New-Text (Tx ($m[1] + 'Fps')) 13 'SemiBold' '#86EFAC'; $fps.Margin = '0,8,0,8'
        $card.Child.Children.Add($fps) | Out-Null
        if ($on) {
            $card.Child.Children.Add((New-Text (Tx 'ModeInUse') 13 'SemiBold' '#F9A8D4')) | Out-Null
        } else {
            $use = New-Button (Tx 'ModeUse') { Set-Mode ([string]$this.Tag) }
            $use.Tag = $m[0]; $use.HorizontalAlignment = 'Left'; $use.Margin = '0'
            $card.Child.Children.Add($use) | Out-Null
        }
        $grid.Children.Add($card) | Out-Null
    }
    $Page.Children.Add($grid) | Out-Null
    $Page.Children.Add((New-Dim (Tx 'ModeMeasured'))) | Out-Null

    $locked = @($Data.menu.locked_tabs | ForEach-Object { [int]$_ })
    $modeName = switch ($mode) { 'quality' { Tx 'ModeQuality' } 'balanced' { Tx 'ModeBalanced' } 'performance' { Tx 'ModePerform' } 'max' { Tx 'ModeMax' } 'portwatch' { Tx 'ModePortwatch' } default { '' } }
    foreach ($tab in 0, 1, 4) {
        $items = @($Data.menu.items | Where-Object { $_.tab -eq $tab -and $_.var -ne 'SIXMOON_PRESET' })
        if ($items.Count -eq 0) { continue }
        $isLocked = [bool]$mode -and ($locked -contains $tab)
        $Page.Children.Add((New-Sub ([string]$Data.menu.tabs[$tab][$Lang]))) | Out-Null
        if ($isLocked) {
            $note = New-Text ((Tx 'ModeLocked') -f $modeName) 13 'SemiBold' '#FCD34D'; $note.Margin = '0,0,0,8'
            $Page.Children.Add($note) | Out-Null
        }
        $c = New-Card
        $first = $true
        foreach ($item in $items) {
            if (-not $first) { $c.Child.Children.Add((New-Separator)) | Out-Null }
            $first = $false
            # Frame generation runs on DLSS's upscaling: locked (and shown off) while DLSS is off,
            # and the page drawn again when DLSS changes, so that the lock follows it.
            $dlssOff = (Get-Setting 'SIXMOON_MENU_DLSS') -eq 'off'
            if ($item.var -eq 'SIXMOON_MENU_FRAMEGEN' -and $dlssOff) {
                if ((Get-Setting 'SIXMOON_MENU_FRAMEGEN') -notin @('', '0')) { Write-Setting 'SIXMOON_MENU_FRAMEGEN' '0' }
                $c.Child.Children.Add((New-SettingRow $item $null $true (Tx 'FgNeedsDlss'))) | Out-Null
            } elseif ($item.var -eq 'SIXMOON_MENU_DLSS') {
                $c.Child.Children.Add((New-SettingRow $item { Show-Page 'settings' } $isLocked)) | Out-Null
            } else {
                $c.Child.Children.Add((New-SettingRow $item $null $isLocked)) | Out-Null
            }
        }
        $Page.Children.Add($c) | Out-Null
    }
}

# A mode picked: its settings (computed for this PC by sixmoon) written, and the mode; Custom
# only clears the mode, the settings stay as they are for the player to change.
function Set-Mode([string]$Id) {
    if ($Id) {
        $preset = $Data.menu.presets | Where-Object { $_.id -eq $Id } | Select-Object -First 1
        if (-not $preset) { return }
        # Everything in the tabs a mode locks goes back to its default first (the line taken out
        # of the file: an empty value would unset the switch), then the mode's own values.
        $locked = @($Data.menu.locked_tabs | ForEach-Object { [int]$_ })
        $reset = @($Data.menu.items | Where-Object { $locked -contains [int]$_.tab -and $_.var -ne 'SIXMOON_PRESET' } | ForEach-Object { [string]$_.var })
        Remove-Settings $reset
        foreach ($pair in $preset.values) { Write-Setting ([string]$pair[0]) ([string]$pair[1]) }
    }
    Write-Setting 'SIXMOON_PRESET' $Id
    Show-Toast (Tx 'SavedNext')
    Show-Page 'settings'
}

# ---- controls: the settings of the controls tab, and the keys of bindings.ini -------------------

function Get-Bindings {
    $file = $Data.bindings
    if (-not (Test-Path -LiteralPath $file)) { [IO.File]::WriteAllText($file, [string]$Data.default_bindings, [Text.UTF8Encoding]::new($false)) }
    return [IO.File]::ReadAllLines($file)
}

function Get-BoundKey([string]$Name, [string]$Default) {
    foreach ($line in (Get-Bindings)) {
        $body = ($line -split '#')[0]
        $i = $body.IndexOf('=')
        if ($i -gt 0 -and $body.Substring(0, $i).Trim() -eq $Name) {
            $keys = @($body.Substring($i + 1).Split(',') | ForEach-Object { $_.Trim() } | Where-Object { $_ })
            if ($keys.Count -gt 0) { return ($keys -join ', ') }
        }
    }
    return $Default
}

# The keys bound to `$Name`, in their order (main first).
function Get-BoundKeys([string]$Name) {
    foreach ($line in (Get-Bindings)) {
        $body = ($line -split '#')[0]
        $i = $body.IndexOf('=')
        if ($i -gt 0 -and $body.Substring(0, $i).Trim() -eq $Name) {
            return @($body.Substring($i + 1).Split(',') | ForEach-Object { $_.Trim() } | Where-Object { $_ })
        }
    }
    return @()
}

# `$Key` in slot `$Slot` (0 main, 1 second) of `$Name`, the others kept; an empty `$Key` takes
# the slot out. The rest of the file stays as it is.
function Set-BoundKeyAt([string]$Name, [string]$Key, [int]$Slot, [string]$Default) {
    $keys = New-Object System.Collections.Generic.List[string]
    $now = @(Get-BoundKeys $Name)
    if (-not $now) { $now = @($Default.Split(',') | ForEach-Object { $_.Trim() } | Where-Object { $_ }) }
    foreach ($k in $now) { $keys.Add($k) }
    while ($keys.Count -le $Slot) { $keys.Add('') }
    $keys[$Slot] = $Key
    $kept = @($keys | Where-Object { $_ } | Select-Object -Unique)
    if (-not $kept) { return }
    $lines = New-Object System.Collections.Generic.List[string]
    $found = $false
    foreach ($line in (Get-Bindings)) {
        $body = ($line -split '#')[0]
        $i = $body.IndexOf('=')
        if (-not $found -and $i -gt 0 -and $body.Substring(0, $i).Trim() -eq $Name) {
            $lines.Add(("{0} = {1}" -f $Name, ($kept -join ', '))); $found = $true
        } else { $lines.Add($line) }
    }
    if (-not $found) { $lines.Add(("{0} = {1}" -f $Name, ($kept -join ', '))) }
    [IO.File]::WriteAllLines($Data.bindings, $lines, [Text.UTF8Encoding]::new($false))
}

# Every key and the actions it is bound to (for the keys used twice).
function Get-KeyUses {
    $uses = @{}
    foreach ($line in (Get-Bindings)) {
        $body = ($line -split '#')[0]
        $i = $body.IndexOf('=')
        if ($i -le 0) { continue }
        $name = $body.Substring(0, $i).Trim()
        if ($name -eq 'Sensitivity') { continue }
        foreach ($k in ($body.Substring($i + 1).Split(',') | ForEach-Object { $_.Trim().ToUpperInvariant() } | Where-Object { $_ })) {
            if (-not $uses.ContainsKey($k)) { $uses[$k] = New-Object System.Collections.Generic.List[string] }
            $uses[$k].Add($name)
        }
    }
    return $uses
}

function Set-BoundKey([string]$Name, [string]$Key) {
    $lines = New-Object System.Collections.Generic.List[string]
    $found = $false
    foreach ($line in (Get-Bindings)) {
        $body = ($line -split '#')[0]
        $i = $body.IndexOf('=')
        if (-not $found -and $i -gt 0 -and $body.Substring(0, $i).Trim() -eq $Name) {
            $rest = @($body.Substring($i + 1).Split(',') | ForEach-Object { $_.Trim() } | Where-Object { $_ } | Select-Object -Skip 1 | Where-Object { $_ -ne $Key })
            $lines.Add(("{0} = {1}" -f $Name, ((@($Key) + $rest) -join ', ')))
            $found = $true
        } else { $lines.Add($line) }
    }
    if (-not $found) { $lines.Add(("{0} = {1}" -f $Name, $Key)) }
    [IO.File]::WriteAllLines($Data.bindings, $lines, [Text.UTF8Encoding]::new($false))
}

# A key of WPF as bindings.ini names it (the names gameinput::mnk reads).
function Get-KeyName([int]$Vk) {
    switch ($Vk) {
        8 { return 'Backspace' } 9 { return 'Tab' } 13 { return 'Enter' } 27 { return 'Esc' } 32 { return 'Space' }
        16 { return 'Shift' } 160 { return 'Shift' } 161 { return 'Shift' } 17 { return 'Ctrl' } 162 { return 'Ctrl' } 163 { return 'Ctrl' }
        18 { return 'Alt' } 164 { return 'Alt' } 165 { return 'Alt' }
        37 { return 'Left' } 38 { return 'Up' } 39 { return 'Right' } 40 { return 'Down' }
    }
    if (($Vk -ge 65 -and $Vk -le 90) -or ($Vk -ge 48 -and $Vk -le 57)) { return [string][char]$Vk }
    return ('0x{0:X2}' -f $Vk)
}

$script:Capture = $null
$Win.Add_PreviewKeyDown({
    param($s, $e)
    if (-not $script:Capture) { return }
    $key = if ($e.Key -eq 'System') { $e.SystemKey } else { $e.Key }
    $vk = [Windows.Input.KeyInterop]::VirtualKeyFromKey($key)
    $cap = $script:Capture
    $script:Capture = $null
    $e.Handled = $true
    if ($vk -eq 27 -and $cap.Name -ne 'Menu') { Show-Page 'controls'; return }
    Set-BoundKeyAt $cap.Name (Get-KeyName $vk) $cap.Slot $cap.Default
    Show-Page 'controls'
})
$Win.Add_PreviewMouseWheel({
    param($s, $e)
    if (-not $script:Capture) { return }
    $cap = $script:Capture
    $script:Capture = $null
    $e.Handled = $true
    Set-BoundKeyAt $cap.Name $(if ($e.Delta -gt 0) { 'WheelUp' } else { 'WheelDown' }) $cap.Slot $cap.Default
    Show-Page 'controls'
})
$Win.Add_PreviewMouseDown({
    param($s, $e)
    if (-not $script:Capture -or $script:Capture.Armed -lt 1) { if ($script:Capture) { $script:Capture.Armed++ }; return }
    $name = switch ($e.ChangedButton) { 'Left' { 'Mouse1' } 'Right' { 'Mouse2' } 'Middle' { 'Mouse3' } 'XButton1' { 'Mouse4' } 'XButton2' { 'Mouse5' } default { '' } }
    if (-not $name) { return }
    $cap = $script:Capture
    $script:Capture = $null
    $e.Handled = $true
    Set-BoundKeyAt $cap.Name $name $cap.Slot $cap.Default
    Show-Page 'controls'
})

function Show-Controls {
    $Page.Children.Add((New-Title (Tx 'NavControls'))) | Out-Null
    $items = @($Data.menu.items | Where-Object { $_.tab -eq 3 -and $_.var -ne 'SIXMOON_MOUSE_SENS' })
    $c = New-Card
    $first = $true
    foreach ($item in $items) {
        if (-not $first) { $c.Child.Children.Add((New-Separator)) | Out-Null }
        $first = $false
        $refresh = $null
        if ($item.var -eq 'SIXMOON_MNK') { $refresh = { Show-Page 'controls' } }
        $c.Child.Children.Add((New-SettingRow $item $refresh)) | Out-Null
    }
    $Page.Children.Add($c) | Out-Null

    if ((Get-Setting 'SIXMOON_MNK') -ne '1') {
        $c = New-Card '#F472B6'
        $c.Child.Children.Add((New-Text (Tx 'KeysOff') 15 'SemiBold' '#F9A8D4')) | Out-Null
        $Page.Children.Add($c) | Out-Null
        return
    }
    $sens = $Data.menu.items | Where-Object { $_.var -eq 'SIXMOON_MOUSE_SENS' } | Select-Object -First 1
    if ($sens) {
        $Page.Children.Add((New-Sub (Tx 'Sens'))) | Out-Null
        $c = New-Card
        $c.Child.Children.Add((New-SettingRow $sens)) | Out-Null
        $Page.Children.Add($c) | Out-Null
    }
    $Page.Children.Add((New-Sub (Tx 'KeysTitle'))) | Out-Null
    $Page.Children.Add((New-Dim (Tx 'KeysHelp2'))) | Out-Null
    $Page.Children.Add((New-Dim ((Tx 'KeysWhere') -f [string]$Data.bindings))) | Out-Null
    $uses = Get-KeyUses
    $r = New-Row; $r.Margin = '0,8,0,8'
    $r.Children.Add((New-Button (Tx 'KeysReset') {
        [IO.File]::WriteAllText($Data.bindings, [string]$Data.default_bindings, [Text.UTF8Encoding]::new($false)); Show-Page 'controls'
    })) | Out-Null
    $Page.Children.Add($r) | Out-Null
    foreach ($section in $Data.menu.controls) {
        $c = New-Card
        $c.Child.Children.Add((New-Text ([string]$section.head[$Lang]) 15 'SemiBold' '#F9A8D4')) | Out-Null
        foreach ($row in $section.rows) {
            $g = New-Object Windows.Controls.Grid; $g.Margin = '0,6,0,6'
            $a = New-Object Windows.Controls.ColumnDefinition; $a.Width = '*'
            $b2 = New-Object Windows.Controls.ColumnDefinition; $b2.Width = 'Auto'
            $g.ColumnDefinitions.Add($a); $g.ColumnDefinitions.Add($b2)
            $what = New-Text ([string]$row.what[$Lang]) 14; $what.VerticalAlignment = 'Center'; $what.Margin = '0,0,16,0'
            $g.Children.Add($what) | Out-Null
            if ($row.action) {
                $action = [string]$row.action
                $keys = @(Get-BoundKeys $action)
                if (-not $keys) { $keys = @(([string]$row.default).Split(',') | ForEach-Object { $_.Trim() } | Where-Object { $_ }) }
                $kb = New-Object Windows.Controls.StackPanel; $kb.Orientation = 'Horizontal'; $kb.VerticalAlignment = 'Center'
                $clash = New-Object System.Collections.Generic.List[string]
                foreach ($slot in 0, 1) {
                    $key = if ($slot -lt $keys.Count) { [string]$keys[$slot] } else { '' }
                    $b = New-Button $(if ($key) { $key } else { Tx 'KeyNone' }) {
                        $script:Capture = @{ Name = [string]$this.Tag[0]; Slot = [int]$this.Tag[1]; Default = [string]$this.Tag[2]; Armed = 0 }
                        $this.Content = Tx 'PressKey'
                    }
                    $b.Tag = @($action, $slot, [string]$row.default); $b.MinWidth = 130; $b.Margin = '6,0,0,0'
                    $b.ToolTip = if ($slot -eq 0) { Tx 'KeyMain' } else { Tx 'KeyAlt' }
                    if ($key -and $uses.ContainsKey($key.ToUpperInvariant())) {
                        $others = @($uses[$key.ToUpperInvariant()] | Where-Object { $_ -ne $action } | Select-Object -Unique)
                        if ($others) { $b.Foreground = [Windows.Media.BrushConverter]::new().ConvertFromString('#FCD34D'); foreach ($o in $others) { $clash.Add("$key → $o") } }
                    }
                    $kb.Children.Add($b) | Out-Null
                }
                # (Its place kept when there is no second key: the key columns line up.)
                $x = New-Button '×' { Set-BoundKeyAt ([string]$this.Tag[0]) '' 1 ([string]$this.Tag[1]); Show-Page 'controls' }
                $x.Tag = @($action, [string]$row.default); $x.ToolTip = Tx 'KeyClear'; $x.Margin = '6,0,0,0'
                if ($keys.Count -lt 2) { $x.Visibility = 'Hidden' }
                $kb.Children.Add($x) | Out-Null
                if ($clash.Count -gt 0) {
                    $what.Inlines.Add((New-Object Windows.Documents.LineBreak))
                    $run = New-Object Windows.Documents.Run ((Tx 'KeyClash') -f ($clash -join ', ')); $run.Foreground = [Windows.Media.BrushConverter]::new().ConvertFromString('#FCD34D'); $run.FontSize = 12
                    $what.Inlines.Add($run)
                }
            } else {
                $kb = New-Text ([string]$row.key) 14 'SemiBold' '#A79CC9'; $kb.VerticalAlignment = 'Center'
            }
            [Windows.Controls.Grid]::SetColumn($kb, 1)
            $g.Children.Add($kb) | Out-Null
            $c.Child.Children.Add($g) | Out-Null
        }
        $Page.Children.Add($c) | Out-Null
    }
}

function Show-Saves {
    $Page.Children.Add((New-Title (Tx 'SavesTitle'))) | Out-Null
    $c = New-Card
    $r = New-Row; $r.Margin = '0'
    $r.Children.Add((New-Button (Tx 'Export') {
        $to = Backup-Save 'save'
        if ($to) { Show-Toast ((Tx 'Exported') -f $to); Show-Page 'saves' } else { Show-Toast (Tx 'NoSave') }
    })) | Out-Null
    $r.Children.Add((New-Button (Tx 'OpenSaves') { Open-Path $Data.data })) | Out-Null
    $r.Children.Add((New-Button (Tx 'OpenExports') { Open-Path (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'sixmoon saves') })) | Out-Null
    $c.Child.Children.Add($r) | Out-Null
    $auto = New-Object Windows.Controls.CheckBox; $auto.Content = Tx 'AutoBackup'; $auto.Margin = '0,14,0,0'
    $auto.IsChecked = ((Get-Setting 'SIXMOON_LAUNCHER_BACKUP') -eq '1')
    $auto.Add_Click({ Write-Setting 'SIXMOON_LAUNCHER_BACKUP' ($(if ($this.IsChecked) { '1' } else { '' })) })
    $c.Child.Children.Add($auto) | Out-Null
    $Page.Children.Add($c) | Out-Null

    $backups = @(Get-Backups)
    if ($backups.Count -gt 0) {
        $Page.Children.Add((New-Sub (Tx 'Backups'))) | Out-Null
        $c = New-Card
        foreach ($b in $backups | Select-Object -First 30) {
            $g = New-Object Windows.Controls.Grid; $g.Margin = '0,5,0,5'
            $x = New-Object Windows.Controls.ColumnDefinition; $x.Width = '*'
            $y = New-Object Windows.Controls.ColumnDefinition; $y.Width = 'Auto'
            $g.ColumnDefinitions.Add($x); $g.ColumnDefinitions.Add($y)
            $t = New-Text ("{0}    {1}" -f $b.Name, $b.LastWriteTime.ToString('g')) 14; $t.VerticalAlignment = 'Center'
            $g.Children.Add($t) | Out-Null
            $use = New-Button (Tx 'Import') {
                if ($script:RunningKind -eq 'play' -or (Test-GameRunning)) { Show-Toast (Tx 'CloseGame'); return }
                if (-not (Ask (Tx 'ImportAsk'))) { return }
                Backup-Save 'antes-de-importar' | Out-Null
                foreach ($part in 'saves', 'storage') {
                    $src = Join-Path $this.Tag $part
                    $dst = Join-Path $Data.data $part
                    if (Test-Path -LiteralPath $src) {
                        if (Test-Path -LiteralPath $dst) { Remove-Item -LiteralPath $dst -Recurse -Force }
                        New-Item -ItemType Directory -Force -Path $Data.data | Out-Null
                        Copy-Item -LiteralPath $src -Destination $dst -Recurse -Force
                    }
                }
                Show-Toast (Tx 'ImportDone'); Show-Page 'saves'
            }
            $use.Tag = $b.FullName; $use.Margin = '0'
            [Windows.Controls.Grid]::SetColumn($use, 1)
            $g.Children.Add($use) | Out-Null
            $c.Child.Children.Add($g) | Out-Null
        }
        $Page.Children.Add($c) | Out-Null
    }
}

function Show-Require {
    $Page.Children.Add((New-Title (Tx 'ReqTitle'))) | Out-Null
    $c = New-Card
    foreach ($k in 'ReqWindows', 'ReqGpu', 'ReqRam', 'ReqDump') { $t = New-Text ('•  ' + (Tx $k)) 14; $t.Margin = '0,3'; $c.Child.Children.Add($t) | Out-Null }
    $pc = $Data.menu.pc
    $here = New-Dim ((Tx 'ThisPc') -f $pc.cpu, [math]::Round($pc.ram_mb / 1024), $pc.gpu, [math]::Round($pc.vram_mb / 1024)); $here.Margin = '0,12,0,0'
    $c.Child.Children.Add($here) | Out-Null
    if ($Data.wine) { $c.Child.Children.Add((New-Text (Tx 'Wine') 14 'SemiBold' '#FCD34D')) | Out-Null }
    $Page.Children.Add($c) | Out-Null

    $Page.Children.Add((New-Sub (Tx 'DlTitle'))) | Out-Null
    $names = @{ dlss = @('DlDlss', 'DlDlssAbout', 'get-dlss'); d3d12 = @('DlD3d', 'DlD3dAbout', 'get-d3d12'); mfg = @('DlMfg', 'DlMfgAbout', 'get-mfg'); cheats = @('DlCheats', 'DlCheatsAbout', 'get-cheat-data') }
    foreach ($dl in $Data.downloads) {
        $n = $names[[string]$dl.id]
        $accent = if ($dl.wanted -and -not $dl.have) { '#F472B6' } else { '' }
        $c = New-Card $accent
        $g = New-Object Windows.Controls.Grid
        $x = New-Object Windows.Controls.ColumnDefinition; $x.Width = '*'
        $y = New-Object Windows.Controls.ColumnDefinition; $y.Width = 'Auto'
        $g.ColumnDefinitions.Add($x); $g.ColumnDefinitions.Add($y)
        $left = New-Object Windows.Controls.StackPanel
        $left.Children.Add((New-Text (Tx $n[0]) 15 'SemiBold')) | Out-Null
        $left.Children.Add((New-Dim (Tx $n[1]))) | Out-Null
        $status = if ($dl.have) { '✓  ' + (Tx 'Have') } elseif ($script:RunningKind -eq ('dl-' + $dl.id)) { Tx 'Downloading' } else { Tx 'Missing' }
        $color = if ($dl.have) { '#86EFAC' } else { '#FCD34D' }
        $st = New-Text $status 13 'SemiBold' $color; $st.Margin = '0,6,0,0'
        $left.Children.Add($st) | Out-Null
        if ($dl.wanted -and -not $dl.have) { $left.Children.Add((New-Text (Tx 'Wanted') 13 'SemiBold' '#F9A8D4')) | Out-Null }
        $g.Children.Add($left) | Out-Null
        if (-not $dl.have) {
            $b = New-Button (Tx 'Download') { Start-Sixmoon @([string]$this.Tag[0]) ('dl-' + [string]$this.Tag[1]) }
            $b.Tag = @($n[2], [string]$dl.id); $b.VerticalAlignment = 'Center'; $b.Margin = '0'
            $b.IsEnabled = -not $script:Running
            [Windows.Controls.Grid]::SetColumn($b, 1)
            $g.Children.Add($b) | Out-Null
        }
        $c.Child.Children.Add($g) | Out-Null
        $Page.Children.Add($c) | Out-Null
    }
}

function Show-Tools {
    $Page.Children.Add((New-Title (Tx 'ToolsTitle'))) | Out-Null
    $c = New-Card
    $r = New-Row; $r.Margin = '0'
    $b = New-Button (Tx 'Preload') { Invoke-Preload }; $b.IsEnabled = (-not $script:Running) -and [bool]$Data.game
    $r.Children.Add($b) | Out-Null
    $r.Children.Add((New-Button (Tx 'ClearCache') {
        if (Ask (Tx 'ClearAsk')) { Start-Process -FilePath $Exe -ArgumentList 'clear-shaders' -WindowStyle Hidden -Wait; Show-Toast (Tx 'Cleared') }
    })) | Out-Null
    $r.Children.Add((New-Button (Tx 'OpenLogs') { Open-Path $Data.logs })) | Out-Null
    $r.Children.Add((New-Button (Tx 'SendLog') { Open-Report $null; Show-Page 'report' })) | Out-Null
    $r.Children.Add((New-Button (Tx 'Report') { Open-Url "$($Data.repo)/issues/new" })) | Out-Null
    $c.Child.Children.Add($r) | Out-Null
    $show = New-Object Windows.Controls.CheckBox; $show.Content = Tx 'ShowConsole'; $show.Margin = '0,14,0,0'
    $show.IsChecked = ((Get-Setting 'SIXMOON_SHOW_CONSOLE') -eq '1')
    $show.Add_Click({ Write-Setting 'SIXMOON_SHOW_CONSOLE' ($(if ($this.IsChecked) { '1' } else { '' })) })
    $c.Child.Children.Add($show) | Out-Null
    $Page.Children.Add($c) | Out-Null

    $Page.Children.Add((New-Sub (Tx 'Language'))) | Out-Null
    $c = New-Card
    $r = New-Row; $r.Margin = '0'
    foreach ($opt in @(@('', (Tx 'Auto')), @('pt-BR', 'Português (Brasil)'), @('en-US', 'English'), @('es-ES', 'Español'))) {
        $b = New-Button $opt[1] {
            Write-Setting 'SIXMOON_MENU_UI_LANG' ([string]$this.Tag)
            $script:Lang = Get-LangIndex
            Update-Nav
            Show-Page 'tools'
        }
        $b.Tag = $opt[0]
        $r.Children.Add($b) | Out-Null
    }
    $c.Child.Children.Add($r) | Out-Null
    $Page.Children.Add($c) | Out-Null

    $Page.Children.Add((New-Sub (Tx 'InstallTitle'))) | Out-Null
    $c = New-Card
    if ($Data.registered) { $c.Child.Children.Add((New-Dim ((Tx 'Installed') -f $Data.install_dir))) | Out-Null }
    else { $c.Child.Children.Add((New-Dim (Tx 'InstallText'))) | Out-Null }
    $r = New-Row
    if (-not $Data.registered) { $r.Children.Add((New-Button (Tx 'Install') { Invoke-Install $true })) | Out-Null }
    else {
        $r.Children.Add((New-Button (Tx 'Uninstall') {
            Start-Process -FilePath $Exe -ArgumentList 'uninstall' -Wait
            $script:Data = Get-LauncherData; Show-Page 'tools'
        })) | Out-Null
    }
    $r.Children.Add((New-Button (Tx 'Shortcut') { New-Shortcut 'Desktop' 'sixmoon' '' })) | Out-Null
    $r.Children.Add((New-Button (Tx 'ShortcutMenu') { New-Shortcut 'Programs' 'sixmoon' '' })) | Out-Null
    $c.Child.Children.Add($r) | Out-Null
    $Page.Children.Add($c) | Out-Null

    # Straight into the game: `sixmoon.exe play`, once the shaders are preloaded (a first start
    # without them would preload by itself, for 15 to 20 minutes, with no launcher to say so).
    $Page.Children.Add((New-Sub (Tx 'PlayLinks'))) | Out-Null
    $c = New-Card
    $c.Child.Children.Add((New-Dim (Tx 'PlayLinksText'))) | Out-Null
    $r = New-Row
    $desk = New-Button (Tx 'Shortcut') { New-Shortcut 'Desktop' (Tx 'PlayLinkName') 'play' }
    $menu = New-Button (Tx 'ShortcutMenu') { New-Shortcut 'Programs' (Tx 'PlayLinkName') 'play' }
    $desk.IsEnabled = [bool]$Data.preloaded; $menu.IsEnabled = [bool]$Data.preloaded
    $r.Children.Add($desk) | Out-Null
    $r.Children.Add($menu) | Out-Null
    $c.Child.Children.Add($r) | Out-Null
    if (-not $Data.preloaded) { $c.Child.Children.Add((New-Dim (Tx 'PlayLinksLater'))) | Out-Null }
    $Page.Children.Add($c) | Out-Null
}

# A shortcut to this sixmoon.exe in one of Windows' folders ('Desktop', or 'Programs': the Start
# menu's), started with $Arguments ('' for the launcher, 'play' straight into the game).
function New-Shortcut([string]$Folder, [string]$Name, [string]$Arguments) {
    try {
        $dir = [Environment]::GetFolderPath($Folder)
        $s = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $dir "$Name.lnk"))
        $s.TargetPath = $Exe; $s.Arguments = $Arguments; $s.WorkingDirectory = (Split-Path -Parent $Exe)
        $s.IconLocation = "$Exe,0"; $s.Description = 'sixmoon'; $s.Save()
        Show-Toast (Tx 'ShortcutDone')
    } catch { Show-Toast $_.Exception.Message }
}

function Show-About {
    $Page.Children.Add((New-Title (Tx 'NavAbout'))) | Out-Null
    $c = New-Card
    if ($icon) { $img = New-Object Windows.Controls.Image; $img.Source = $icon; $img.Width = 96; $img.HorizontalAlignment = 'Left'; $img.Margin = '0,0,0,14'; $c.Child.Children.Add($img) | Out-Null }
    $c.Child.Children.Add((New-Text ((Tx 'Version') -f $Data.version) 17 'SemiBold')) | Out-Null
    $t = New-Text (Tx 'AboutText') 14; $t.Margin = '0,10,0,0'; $c.Child.Children.Add($t) | Out-Null
    $c.Child.Children.Add((New-Dim (Tx 'Credits'))) | Out-Null
    $d = New-Text (Tx 'DiscordText') 14 'Normal' '#E9DDFF'; $d.Margin = '0,10,0,0'
    $c.Child.Children.Add($d) | Out-Null
    $r = New-Row
    $r.Children.Add((New-Button (Tx 'Discord') { Open-Url $DiscordUrl } 'Primary')) | Out-Null
    $r.Children.Add((New-Button (Tx 'GitHub') { Open-Url $Data.repo })) | Out-Null
    $r.Children.Add((New-Button (Tx 'Releases') { Open-Url "$($Data.repo)/releases" })) | Out-Null
    $r.Children.Add((New-Button (Tx 'SendLog') { Open-Report $null; Show-Page 'report' })) | Out-Null
    $r.Children.Add((New-Button (Tx 'Report') { Open-Url "$($Data.repo)/issues/new" })) | Out-Null
    $c.Child.Children.Add($r) | Out-Null
    $Page.Children.Add($c) | Out-Null
}

# ---------------------------------------------------------------- mods ---------------------------
# The DLLs `sixmoon play` loads from %LOCALAPPDATA%\sixmoon\mods; a mod turned off is renamed
# `.dll.off`, which the play leaves alone.

function Get-Mods {
    $dir = [string]$Data.mods
    if (-not $dir -or -not (Test-Path -LiteralPath $dir)) { return @() }
    return @(Get-ChildItem -LiteralPath $dir -File | Where-Object { $_.Name -match '\.dll(\.off)?$' } | Sort-Object Name)
}

function Show-Mods {
    $Page.Children.Add((New-Title (Tx 'NavMods'))) | Out-Null
    $c = New-Card
    $c.Child.Children.Add((New-Text (Tx 'ModsText') 14)) | Out-Null
    $w = New-Text (Tx 'ModsWarn') 13 'Normal' '#FCD34D'; $w.Margin = '0,8,0,0'
    $c.Child.Children.Add($w) | Out-Null
    $c.Child.Children.Add((New-Dim ([string]$Data.mods))) | Out-Null
    $r = New-Row
    $r.Children.Add((New-Button (Tx 'ModsFolder') {
        New-Item -ItemType Directory -Force -Path ([string]$Data.mods) | Out-Null
        Open-Path ([string]$Data.mods)
    })) | Out-Null
    $r.Children.Add((New-Button (Tx 'ModsAdd') {
        $pick = New-Object Microsoft.Win32.OpenFileDialog
        $pick.Filter = 'DLL (*.dll)|*.dll'
        if ($pick.ShowDialog($Win)) {
            try {
                New-Item -ItemType Directory -Force -Path ([string]$Data.mods) | Out-Null
                Copy-Item -LiteralPath $pick.FileName -Destination ([string]$Data.mods) -Force
                Show-Toast (Tx 'ModsAdded')
            } catch { Show-Toast $_.Exception.Message }
            Show-Page 'mods'
        }
    })) | Out-Null
    $c.Child.Children.Add($r) | Out-Null
    $Page.Children.Add($c) | Out-Null

    $Page.Children.Add((New-Sub (Tx 'ModsInstalled'))) | Out-Null
    $mods = Get-Mods
    $c = New-Card
    if (-not $mods) { $c.Child.Children.Add((New-Dim (Tx 'ModsNone'))) | Out-Null }
    foreach ($m in $mods) {
        $on = $m.Name -notmatch '\.off$'
        $name = $m.Name -replace '\.dll(\.off)?$', ''
        $g = New-Object Windows.Controls.Grid; $g.Margin = '0,6,0,6'
        $x = New-Object Windows.Controls.ColumnDefinition; $x.Width = '*'
        $y = New-Object Windows.Controls.ColumnDefinition; $y.Width = 'Auto'
        $g.ColumnDefinitions.Add($x); $g.ColumnDefinitions.Add($y)
        $left = New-Object Windows.Controls.StackPanel
        $left.Children.Add((New-Text $name 15 'SemiBold')) | Out-Null
        $state = if ($on) { Tx 'ModOn' } else { Tx 'ModOff' }
        $left.Children.Add((New-Dim ('{0} · {1:N0} KB' -f $state, ($m.Length / 1KB)))) | Out-Null
        [Windows.Controls.Grid]::SetColumn($left, 0); $g.Children.Add($left) | Out-Null
        $right = New-Object Windows.Controls.StackPanel; $right.Orientation = 'Horizontal'; $right.VerticalAlignment = 'Center'
        $flip = New-Button $(if ($on) { Tx 'ModTurnOff' } else { Tx 'ModTurnOn' }) {
            $f = $this.Tag
            try {
                $to = if ($f.Name -match '\.off$') { $f.Name -replace '\.off$', '' } else { $f.Name + '.off' }
                Rename-Item -LiteralPath $f.FullName -NewName $to -ErrorAction Stop
            } catch { Show-Toast $_.Exception.Message }
            Show-Page 'mods'
        }
        $flip.Tag = $m
        $drop = New-Button (Tx 'ModRemove') {
            $f = $this.Tag
            if (Ask ((Tx 'ModRemoveAsk') -f ($f.Name -replace '\.dll(\.off)?$', ''))) {
                try {
                    Add-Type -AssemblyName Microsoft.VisualBasic
                    [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($f.FullName, 'OnlyErrorDialogs', 'SendToRecycleBin')
                } catch { Show-Toast $_.Exception.Message }
                Show-Page 'mods'
            }
        }
        $drop.Tag = $m
        $right.Children.Add($flip) | Out-Null
        $right.Children.Add($drop) | Out-Null
        [Windows.Controls.Grid]::SetColumn($right, 1); $g.Children.Add($right) | Out-Null
        $c.Child.Children.Add($g) | Out-Null
    }
    $Page.Children.Add($c) | Out-Null

    # Mods others made for sixmoon's base: a page to read, nothing downloaded from here.
    $Page.Children.Add((New-Sub (Tx 'ModsCommunity'))) | Out-Null
    $d = New-Dim (Tx 'ModsCommText'); $d.Margin = '0,0,0,10'
    $Page.Children.Add($d) | Out-Null
    foreach ($mod in @(
            @('ghst-trainer', 'yrndeen', 'ModGhst', 'https://github.com/yrndeen/ghst-trainer'),
            @('MandyMenu', 'tsuremen2', 'ModMandy', 'https://github.com/tsuremen2/MandyMenu'),
            @('ScriptHook VI', 'modpapi', 'ModHook', 'https://github.com/modpapi/scripthook-vi'))) {
        $c = New-Card
        $c.Child.Children.Add((New-Text ('{0}  ·  {1}' -f $mod[0], $mod[1]) 15 'SemiBold')) | Out-Null
        $c.Child.Children.Add((New-Dim (Tx $mod[2]))) | Out-Null
        $r = New-Row
        $b = New-Button (Tx 'ModPage') { Open-Url ([string]$this.Tag) }
        $b.Tag = $mod[3]
        $r.Children.Add($b) | Out-Null
        $c.Child.Children.Add($r) | Out-Null
        $Page.Children.Add($c) | Out-Null
    }
}

# ---------------------------------------------------------------- what's new ---------------------
# The "new in" sections of the release's own readme (built into sixmoon.exe), newest first.

function Get-News {
    $text = if ($Lang -eq 0) { [string]$Data.notes_pt } else { [string]$Data.notes_en }
    $news = New-Object System.Collections.Generic.List[object]
    $current = $null
    foreach ($line in ($text -split "\r?\n")) {
        $m = [regex]::Match($line, '^(O QUE HÁ DE NOVO NA|NEW IN) (\S+)\s*$')
        if ($m.Success) {
            $current = [pscustomobject]@{ Version = $m.Groups[2].Value; Lines = New-Object System.Collections.Generic.List[string] }
            $news.Add($current)
            continue
        }
        if (-not $current) { continue }
        # A heading of its own (not an item, not its continuation): the news ends.
        if ($line -and $line -notmatch '^\s' -and $line -notmatch '^- ') { $current = $null; continue }
        if ($line) { $current.Lines.Add($line) }
    }
    return $news
}

# ---------------------------------------------------------------- achievements -------------------
# The game's achievements (the list and the ones earned come from the program: `launcher-data`),
# each with a star, its points, what it asks and when it was earned.

function Show-Achievements {
    $Page.Children.Add((New-Title (Tx 'NavAchieve'))) | Out-Null
    $d = New-Dim (Tx 'AchText'); $d.Margin = '0,0,0,14'
    $Page.Children.Add($d) | Out-Null
    $list = @($Data.menu.achievements)
    if ($list.Count -eq 0) {
        $c = New-Card
        $c.Child.Children.Add((New-Text (Tx 'AchNone') 15)) | Out-Null
        $Page.Children.Add($c) | Out-Null
        return
    }
    $got = @($list | Where-Object { [long]$_.at -gt 0 })
    $points = 0; foreach ($a in $got) { $points += [int]$a.points }
    $most = 0; foreach ($a in $list) { $most += [int]$a.points }

    $c = New-Card '#FCD34D'
    $c.Child.Children.Add((New-Text ((Tx 'AchTotals') -f $got.Count, $list.Count, $points, $most) 18 'SemiBold' '#FCD34D')) | Out-Null
    $bar = New-Object Windows.Controls.ProgressBar
    $bar.Minimum = 0; $bar.Maximum = [math]::Max(1, $list.Count); $bar.Value = $got.Count
    $bar.Height = 8; $bar.Margin = '0,10,0,0'; $bar.BorderThickness = 0
    $bar.Foreground = [Windows.Media.BrushConverter]::new().ConvertFromString('#FCD34D')
    $bar.Background = [Windows.Media.BrushConverter]::new().ConvertFromString('#2A2440')
    $c.Child.Children.Add($bar) | Out-Null
    $r = New-Row
    $docs = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'sixmoon saves'
    $r.Children.Add((New-Button (Tx 'AchFolder') { Open-Path (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'sixmoon saves') })) | Out-Null
    if (Test-Path -LiteralPath $docs) { $c.Child.Children.Add($r) | Out-Null }
    $Page.Children.Add($c) | Out-Null

    $conv = [Windows.Media.BrushConverter]::new()
    foreach ($a in $list) {
        $earned = [long]$a.at -gt 0
        $card = New-Card $(if ($earned) { '#FCD34D' } else { '' })
        $card.Padding = '16,12'; $card.Margin = '0,0,0,8'
        if (-not $earned) { $card.Opacity = 0.72 }
        $grid = New-Object Windows.Controls.DockPanel
        $badge = New-Object Windows.Controls.Border
        $badge.Width = 46; $badge.Height = 46; $badge.CornerRadius = 23; $badge.Margin = '0,0,14,0'
        $badge.VerticalAlignment = 'Top'
        $badge.Background = $conv.ConvertFromString($(if ($earned) { '#3A2F12' } else { '#211C33' }))
        $badge.BorderBrush = $conv.ConvertFromString($(if ($earned) { '#FCD34D' } else { '#4A4166' }))
        $badge.BorderThickness = 2
        # Its picture when this PC has it (in grey until earned), else a star.
        $png = Join-Path (Join-Path ([string]$Data.home) 'achievement-icons') ("{0}.png" -f $a.id)
        $pic = $null
        if (Test-Path -LiteralPath $png) {
            try {
                $bmp = New-Object Windows.Media.Imaging.BitmapImage
                $bmp.BeginInit(); $bmp.CacheOption = 'OnLoad'; $bmp.DecodePixelWidth = 96; $bmp.UriSource = [Uri]$png; $bmp.EndInit()
                $src = if ($earned) { $bmp } else { New-Object Windows.Media.Imaging.FormatConvertedBitmap $bmp, ([Windows.Media.PixelFormats]::Gray8), $null, 0 }
                $pic = New-Object Windows.Controls.Image
                $pic.Source = $src; $pic.Stretch = 'UniformToFill'
                $pic.Clip = New-Object Windows.Media.EllipseGeometry ([Windows.Point]::new(22, 22)), 22, 22
                $pic.Width = 44; $pic.Height = 44
            } catch { $pic = $null }
        }
        if ($pic) {
            $badge.Width = 64; $badge.Height = 64; $badge.CornerRadius = 32; $badge.Padding = '8'
            $badge.Child = $pic
        } else {
            $star = New-Text $(if ($earned) { '★' } else { '☆' }) 22 'Normal' $(if ($earned) { '#FCD34D' } else { '#7E73A6' })
            $star.HorizontalAlignment = 'Center'; $star.VerticalAlignment = 'Center'
            $badge.Child = $star
        }
        [Windows.Controls.DockPanel]::SetDock($badge, 'Left')
        $grid.Children.Add($badge) | Out-Null
        $right = New-Text $(if ($a.platinum) { Tx 'AchPlatinum' } else { (Tx 'AchPoints') -f $a.points }) 13 'SemiBold' $(if ($earned) { '#FCD34D' } else { '#A79CC9' })
        $right.Margin = '12,2,0,0'; $right.VerticalAlignment = 'Top'
        [Windows.Controls.DockPanel]::SetDock($right, 'Right')
        $grid.Children.Add($right) | Out-Null
        $body = New-Object Windows.Controls.StackPanel
        $head = New-Text ([string]$a.name) 16 'SemiBold' $(if ($earned) { '#FDE68A' } else { '#EDE7FF' })
        if ($a.hidden -and -not $earned) { $head.Text += '   ·   ' + (Tx 'AchSecret') }
        $body.Children.Add($head) | Out-Null
        $about = [string]$a.about[$Lang]
        if ($about) { $t = New-Text $about 13 'Normal' '#C9C0E6'; $t.Margin = '0,3,0,0'; $body.Children.Add($t) | Out-Null }
        $when = if ($earned) { (Tx 'AchGot') -f ([DateTimeOffset]::FromUnixTimeSeconds([long]$a.at).LocalDateTime.ToString('dd/MM/yyyy HH:mm')) } else { Tx 'AchNotYet' }
        $body.Children.Add((New-Dim $when)) | Out-Null
        $grid.Children.Add($body) | Out-Null
        $card.Child.Children.Add($grid) | Out-Null
        $Page.Children.Add($card) | Out-Null
    }
}

# ---------------------------------------------------------------- cheats -------------------------
# The F1 menu's cheats: the toggles picked here are on from the start (SIXMOON_CHEATS); every
# one stops achievements for the run and marks the saves it writes.

function Show-Cheats {
    $Page.Children.Add((New-Title (Tx 'NavCheats'))) | Out-Null
    $d = New-Dim (Tx 'CheatsText'); $d.Margin = '0,0,0,14'
    $Page.Children.Add($d) | Out-Null
    $warn = New-Card '#F472B6'
    $warn.Child.Children.Add((New-Text ([string]$Data.menu.cheat_warning[$Lang]) 15 'SemiBold' '#F9A8D4')) | Out-Null
    $Page.Children.Add($warn) | Out-Null
    # The lists and data the cheats need: made on this PC from GHST Trainer's source, never shipped.
    $dl = @($Data.downloads | Where-Object { [string]$_.id -eq 'cheats' }) | Select-Object -First 1
    if ($dl) {
        $c = New-Card $(if ($dl.have) { '' } else { '#F472B6' })
        $c.Child.Children.Add((New-Text (Tx 'DlCheats') 15 'SemiBold')) | Out-Null
        $c.Child.Children.Add((New-Dim (Tx 'DlCheatsAbout'))) | Out-Null
        $status = if ($dl.have) { '✓  ' + (Tx 'Have') } elseif ($script:RunningKind -eq 'dl-cheats') { Tx 'Downloading' } else { Tx 'Missing' }
        $st = New-Text $status 13 'SemiBold' $(if ($dl.have) { '#86EFAC' } else { '#FCD34D' }); $st.Margin = '0,6,0,0'
        $c.Child.Children.Add($st) | Out-Null
        if (-not $dl.have) {
            $b = New-Button (Tx 'Download') { Start-Sixmoon @('get-cheat-data') 'dl-cheats' }
            $b.HorizontalAlignment = 'Left'; $b.Margin = '0,10,0,0'; $b.IsEnabled = -not $script:Running
            $c.Child.Children.Add($b) | Out-Null
        }
        $Page.Children.Add($c) | Out-Null
    }
    $list = @($Data.menu.cheats | Where-Object { $_.toggle })
    $now = @(([string](Read-Settings)['SIXMOON_CHEATS']) -split '[, ;]' | Where-Object { $_ })
    $Page.Children.Add((New-Sub (Tx 'CheatsStart'))) | Out-Null
    # One card per page of the F1 tab, in its order; every box of every card is saved together.
    $script:CheatBoxes = @()
    $pages = [ordered]@{}
    foreach ($ch in $list) {
        $p = [string]$ch.page[$Lang]
        if (-not $pages.Contains($p)) { $pages[$p] = @() }
        $pages[$p] += $ch
    }
    foreach ($p in $pages.Keys) {
        $c = New-Card
        $c.Child.Children.Add((New-Text $p 15 'SemiBold' '#F9A8D4')) | Out-Null
        foreach ($ch in $pages[$p]) {
            $box = New-Object Windows.Controls.CheckBox
            $box.Content = [string]$ch.name[$Lang]
            $box.Tag = [string]$ch.id
            $box.IsChecked = $now -contains [string]$ch.id
            $box.Margin = '0,6,0,0'
            $box.ToolTip = [string]$ch.about[$Lang]
            $box.Add_Click({
                $on = @($script:CheatBoxes | Where-Object { $_.IsChecked } | ForEach-Object { [string]$_.Tag })
                if ($on.Count) { Write-Setting 'SIXMOON_CHEATS' ($on -join ',') } else { Remove-Settings @('SIXMOON_CHEATS') }
                Show-Toast (Tx 'CheatsSaved')
            })
            $script:CheatBoxes += $box
            $c.Child.Children.Add($box) | Out-Null
            $t = New-Dim ([string]$ch.about[$Lang]); $t.Margin = '26,0,0,4'
            $c.Child.Children.Add($t) | Out-Null
        }
        $Page.Children.Add($c) | Out-Null
    }
    $d = New-Dim (Tx 'CheatsInGame'); $d.Margin = '0,10,0,0'
    $Page.Children.Add($d) | Out-Null
}

function Show-News {
    $Page.Children.Add((New-Title (Tx 'NavNews'))) | Out-Null
    $d = New-Dim (Tx 'NewsText'); $d.Margin = '0,0,0,14'
    $Page.Children.Add($d) | Out-Null
    if ($script:Update) {
        $c = New-Card '#F472B6'
        $c.Child.Children.Add((New-Text ((Tx 'Update') -f $script:Update) 17 'SemiBold' '#F9A8D4')) | Out-Null
        $r = New-Row
        $up = New-Button (Tx 'UpdateNow') { Invoke-Update }
        $up.IsEnabled = -not $script:Running
        $r.Children.Add($up) | Out-Null
        $r.Children.Add((New-Button (Tx 'WhatsNew') { Open-Url "$($Data.repo)/releases/latest" })) | Out-Null
        $c.Child.Children.Add($r) | Out-Null
        $Page.Children.Add($c) | Out-Null
    }
    foreach ($n in (Get-News)) {
        $c = New-Card
        $head = (Tx 'NewsVersion') -f $n.Version
        if ($n.Version -eq [string]$Data.version) { $head += '  ·  ' + (Tx 'NewsInstalled') }
        $c.Child.Children.Add((New-Text $head 17 'SemiBold')) | Out-Null
        # Items one per paragraph: a "- " line starts one, an indented line goes on with it.
        $items = New-Object System.Collections.Generic.List[string]
        foreach ($l in $n.Lines) {
            if ($l -match '^\s+\. ') { $items.Add('    ◦  ' + ($l -replace '^\s+\. ', '')) }
            elseif ($l -match '^- ' -or $items.Count -eq 0) { $items.Add('•  ' + ($l -replace '^- ', '')) }
            else { $items[$items.Count - 1] += ' ' + $l.Trim() }
        }
        foreach ($i in $items) { $t = New-Text $i 14; $t.Margin = '0,6,0,0'; $c.Child.Children.Add($t) | Out-Null }
        $Page.Children.Add($c) | Out-Null
    }
    $r = New-Row
    $r.Children.Add((New-Button (Tx 'NewsAll') { Open-Url "$($Data.repo)/releases" })) | Out-Null
    $Page.Children.Add($r) | Out-Null
}

# ---------------------------------------------------------------- before playing -----------------
# What would make the game run better on this PC and is not done yet, each with where to do it.
# Asked at every Play; nothing found, the game starts at once.

function Get-PlayChecks {
    $checks = New-Object System.Collections.Generic.List[object]
    $add = { param($Important, $Text, $Where, $Page) $checks.Add([pscustomobject]@{ Important = $Important; Text = $Text; Where = $Where; Page = $Page }) }
    if ($script:Update) { & $add $true ((Tx 'CkUpdate') -f $script:Update) (Tx 'CkUpdateWhere') 'home' }
    if ($Data.build -and [string]$Data.build -eq 'unknown') { & $add $true (Tx 'CkCopy') (Tx 'CkCopyWhere') 'home' }
    if (-not $Data.preloaded) { & $add $true (Tx 'CkPreload') (Tx 'CkPreloadWhere') 'home' }
    $names = @{ dlss = 'DlDlss'; d3d12 = 'DlD3d'; mfg = 'DlMfg'; cheats = 'DlCheats' }
    $missing = @($Data.downloads | Where-Object { $_.wanted -and -not $_.have } | ForEach-Object { if ($names[[string]$_.id]) { Tx $names[[string]$_.id] } else { [string]$_.id } })
    if ($missing) { & $add $true ((Tx 'CkDownload') -f ($missing -join ', ')) (Tx 'CkDownloadWhere') 'require' }
    $ramGb = [math]::Round([double]$Data.menu.pc.ram_mb / 1024)
    if ($ramGb -gt 0 -and $ramGb -lt 30 -and (Get-Setting 'SIXMOON_PRESET') -notin @('performance', 'max')) { & $add $true ((Tx 'CkRam') -f $ramGb) (Tx 'CkRamWhere') 'settings' }
    if (-not (Get-Setting 'SIXMOON_PRESET') -and -not $Data.recommended_offered) { & $add $false (Tx 'CkMode') (Tx 'CkModeWhere') 'settings' }
    if ((Get-Setting 'SIXMOON_MNK') -ne '1') { & $add $false (Tx 'CkKeys') (Tx 'CkKeysWhere') 'controls' }
    $mods = @(Get-Mods | Where-Object { $_.Name -notmatch '\.off$' })
    if ($mods) { & $add $false ((Tx 'CkMods') -f $mods.Count, (($mods | ForEach-Object { $_.Name -replace '\.dll$', '' }) -join ', ')) (Tx 'CkModsWhere') 'mods' }
    return $checks
}

function Show-Checks {
    $Page.Children.Add((New-Title (Tx 'ChecksTitle'))) | Out-Null
    $d = New-Dim (Tx 'ChecksText'); $d.Margin = '0,0,0,14'
    $Page.Children.Add($d) | Out-Null
    foreach ($ck in @($script:Checks | Sort-Object { -not $_.Important })) {
        $c = New-Card $(if ($ck.Important) { '#F472B6' } else { '' })
        $g = New-Object Windows.Controls.Grid
        $x = New-Object Windows.Controls.ColumnDefinition; $x.Width = '*'
        $y = New-Object Windows.Controls.ColumnDefinition; $y.Width = 'Auto'
        $g.ColumnDefinitions.Add($x); $g.ColumnDefinitions.Add($y)
        $left = New-Object Windows.Controls.StackPanel
        $tag = if ($ck.Important) { Tx 'ChecksImportant' } else { Tx 'ChecksTip' }
        $left.Children.Add((New-Text $tag 12 'SemiBold' $(if ($ck.Important) { '#F9A8D4' } else { '#A79CC9' }))) | Out-Null
        $t = New-Text $ck.Text 14; $t.Margin = '0,2,16,0'
        $left.Children.Add($t) | Out-Null
        $where = New-Text ((Tx 'ChecksWhere') -f $ck.Where) 13 'SemiBold' '#FCD34D'; $where.Margin = '0,4,16,0'
        $left.Children.Add($where) | Out-Null
        [Windows.Controls.Grid]::SetColumn($left, 0); $g.Children.Add($left) | Out-Null
        $go = New-Button (Tx 'ChecksGo') { $script:Checks = $null; Show-Page ([string]$this.Tag[0]); Show-Toast ((Tx 'ChecksWhere') -f [string]$this.Tag[1]) }
        $go.Tag = @($ck.Page, $ck.Where); $go.VerticalAlignment = 'Center'
        [Windows.Controls.Grid]::SetColumn($go, 1); $g.Children.Add($go) | Out-Null
        $c.Child.Children.Add($g) | Out-Null
        $Page.Children.Add($c) | Out-Null
    }
    $r = New-Row; $r.Margin = '0,16,0,0'
    $r.Children.Add((New-Button (Tx 'ChecksPlay') { $script:Checks = $null; Show-Page 'home'; Invoke-Play -Anyway } 'Primary')) | Out-Null
    $r.Children.Add((New-Button (Tx 'ChecksCancel') { $script:Checks = $null; Show-Page 'home' })) | Out-Null
    $Page.Children.Add($r) | Out-Null
}

# ---------------------------------------------------------------- sending the log ----------------
# The player's own choice: the newest log, with the Windows user name and the PC's name taken
# out, zipped and sent to the project's Discord channel (`log_hook`, set when a release is
# built), or saved on the desktop when there is none or the sending fails. Nothing is sent
# without the click on Send.

$script:Report = $null

function Get-NewestLog {
    if (-not $Data.logs -or -not (Test-Path -LiteralPath $Data.logs)) { return $null }
    return Get-ChildItem -LiteralPath $Data.logs -Filter 'sixmoon-*.log' -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
}

# The last `$Bytes` of a log, read while the game may still hold it open.
function Read-LogTail([string]$Path, [long]$Bytes) {
    $fs = [IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite')
    try {
        $start = [math]::Max([long]0, $fs.Length - $Bytes)
        $null = $fs.Seek($start, 'Begin')
        $sr = New-Object IO.StreamReader($fs, [Text.Encoding]::UTF8)
        return $sr.ReadToEnd()
    } finally { $fs.Close() }
}

# What the log says went wrong, as the words' keys: the card's driver reset (a device removal),
# and the game's own in-game alerts (`crate::alert`: Windows' memory, the RAM, the card's).
function Get-LogCauses([string]$Path) {
    $causes = @()
    try { $text = Read-LogTail $Path (6MB) } catch { return $causes }
    if ($text -match '0x887A000[5-7]|0x887A0020|DEVICE_HUNG|device removed|DeviceRemoved') { $causes += 'CauseGpu' }
    # Windows out of memory before the alert's 15 s wait: the driver refusing for want of memory
    # (E_OUTOFMEMORY, 0x8007000E), or the last memory line with under 1 GB left to commit
    # (seen in the Discord logs of 06/12: 208 MB left, no alert, no cause said).
    $commit = $text -match 'in-game alert: commit|short of committed memory|hr=0x8007000e'
    $left = [regex]::Matches($text, 'and (\d+) MB left to commit')
    if ($left.Count -gt 0 -and [long]$left[$left.Count - 1].Groups[1].Value -lt 1024) { $commit = $true }
    if ($commit) { $causes += 'CauseCommit' }
    # The RAM: the alert, or the guard's last note of the free RAM under 512 MB.
    $ram = $text -match 'in-game alert: ram'
    $free = [regex]::Matches($text, 'free_physical_mb=(\d+)')
    if ($free.Count -gt 0 -and [long]$free[$free.Count - 1].Groups[1].Value -lt 512) { $ram = $true }
    if ($ram) { $causes += 'CauseRam' }
    if ($text -match 'in-game alert: card') { $causes += 'CauseCard' }
    return $causes
}

# The first `$Bytes` of a log.
function Read-LogHead([string]$Path, [long]$Bytes) {
    $fs = [IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite')
    try {
        $buf = New-Object byte[] ([math]::Min($Bytes, $fs.Length))
        $n = $fs.Read($buf, 0, $buf.Length)
        return [Text.Encoding]::UTF8.GetString($buf, 0, $n)
    } finally { $fs.Close() }
}

# What a sent log is at a glance, as lines for the channel's message (06/12: each of 42 logs in
# #logs had to be opened to see the card, the memory and how long the game ran): the card, the
# console and mode, the minutes played, the last fps, the memory at the end and the last error.
function Get-LogFacts([string]$Path) {
    $facts = @()
    try { $head = Read-LogHead $Path (512KB); $tail = Read-LogTail $Path (6MB) } catch { return $facts }
    $card = [regex]::Match($head, 'adapter="([^"]+)"')
    if (-not $card.Success) { $card = [regex]::Match($head, 'adapter=(NVIDIA .+?) own_memory_mb') }
    $console = [regex]::Match($head, '^# console=(\S+)')
    $mode = [regex]::Match($head, 'SIXMOON_PRESET=(\S+)')
    $what = @()
    if ($card.Success) { $what += $card.Groups[1].Value }
    if ($console.Success) { $what += $console.Groups[1].Value }
    $what += $(if ($mode.Success) { "modo $($mode.Groups[1].Value)" } else { 'config própria' })
    $facts += 'placa: ' + ($what -join ' · ')
    $stamp = '(?m)^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)'
    $first = [regex]::Match($head, $stamp)
    $last = [regex]::Matches($tail, $stamp)
    if ($first.Success -and $last.Count -gt 0) {
        try {
            $mins = ([datetime]$last[$last.Count - 1].Groups[1].Value - [datetime]$first.Groups[1].Value).TotalMinutes
            $fps = [regex]::Matches($tail, '([\d.]+) fps, [\d.]+ ms/frame')
            $f = if ($fps.Count -gt 0) { " · último fps $([math]::Round([double]$fps[$fps.Count - 1].Groups[1].Value))" } else { '' }
            $facts += ('jogou {0:0} min{1}' -f $mins, $f)
        } catch {}
    }
    $mem = [regex]::Matches($tail, "memory now: committed (\d+) MB, the card's own (\d+) MB in use of a budget of (\d+) MB")
    $left = [regex]::Matches($tail, 'and (\d+) MB left to commit')
    if ($mem.Count -gt 0) {
        $m = $mem[$mem.Count - 1].Groups
        $line = 'memória no fim: {0:0.0} GB do PC · placa {1:0.0} de {2:0.0} GB' -f ([double]$m[1].Value / 1024), ([double]$m[2].Value / 1024), ([double]$m[3].Value / 1024)
        if ($left.Count -gt 0) { $line += (' · sobrava {0:0.0} GB de memória virtual' -f ([double]$left[$left.Count - 1].Groups[1].Value / 1024)) }
        $facts += $line
    }
    $err = [regex]::Matches($tail, '(?m)^\S+\s+ERROR (.+)$')
    if ($err.Count -gt 0) {
        $e = $err[$err.Count - 1].Groups[1].Value.Trim()
        if ($e.Length -gt 300) { $e = $e.Substring(0, 300) + '…' }
        $facts += 'último erro: ' + ($e -replace '`', "'")
    }
    return $facts
}

function Open-Report($Code) {
    $log = Get-NewestLog
    $causes = if ($log) { @(Get-LogCauses $log.FullName) } else { @() }
    $facts = if ($log) { @(Get-LogFacts $log.FullName) } else { @() }
    # The Discord name given last time, so the player writes it once (1.3.3).
    $contact = ''
    try { $contact = ([IO.File]::ReadAllText((Join-Path $Data.home 'discord-name.txt'))).Trim() } catch {}
    $script:Report = @{ Code = $Code; Log = $log; Causes = $causes; Facts = $facts; Note = ''; Contact = $contact; State = ''; Message = ''; Id = '' }
}

# The background work: the log cleaned and zipped (small enough for Discord), then sent or
# saved. Runs in its own runspace so the window stays alive; returns 'sent|<zip>' or
# 'saved|<zip>' or 'failed|<zip>|<why>'.
$ReportWork = {
    param($LogPath, $Hook, $Message, $Desktop, $Id)
    $ErrorActionPreference = 'Stop'
    function Read-Part([string]$Path, [long]$Head, [long]$Tail) {
        $fs = [IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite')
        try {
            $len = $fs.Length
            $read = {
                param([long]$From, [long]$Count)
                $null = $fs.Seek($From, 'Begin')
                $buf = New-Object byte[] $Count
                $got = 0
                while ($got -lt $Count) { $n = $fs.Read($buf, $got, $Count - $got); if ($n -le 0) { break }; $got += $n }
                return [Text.Encoding]::UTF8.GetString($buf, 0, $got)
            }
            if ($len -le ($Head + $Tail)) { return (& $read 0 $len) }
            return (& $read 0 $Head) + "`n`n[... " + [math]::Round(($len - $Head - $Tail) / 1MB) + " MB cut here to fit ...]`n`n" + (& $read ($len - $Tail) $Tail)
        } finally { $fs.Close() }
    }
    function Clean([string]$Text) {
        $userDir = [Environment]::GetFolderPath('UserProfile')
        foreach ($p in @($userDir, $userDir.Replace('\', '/'), $userDir.Replace('\', '\\'))) {
            if ($p) { $Text = [regex]::Replace($Text, [regex]::Escape($p), 'C:\Users\<user>', 'IgnoreCase') }
        }
        foreach ($name in @($env:USERNAME, $env:COMPUTERNAME) | Where-Object { $_ -and $_.Length -ge 3 }) {
            $Text = [regex]::Replace($Text, '(?<![A-Za-z0-9])' + [regex]::Escape($name) + '(?![A-Za-z0-9])', '<user>', 'IgnoreCase')
        }
        return $Text
    }
    $work = Join-Path ([IO.Path]::GetTempPath()) ('sixmoon-report-' + $Id)
    New-Item -ItemType Directory -Force -Path $work | Out-Null
    $name = [IO.Path]::GetFileNameWithoutExtension($LogPath)
    $zip = Join-Path $work ("sixmoon-log-$Id.zip")
    # The game's own crash note of this run, when it wrote one (its data folder's temp, named
    # with the run's process id as the log is): where it broke, which the log does not say.
    $crashes = @()
    if ($name -match '-(\d+)$') {
        $runId = $Matches[1]
        $data = Join-Path $env:LOCALAPPDATA 'sixmoon\data'
        $found = @(Get-ChildItem -LiteralPath $data -Directory -ErrorAction SilentlyContinue | ForEach-Object {
            Get-ChildItem -LiteralPath (Join-Path $_.FullName 'temp') -Filter "*-$runId.crash.log" -File -ErrorAction SilentlyContinue
        } | Sort-Object LastWriteTime -Descending | Select-Object -First 2)
        foreach ($c in $found) {
            $copy = Join-Path $work $c.Name
            [IO.File]::WriteAllText($copy, (Clean (Read-Part $c.FullName 1MB 1MB)), (New-Object Text.UTF8Encoding $false))
            $crashes += $copy
        }
    }
    # Discord takes files of up to 10 MB: less of the middle of a long log until it fits.
    foreach ($size in @(@(4MB, 28MB), @(2MB, 12MB), @(1MB, 4MB))) {
        $text = Clean (Read-Part $LogPath $size[0] $size[1])
        $txt = Join-Path $work "$name.log"
        [IO.File]::WriteAllText($txt, $text, (New-Object Text.UTF8Encoding $false))
        if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
        Compress-Archive -LiteralPath (@($txt) + $crashes) -DestinationPath $zip -CompressionLevel Optimal
        Remove-Item -LiteralPath $txt -Force
        if ((Get-Item -LiteralPath $zip).Length -lt 9.5MB) { break }
    }
    $saved = Join-Path $Desktop ([IO.Path]::GetFileName($zip))
    if (-not $Hook) {
        Copy-Item -LiteralPath $zip -Destination $saved -Force
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
        return "saved|$saved"
    }
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Add-Type -AssemblyName System.Net.Http
        $client = New-Object Net.Http.HttpClient
        $client.Timeout = [TimeSpan]::FromSeconds(120)
        $form = New-Object Net.Http.MultipartFormDataContent
        $payload = @{ content = $Message; allowed_mentions = @{ parse = @() } } | ConvertTo-Json -Compress
        $form.Add((New-Object Net.Http.StringContent($payload, [Text.Encoding]::UTF8, 'application/json')), '"payload_json"')
        $file = New-Object Net.Http.ByteArrayContent(, [IO.File]::ReadAllBytes($zip))
        $file.Headers.ContentType = [Net.Http.Headers.MediaTypeHeaderValue]::Parse('application/zip')
        $form.Add($file, 'files[0]', [IO.Path]::GetFileName($zip))
        $r = $client.PostAsync($Hook, $form).GetAwaiter().GetResult()
        if (-not $r.IsSuccessStatusCode) { throw ('HTTP ' + [int]$r.StatusCode) }
        $client.Dispose()
        return "sent|$zip"
    } catch {
        Copy-Item -LiteralPath $zip -Destination $saved -Force
        $why = if ($_.Exception.Message -like 'HTTP *') { $_.Exception.Message } else { 'net' }
        return "failed|$saved|$why"
    } finally {
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    }
}

function Start-Report {
    $rep = $script:Report
    if (-not $rep -or -not $rep.Log -or $rep.State -eq 'working') { return }
    # Whose log it is: a log in the channel with no name could not be answered (1.3.3), so
    # sending asks for the Discord name, kept for the next time; saving on the desktop does not.
    $who = ($rep.Contact -replace '[`*_~|<>@]', '').Trim()
    if ($Data.log_hook -and $who.Length -lt 2) { Show-Toast (Tx 'RepNeedName'); return }
    if ($who) { try { Write-HomeFile 'discord-name.txt' $who } catch {} }
    $chars = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789'
    $rep.Id = -join (1..6 | ForEach-Object { $chars[(Get-Random -Maximum $chars.Length)] })
    $lines = @()
    if ($who) { $lines += "## $who" }
    $lines += "**sixmoon $($Data.version)** · código ``$($rep.Id)``"
    if ($null -ne $rep.Code) { $lines += ('fechou com erro: código {0} (0x{1:X8})' -f $rep.Code, ([long]$rep.Code -band 0xFFFFFFFFL)) } else { $lines += 'enviado pelo launcher (sem erro ao fechar)' }
    if ($rep.Causes.Count -gt 0) { $lines += 'o log aponta: ' + ($rep.Causes -join ', ') }
    if ($rep.Facts) { $lines += $rep.Facts }
    $lines += "log: $($rep.Log.Name)"
    if ($rep.Note.Trim()) { $lines += 'o que aconteceu: ' + $rep.Note.Trim() }
    $message = ($lines -join "`n")
    if ($message.Length -gt 1900) { $message = $message.Substring(0, 1900) + '…' }
    $rep.State = 'working'
    $rep.Message = ''
    $ps = [PowerShell]::Create()
    $null = $ps.AddScript($ReportWork).AddArgument($rep.Log.FullName).AddArgument([string]$Data.log_hook).AddArgument($message).AddArgument([Environment]::GetFolderPath('Desktop')).AddArgument($rep.Id)
    $rep.Job = @{ Ps = $ps; Async = $ps.BeginInvoke() }
    $t = New-Object Windows.Threading.DispatcherTimer
    $t.Interval = [TimeSpan]::FromMilliseconds(400)
    $t.Add_Tick({
        $rep = $script:Report
        if (-not $rep -or -not $rep.Job) { $this.Stop(); return }
        if (-not $rep.Job.Async.IsCompleted) { return }
        $this.Stop()
        $out = ''
        try { $out = [string](@($rep.Job.Ps.EndInvoke($rep.Job.Async)) | Select-Object -Last 1) } catch { $out = "failed||$($_.Exception.Message)" }
        $rep.Job.Ps.Dispose(); $rep.Job = $null
        $parts = $out -split '\|', 3
        switch ($parts[0]) {
            'sent' { $rep.State = 'sent'; $rep.Message = (Tx 'RepSent') -f $rep.Id }
            'saved' { $rep.State = 'saved'; $rep.Message = (Tx 'RepSaved') -f [IO.Path]::GetFileName($parts[1]); Start-Process explorer.exe -ArgumentList "/select,`"$($parts[1])`"" }
            default {
                $why = if ($parts.Count -gt 2) { $parts[2] } else { 'net' }
                if ($why -eq 'net') { $why = Tx 'RepNoNet' }
                $rep.State = 'failed'; $rep.Message = (Tx 'RepFailed') -f $why
                if ($parts.Count -gt 1 -and $parts[1]) { Start-Process explorer.exe -ArgumentList "/select,`"$($parts[1])`"" }
            }
        }
        if ($script:Current -eq 'report') { Show-Page 'report' }
    })
    $t.Start()
    Show-Page 'report'
}

function New-Field([string]$Label, [string]$Value, [bool]$Tall, [scriptblock]$OnChange) {
    $s = New-Object Windows.Controls.StackPanel; $s.Margin = '0,12,0,0'
    $s.Children.Add((New-Text $Label 13 'SemiBold' '#CFC5F0')) | Out-Null
    $box = New-Object Windows.Controls.TextBox
    $box.Text = $Value
    $box.Margin = '0,6,0,0'; $box.Padding = '10,8'; $box.FontSize = 14
    $box.Background = [Windows.Media.BrushConverter]::new().ConvertFromString('#130F24')
    $box.Foreground = [Windows.Media.BrushConverter]::new().ConvertFromString('#EDE7FF')
    $box.BorderBrush = [Windows.Media.BrushConverter]::new().ConvertFromString('#3D3370')
    $box.CaretBrush = [Windows.Media.BrushConverter]::new().ConvertFromString('#F9A8D4')
    $box.MaxLength = if ($Tall) { 1200 } else { 60 }
    if ($Tall) { $box.AcceptsReturn = $true; $box.TextWrapping = 'Wrap'; $box.Height = 96; $box.VerticalScrollBarVisibility = 'Auto' }
    $box.Add_TextChanged($OnChange)
    $s.Children.Add($box) | Out-Null
    return $s
}

function Show-Report {
    if (-not $script:Report) { Open-Report $null }
    $rep = $script:Report
    $Page.Children.Add((New-Title (Tx 'RepTitle'))) | Out-Null
    if ($null -ne $rep.Code) {
        # (Windows' own crash codes, 0xC0000005 and the like, as Windows writes them.)
        $shown = if ([long]$rep.Code -gt 65535 -or [long]$rep.Code -lt 0) { '0x{0:X8}' -f ([long]$rep.Code -band 0xFFFFFFFFL) } else { [string]$rep.Code }
        $t = New-Text ((Tx 'RepCrash') -f $shown) 16 'SemiBold' '#FCA5A5'; $t.Margin = '0,-8,0,8'
        $Page.Children.Add($t) | Out-Null
    }
    $d = New-Dim (Tx 'RepIntro'); $d.Margin = '0,0,0,16'
    $Page.Children.Add($d) | Out-Null
    if (-not $rep.Log) {
        $c = New-Card; $c.Child.Children.Add((New-Text (Tx 'RepNoLog') 14)) | Out-Null
        $Page.Children.Add($c) | Out-Null
        return
    }

    if ($null -ne $rep.Code -or $rep.Causes.Count -gt 0) {
        $c = New-Card '#FCD34D'
        $c.Child.Children.Add((New-Text (Tx 'RepWhy') 12 'SemiBold' '#FCD34D')) | Out-Null
        if ($rep.Causes.Count -eq 0) {
            $t = New-Text (Tx 'RepUnknown') 14; $t.Margin = '0,6,0,0'; $c.Child.Children.Add($t) | Out-Null
        }
        foreach ($cause in $rep.Causes) {
            $t = New-Text ('•  ' + (Tx $cause)) 14; $t.Margin = '0,6,0,0'; $c.Child.Children.Add($t) | Out-Null
        }
        $Page.Children.Add($c) | Out-Null
    }

    $c = New-Card
    $c.Child.Children.Add((New-Text (Tx 'RepWhat') 12 'SemiBold' '#F9A8D4')) | Out-Null
    foreach ($k in 'RepWhat1', 'RepWhat2', 'RepWhat3') {
        $t = New-Text ('•  ' + (Tx $k)) 14; $t.Margin = '0,6,0,0'; $c.Child.Children.Add($t) | Out-Null
    }
    $w = New-Dim ((Tx 'RepWhen') -f $rep.Log.LastWriteTime.ToString('g')); $w.Margin = '0,10,0,0'
    $c.Child.Children.Add($w) | Out-Null
    $Page.Children.Add($c) | Out-Null

    $busy = $rep.State -eq 'working'
    $done = $rep.State -eq 'sent' -or $rep.State -eq 'saved'
    if (-not $done) {
        $c = New-Card
        $c.Child.Children.Add((New-Field (Tx 'RepNote') $rep.Note $true { $script:Report.Note = $this.Text })) | Out-Null
        $c.Child.Children.Add((New-Field (Tx 'RepContact') $rep.Contact $false { $script:Report.Contact = $this.Text })) | Out-Null
        $c.Child.Children[0].Margin = '0'
        if ($busy) { foreach ($f in $c.Child.Children) { $f.IsEnabled = $false } }
        $Page.Children.Add($c) | Out-Null
    }

    if ($busy -or $rep.Message) {
        $colour = switch ($rep.State) { 'working' { '#CFC5F0' } 'failed' { '#FCA5A5' } default { '#86EFAC' } }
        $text = if ($busy) { if ($Data.log_hook) { Tx 'RepWorking' } else { Tx 'RepSaving' } } else { $rep.Message }
        $c = New-Card $colour
        $c.Child.Children.Add((New-Text $text 15 'SemiBold' $colour)) | Out-Null
        $Page.Children.Add($c) | Out-Null
    }

    $r = New-Row; $r.Margin = '0,6,0,0'
    if (-not $done) {
        $label = if ($Data.log_hook) { Tx 'RepSend' } else { Tx 'RepSave' }
        $send = New-Button $label { Start-Report } 'Primary'
        $send.IsEnabled = -not $busy
        $send.Margin = '0,0,14,0'
        $r.Children.Add($send) | Out-Null
    }
    $r.Children.Add((New-Button (Tx 'OpenLogs') { Open-Path $Data.logs })) | Out-Null
    $r.Children.Add((New-Button $(if ($done) { Tx 'NavHome' } else { Tx 'RepLater' }) { $script:Report = $null; Show-Page 'home' })) | Out-Null
    $Page.Children.Add($r) | Out-Null
    if (-not $Data.log_hook -and -not $done) {
        $d = New-Dim (Tx 'RepSaveText'); $d.Margin = '0,12,0,0'
        $Page.Children.Add($d) | Out-Null
    }
}

# ---------------------------------------------------------------- navigation ---------------------

$script:Current = 'home'
$navs = [ordered]@{ home = 'NavHome'; settings = 'NavSettings'; controls = 'NavControls'; saves = 'NavSaves'; require = 'NavRequire'; tools = 'NavTools'; mods = 'NavMods'; achieve = 'NavAchieve'; cheats = 'NavCheats'; news = 'NavNews'; about = 'NavAbout' }
$icons = @{ home = '⌂'; settings = '⚙'; controls = '⌨'; saves = '💾'; require = '✓'; tools = '🛠'; mods = '🧩'; achieve = '🏆'; cheats = '🎮'; news = '★'; about = 'ℹ' }

function Update-Nav {
    foreach ($k in $navs.Keys) {
        $b = Find $navs[$k]
        $b.Content = ('{0}   {1}' -f $icons[$k], (Tx $navs[$k]))
        $b.Tag = if ($k -eq $script:Current) { 'on' } else { $null }
    }
    (Find 'GitHubLink').Text = Tx 'GitHub'
    (Find 'VersionText').Text = (Tx 'Version') -f $Data.version
}

function Show-Page([string]$Name) {
    $script:Current = $Name
    $script:Capture = $null
    $Page.Children.Clear()
    try {
        switch ($Name) {
            'home' { Show-Home } 'settings' { Show-Settings } 'controls' { Show-Controls } 'saves' { Show-Saves }
            'require' { Show-Require } 'tools' { Show-Tools } 'mods' { Show-Mods } 'achieve' { Show-Achievements } 'cheats' { Show-Cheats } 'news' { Show-News } 'about' { Show-About }
            'checks' { Show-Checks } 'report' { Show-Report }
        }
    } catch {
        $Page.Children.Add((New-Text ("{0}`n{1}" -f $_.Exception.Message, $_.ScriptStackTrace) 13 'Normal' '#FCA5A5')) | Out-Null
    }
    Update-Nav
}

foreach ($k in $navs.Keys) {
    $b = Find $navs[$k]
    $b.Tag = $null
    $b.Add_Click({ param($s) foreach ($kk in $navs.Keys) { if ($navs[$kk] -eq $s.Name) { Show-Page $kk } } })
}
(Find 'GitHubLink').Add_MouseLeftButtonUp({ Open-Url $Data.repo })

# ---------------------------------------------------------------- update check -------------------
# The newest release on GitHub, asked once in the background (nothing about this PC is sent).

$script:Update = $null
$ps = [PowerShell]::Create()
$null = $ps.AddScript({
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $r = Invoke-RestMethod -Uri 'https://api.github.com/repos/srmooon/sixmoon/releases/latest' -TimeoutSec 8 -Headers @{ 'User-Agent' = 'sixmoon-launcher' }
        return [string]$r.tag_name
    } catch { return '' }
})
$async = $ps.BeginInvoke()
$check = New-Object Windows.Threading.DispatcherTimer
$check.Interval = [TimeSpan]::FromMilliseconds(500)
$check.Add_Tick({
    if (-not $async.IsCompleted) { return }
    $this.Stop()
    try {
        $tag = [string](@($ps.EndInvoke($async)) | Select-Object -First 1)
        $have = [Version](([string]$Data.version) -replace '[^0-9.].*$', '')
        $new = [Version](($tag.TrimStart('v')) -replace '[^0-9.].*$', '')
        if ($tag -and $new -gt $have) { $script:Update = $tag; if ($script:Current -eq 'home') { Show-Page 'home' } }
    } catch {}
})
$check.Start()

Show-Page 'home'
if ($Snapshot) {
    New-Item -ItemType Directory -Force -Path $Snapshot | Out-Null
    $Win.WindowStartupLocation = 'Manual'; $Win.Left = -4000; $Win.Top = 0; $Win.ShowActivated = $false
    $Win.Show()
    foreach ($name in @($navs.Keys) + 'report') {
        if ($name -eq 'report') { Open-Report 3221225477 }
        Show-Page $name
        $Win.Dispatcher.Invoke([Action]{}, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
        $w = [int]$Win.ActualWidth; $h = [int]([math]::Max($Win.ActualHeight, $Page.ActualHeight + 80))
        $Win.Height = $h
        $Win.Dispatcher.Invoke([Action]{}, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
        $root = $Win.Content
        $bmp = New-Object Windows.Media.Imaging.RenderTargetBitmap $w, $h, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32)
        $dv = New-Object Windows.Media.DrawingVisual
        $dc = $dv.RenderOpen()
        $dc.DrawRectangle($Win.Background, $null, [Windows.Rect]::new(0, 0, $w, $h))
        $dc.DrawRectangle((New-Object Windows.Media.VisualBrush $root), $null, [Windows.Rect]::new(0, 0, $root.ActualWidth, $root.ActualHeight))
        $dc.Close()
        $bmp.Render($dv)
        $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder
        $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bmp))
        $fs = [IO.File]::Create((Join-Path $Snapshot "$name.png")); $enc.Save($fs); $fs.Close()
        $Win.Height = 760
    }
    $Win.Close()
    return
}
$null = $Win.ShowDialog()
