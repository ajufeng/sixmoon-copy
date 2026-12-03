# sixmoon's updater (`sixmoon update`, from the launcher's "Update now"): once every sixmoon.exe of
# this folder has ended, the newest release's zip from the project's GitHub page is downloaded,
# checked against the size (and the SHA-256, where GitHub gives one) GitHub lists for it, and
# unpacked over the program's folder. The saves, settings, keys and shaders in
# %LOCALAPPDATA%\sixmoon are not touched. Then the launcher starts again. A small window says
# how far it is, in the launcher's language.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [string]$Lang = 'en',
    [string]$Repo = 'srmooon/sixmoon'
)

$ErrorActionPreference = 'Stop'
# What it did, for a bug report: logs\update.log.
try { Start-Transcript -LiteralPath (Join-Path $env:LOCALAPPDATA 'sixmoon\logs\update.log') -Force | Out-Null } catch {}
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

$i = if ($Lang -like 'pt*') { 0 } elseif ($Lang -like 'es*') { 2 } else { 1 }
function Say([string[]]$Texts) { return $Texts[$i] }

$form = New-Object System.Windows.Forms.Form
$form.Text = 'sixmoon'
$form.Width = 520; $form.Height = 170
$form.StartPosition = 'CenterScreen'
$form.FormBorderStyle = 'FixedDialog'; $form.MaximizeBox = $false; $form.MinimizeBox = $false
$form.BackColor = [Drawing.Color]::FromArgb(14, 11, 26); $form.ForeColor = [Drawing.Color]::FromArgb(237, 231, 255)
$form.TopMost = $true
$label = New-Object System.Windows.Forms.Label
$label.AutoSize = $false; $label.Width = 470; $label.Height = 50; $label.Left = 20; $label.Top = 18
$label.Font = New-Object Drawing.Font('Segoe UI', 11)
$form.Controls.Add($label)
$bar = New-Object System.Windows.Forms.ProgressBar
$bar.Left = 20; $bar.Top = 78; $bar.Width = 465; $bar.Height = 18; $bar.Minimum = 0; $bar.Maximum = 100
$form.Controls.Add($bar)
# The title bar dark like the launcher's (Windows 11: its colours; Windows 10 since 20H1: dark mode).
try {
    Add-Type -Namespace Sixmoon -Name Dwm -ErrorAction Stop -MemberDefinition '[System.Runtime.InteropServices.DllImport("dwmapi.dll")] public static extern int DwmSetWindowAttribute(System.IntPtr window, int attribute, ref int value, int size);'
    $dark = 1; $caption = 0x001A0B0E; $text = 0x00FFE7ED   # COLORREF 0x00BBGGRR: #0E0B1A, #EDE7FF
    [void][Sixmoon.Dwm]::DwmSetWindowAttribute($form.Handle, 20, [ref]$dark, 4)
    [void][Sixmoon.Dwm]::DwmSetWindowAttribute($form.Handle, 35, [ref]$caption, 4)
    [void][Sixmoon.Dwm]::DwmSetWindowAttribute($form.Handle, 36, [ref]$text, 4)
} catch {}
$form.Show()

function Show-Step([string]$Text, [int]$Percent = -1) {
    $label.Text = $Text
    if ($Percent -ge 0) { $bar.Value = [Math]::Min(100, [Math]::Max(0, $Percent)) }
    [System.Windows.Forms.Application]::DoEvents()
}

function Stop-WithError([string]$Text) {
    $form.Hide()
    [System.Windows.Forms.MessageBox]::Show($Text, 'sixmoon', 'OK', 'Warning') | Out-Null
    if (Test-Path -LiteralPath $Exe) { Start-Process -FilePath $Exe }
    exit 1
}

try {
    $folder = Split-Path -Parent $Exe

    # 1. Every sixmoon.exe of this folder (the launcher that asked, a game) has ended.
    Show-Step (Say @('Esperando o sixmoon fechar...', 'Waiting for sixmoon to close...', 'Esperando a que sixmoon se cierre...')) 2
    $deadline = (Get-Date).AddSeconds(60)
    while ($true) {
        $open = @(Get-Process -Name 'sixmoon' -ErrorAction SilentlyContinue | Where-Object { $_.Path -and ([IO.Path]::GetFullPath($_.Path) -eq [IO.Path]::GetFullPath($Exe)) })
        if ($open.Count -eq 0) { break }
        if ((Get-Date) -gt $deadline) {
            Stop-WithError (Say @('O sixmoon (ou o jogo) ainda está aberto. Feche e tente de novo.', 'sixmoon (or the game) is still open. Close it and try again.', 'sixmoon (o el juego) sigue abierto. Ciérralo e inténtalo de nuevo.'))
        }
        Start-Sleep -Milliseconds 300
        [System.Windows.Forms.Application]::DoEvents()
    }

    # 2. The newest release and its zip.
    Show-Step (Say @('Procurando a versão nova no GitHub...', 'Looking for the new version on GitHub...', 'Buscando la versión nueva en GitHub...')) 5
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ 'User-Agent' = 'sixmoon-updater' } -TimeoutSec 20
    $asset = @($release.assets | Where-Object { $_.name -like 'sixmoon-*-windows.zip' }) | Select-Object -First 1
    if (-not $asset) { Stop-WithError (Say @('A versão nova ainda não tem o zip para baixar.', 'The new version has no zip to download yet.', 'La versión nueva aún no tiene el zip para descargar.')) }
    $url = [string]$asset.browser_download_url
    if ($url -notlike "https://github.com/$Repo/releases/download/*") { Stop-WithError "Unexpected download address: $url" }

    $work = Join-Path $env:LOCALAPPDATA 'sixmoon\update'
    if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $work | Out-Null
    $zip = Join-Path $work $asset.name

    # 3. The download, with its progress.
    # (Asynchronous, with the window kept alive while it runs: a plain download froze it.)
    Add-Type -AssemblyName System.Net.Http
    $what = Say @('Baixando {0} ({1:N0} MB)...', 'Downloading {0} ({1:N0} MB)...', 'Descargando {0} ({1:N0} MB)...')
    function Wait-Task($Task) {
        while (-not $Task.IsCompleted) { Start-Sleep -Milliseconds 100; [System.Windows.Forms.Application]::DoEvents() }
        if ($Task.IsFaulted) { throw $Task.Exception.GetBaseException() }
        return $Task.Result
    }
    $http = New-Object System.Net.Http.HttpClient
    $http.Timeout = [TimeSpan]::FromMinutes(10)
    $http.DefaultRequestHeaders.UserAgent.ParseAdd('sixmoon-updater')
    try {
        $response = Wait-Task ($http.GetAsync($url, [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead))
        if (-not $response.IsSuccessStatusCode) { throw "HTTP $([int]$response.StatusCode)" }
        $source = Wait-Task ($response.Content.ReadAsStreamAsync())
        $target = [IO.File]::Create($zip)
        try {
            $copy = $source.CopyToAsync($target)
            while (-not $copy.IsCompleted) {
                Show-Step ($what -f $release.tag_name, ($asset.size / 1MB)) (5 + [int](80 * $target.Position / [Math]::Max(1, [int64]$asset.size)))
                Start-Sleep -Milliseconds 150
            }
            if ($copy.IsFaulted) { throw $copy.Exception.GetBaseException() }
        } finally { $target.Close(); $source.Close() }
    } catch {
        Stop-WithError ((Say @('O download falhou: {0}', 'The download failed: {0}', 'La descarga falló: {0}')) -f $_.Exception.Message)
    } finally { $http.Dispose() }

    # 4. What arrived is what GitHub lists.
    Show-Step (Say @('Conferindo o arquivo...', 'Checking the file...', 'Comprobando el archivo...')) 86
    $got = (Get-Item -LiteralPath $zip).Length
    if ($got -ne [int64]$asset.size) { Stop-WithError ((Say @('O arquivo chegou incompleto ({0} de {1} bytes).', 'The file arrived incomplete ({0} of {1} bytes).', 'El archivo llegó incompleto ({0} de {1} bytes).')) -f $got, $asset.size) }
    if ($asset.digest -and ([string]$asset.digest) -like 'sha256:*') {
        $want = ([string]$asset.digest).Substring(7).ToLowerInvariant()
        $have = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($have -ne $want) { Stop-WithError (Say @('O arquivo baixado não confere com o do GitHub. Nada foi trocado.', 'The downloaded file does not match GitHub''s. Nothing was replaced.', 'El archivo descargado no coincide con el de GitHub. No se cambió nada.')) }
    }

    # 5. Unpacked beside, then put over the program's folder.
    Show-Step (Say @('Instalando...', 'Installing...', 'Instalando...')) 90
    $new = Join-Path $work 'files'
    Expand-Archive -LiteralPath $zip -DestinationPath $new -Force
    if (-not (Test-Path -LiteralPath (Join-Path $new 'sixmoon.exe'))) { Stop-WithError 'The zip holds no sixmoon.exe.' }
    $old = "$Exe.old"
    if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old -Force }
    Rename-Item -LiteralPath $Exe -NewName (Split-Path -Leaf $old)
    try {
        foreach ($item in Get-ChildItem -LiteralPath $new) {
            Copy-Item -LiteralPath $item.FullName -Destination $folder -Recurse -Force
        }
    } catch {
        # The old program back, so sixmoon still starts.
        if (-not (Test-Path -LiteralPath $Exe)) { Rename-Item -LiteralPath $old -NewName (Split-Path -Leaf $Exe) }
        throw
    }
    Remove-Item -LiteralPath $old -Force -ErrorAction SilentlyContinue
    # (The zip's program is sixmoon.exe, whatever this one was called.)
    $Exe = Join-Path $folder 'sixmoon.exe'

    # 6. Windows' list of installed apps shows the new version (when sixmoon is installed here).
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\sixmoon'
    $place = (Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).InstallLocation
    if ($place -and ([IO.Path]::GetFullPath($place).TrimEnd('\') -eq [IO.Path]::GetFullPath($folder).TrimEnd('\'))) {
        Start-Process -FilePath $Exe -ArgumentList 'install' -WindowStyle Hidden -Wait
    }
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue

    Show-Step ((Say @('Pronto: sixmoon {0}. Abrindo...', 'Done: sixmoon {0}. Opening...', 'Listo: sixmoon {0}. Abriendo...')) -f $release.tag_name) 100
    Start-Sleep -Milliseconds 900
    $form.Close()
    Start-Process -FilePath $Exe
} catch {
    Stop-WithError ((Say @('A atualização falhou: {0}', 'The update failed: {0}', 'La actualización falló: {0}')) -f $_.Exception.Message)
}
