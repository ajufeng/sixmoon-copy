# The preload in a window of its own, in the style of the F1 menu: the preload runs hidden, its lines
# go to the log, and the window shows its three steps (the shaders translated, the pipelines made, the
# library filled) with a bar, the time taken and an estimate of the time left. Closed (or CANCEL), the
# preload stops; what it did is kept. Dot-sourced by play-foxhound.ps1; Invoke-PreloadWindow returns
# the preload's exit code, or $null when no window could be shown (the caller then runs it as before).
#
# Test without a preload: Invoke-PreloadWindow -FilePath powershell.exe -Arguments @('-NoProfile', '-File', 'fake.ps1')

function Get-PreloadTexts([string]$lang) {
    $l = if ($lang -like 'pt*') { 0 } elseif ($lang -like 'es*') { 2 } else { 1 }
    $t = @{
        Title      = @('PRÉ-TRADUZINDO OS SHADERS', 'PRELOADING THE SHADERS', 'PRETRADUCIENDO LOS SHADERS')
        Step1      = @('Etapa 1 de 3 · traduzindo os shaders do jogo', 'Step 1 of 3 · translating the game''s shaders', 'Paso 1 de 3 · traduciendo los shaders del juego')
        Step2      = @('Etapa 2 de 3 · montando as pipelines na placa de vídeo', 'Step 2 of 3 · making the pipelines on the graphics card', 'Paso 2 de 3 · montando las pipelines en la tarjeta gráfica')
        Step3      = @('Etapa 3 de 3 · guardando o que o jogo usa ao carregar', 'Step 3 of 3 · storing what the game uses while loading', 'Paso 3 de 3 · guardando lo que el juego usa al cargar')
        Starting   = @('Começando...', 'Starting...', 'Empezando...')
        Shaders    = @('{0} shaders', '{0} shaders', '{0} shaders')
        OfThem     = @('{0} de {1}', '{0} of {1}', '{0} de {1}')
        Elapsed    = @('{0} passados', '{0} so far', '{0} transcurridos')
        Left       = @('faltam uns {0}', 'about {0} left', 'faltan unos {0}')
        Tip        = @('Pode deixar o PC trabalhando: no fim o jogo abre sozinho. Fechar aqui para no meio, e o que já foi feito fica guardado.', 'Leave the PC to it: the game starts by itself at the end. Closing this stops it; what is done is kept.', 'Deja el PC trabajando: al final el juego se abre solo. Cerrar aquí lo detiene, y lo ya hecho queda guardado.')
        Cancel     = @('CANCELAR', 'CANCEL', 'CANCELAR')
        Done       = @('Pronto! Abrindo o jogo...', 'Done! Starting the game...', '¡Listo! Abriendo el juego...')
        Stopped    = @('Parado. O que foi feito ficou guardado. Abrindo o jogo...', 'Stopped. What was done is kept. Starting the game...', 'Detenido. Lo hecho quedó guardado. Abriendo el juego...')
        Failed     = @('A pré-tradução parou com erro {0}. Abrindo o jogo...', 'The preload ended with error {0}. Starting the game...', 'La pretraducción terminó con error {0}. Abriendo el juego...')
        Min        = @('{0} min', '{0} min', '{0} min')
        Sec        = @('{0} s', '{0} s', '{0} s')
    }
    $out = @{}
    foreach ($k in $t.Keys) { $out[$k] = $t[$k][$l] }
    $out
}

function Format-Span([double]$seconds, $tx) {
    if ($seconds -lt 60) { return ($tx.Sec -f [int][Math]::Max(1, [Math]::Round($seconds))) }
    return ($tx.Min -f [int][Math]::Ceiling($seconds / 60))
}

# Shaders the last preload translated: the first step's total (it does not print one).
function Get-PreloadEstimate([string]$statsFile) {
    try { if (Test-Path -LiteralPath $statsFile) { $n = [int](Get-Content -LiteralPath $statsFile -TotalCount 1); if ($n -gt 1000) { return $n } } } catch {}
    25000
}

function Invoke-PreloadWindow {
    param(
        [Parameter(Mandatory)][string]$FilePath,
        [string[]]$Arguments = @(),
        [IO.StreamWriter]$Writer,
        [string]$Lang = (Get-UICulture).Name,
        [string]$StatsFile = (Join-Path $env:LOCALAPPDATA 'sixmoon\preload-shaders.txt')
    )
    try {
        Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase -ErrorAction Stop
    } catch { return $null }
    $tx = Get-PreloadTexts $Lang
    $estimate = Get-PreloadEstimate $StatsFile
    $out = [IO.Path]::GetTempFileName(); $err = [IO.Path]::GetTempFileName()
    $quoted = $Arguments | ForEach-Object { if ($_ -match '[\s"]') { '"' + ($_ -replace '"', '\"') + '"' } else { $_ } }
    try {
        $proc = Start-Process -FilePath $FilePath -ArgumentList $quoted -RedirectStandardOutput $out -RedirectStandardError $err -WindowStyle Hidden -PassThru -ErrorAction Stop
    } catch { return $null }
    # (Without the handle taken now, Windows PowerShell gives no exit code at the end.)
    $null = $proc.Handle

    $xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="sixmoon" Width="760" Height="400" WindowStartupLocation="CenterScreen"
        WindowStyle="None" ResizeMode="NoResize" AllowsTransparency="True" Background="Transparent" Topmost="False">
  <Border CornerRadius="10" Background="#2A1A3C" BorderBrush="#4A3560" BorderThickness="1">
    <Grid Margin="44,0,44,30">
      <Grid.RowDefinitions>
        <RowDefinition Height="6"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/>
        <RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="*"/><RowDefinition Height="Auto"/>
      </Grid.RowDefinitions>
      <Border Grid.Row="0" Background="#F35DAA" Margin="-44,0,-44,0" CornerRadius="10,10,0,0"/>
      <TextBlock Grid.Row="1" Text="SIXMOON" Margin="0,26,0,0" FontFamily="Bahnschrift SemiBold Condensed" FontSize="18" Foreground="#D6C8E4"/>
      <TextBlock Grid.Row="2" x:Name="Title" Margin="0,2,0,0" FontFamily="Bahnschrift SemiBold Condensed" FontSize="38" Foreground="White"/>
      <TextBlock Grid.Row="3" x:Name="Step" Margin="0,18,0,0" FontFamily="Segoe UI" FontSize="18" Foreground="White"/>
      <Grid Grid.Row="4" Margin="0,16,0,0" Height="14">
        <Border Background="#1A1026" CornerRadius="7"/>
        <Border x:Name="Fill" Background="#F35DAA" CornerRadius="7" HorizontalAlignment="Left" Width="0"/>
      </Grid>
      <Grid Grid.Row="5" Margin="0,12,0,0">
        <TextBlock x:Name="Detail" FontFamily="Segoe UI" FontSize="16" Foreground="#D6C8E4" HorizontalAlignment="Left"/>
        <TextBlock x:Name="Percent" FontFamily="Bahnschrift SemiBold Condensed" FontSize="22" Foreground="White" HorizontalAlignment="Right"/>
      </Grid>
      <TextBlock Grid.Row="6" x:Name="Tip" Margin="0,22,0,0" FontFamily="Segoe UI" FontSize="14" Foreground="#B9A8CC" TextWrapping="Wrap"/>
      <Button Grid.Row="7" x:Name="Cancel" HorizontalAlignment="Right" Padding="26,8" Cursor="Hand"
              FontFamily="Bahnschrift SemiBold Condensed" FontSize="20" Foreground="White" Background="#4A3560" BorderThickness="0"/>
    </Grid>
  </Border>
</Window>
'@
    try { $win = [Windows.Markup.XamlReader]::Parse($xaml) } catch { $win = $null; $script:PreloadWindowError = $_.Exception.Message }
    if (-not $win) {
        # No window: wait here as the console did.
        $proc.WaitForExit()
        foreach ($f in $out, $err) { if ($Writer) { Get-Content -LiteralPath $f | ForEach-Object { $Writer.WriteLine("# preload: $_") } }; Remove-Item -LiteralPath $f -ErrorAction SilentlyContinue }
        return $proc.ExitCode
    }
    $ui = @{}
    foreach ($n in 'Title', 'Step', 'Fill', 'Detail', 'Percent', 'Tip', 'Cancel') { $ui[$n] = $win.FindName($n) }
    $ui.Title.Text = $tx.Title; $ui.Step.Text = $tx.Starting; $ui.Tip.Text = $tx.Tip; $ui.Cancel.Content = $tx.Cancel
    $win.Add_MouseLeftButtonDown({ try { $win.DragMove() } catch {} })

    $state = @{
        began = Get-Date; step = 0; shaders = 0; done2 = 0; total2 = 0; done3 = 0; total3 = 0
        stepBegan = Get-Date; cancelled = $false; finished = $false; closeAt = $null
        readers = @(foreach ($f in $out, $err) { [IO.StreamReader]::new([IO.FileStream]::new($f, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete)) })
        partial = @('', '')
    }
    $ui.Cancel.Add_Click({
        $state.cancelled = $true
        try { if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue } } catch {}
    })
    $win.Add_Closing({
        if (-not $state.finished) {
            $state.cancelled = $true
            try { if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue } } catch {}
        }
    })

    $readLines = {
        $lines = @()
        for ($i = 0; $i -lt 2; $i++) {
            $text = $state.readers[$i].ReadToEnd()
            if (-not $text) { continue }
            $text = $state.partial[$i] + $text
            $parts = $text -split "`r?`n"
            $state.partial[$i] = $parts[-1]
            if ($parts.Count -gt 1) { $lines += $parts[0..($parts.Count - 2)] }
        }
        $lines
    }
    # Thousands as the language writes them (52.000 in Portuguese and Spanish).
    $culture = try { [Globalization.CultureInfo]::GetCultureInfo($(if ($Lang -like 'pt*') { 'pt-BR' } elseif ($Lang -like 'es*') { 'es-ES' } else { 'en-US' })) } catch { [Globalization.CultureInfo]::InvariantCulture }
    $fmt = { param($n) $n.ToString('N0', $culture) }
    $tick = {
        foreach ($raw in (& $readLines)) {
            $line = $raw -replace ([string][char]27 + '\[[0-9;]*m'), ''
            if ($Writer) { $Writer.WriteLine("# preload: $line") }
            if ($line -match '^(\d+) shaders in the cache') {
                if ($state.step -lt 1) { $state.step = 1; $state.stepBegan = Get-Date }
                $state.shaders = [int]$Matches[1]
            } elseif ($line -match '(\d+) to make, \d+ process') {
                $state.step = 2; $state.stepBegan = Get-Date; $state.total2 = [int]$Matches[1]
            } elseif ($line -match '^(\d+) of (\d+), \d+ s$') {
                if ($state.step -lt 2) { $state.step = 2; $state.stepBegan = Get-Date }
                $state.done2 = [int]$Matches[1]; $state.total2 = [int]$Matches[2]
            } elseif ($line -match '^into the pipeline library: (\d+) pipelines') {
                $state.step = 3; $state.stepBegan = Get-Date; $state.total3 = [int]$Matches[1]
            } elseif ($line -match '^(\d+) of (\d+) in the library, \d+ s') {
                $state.step = 3; $state.done3 = [int]$Matches[1]; $state.total3 = [int]$Matches[2]
            }
        }
        # Share of the whole: the translation a quarter, the pipelines most, the library the rest.
        $f1 = [Math]::Min(1.0, $state.shaders / [double]$estimate)
        $f2 = if ($state.total2 -gt 0) { [Math]::Min(1.0, $state.done2 / [double]$state.total2) } else { 0 }
        $f3 = if ($state.total3 -gt 0) { [Math]::Min(1.0, $state.done3 / [double]$state.total3) } else { 0 }
        switch ($state.step) {
            0 { $frac = 0; $ui.Step.Text = $tx.Starting; $detail = '' }
            1 { $frac = 0.25 * $f1; $ui.Step.Text = $tx.Step1; $detail = $tx.Shaders -f (& $fmt $state.shaders); $sf = $f1 }
            2 { $frac = 0.25 + 0.6 * $f2; $ui.Step.Text = $tx.Step2; $detail = $tx.OfThem -f (& $fmt $state.done2), (& $fmt $state.total2); $sf = $f2 }
            3 { $frac = 0.85 + 0.15 * $f3; $ui.Step.Text = $tx.Step3; $detail = $tx.OfThem -f (& $fmt $state.done3), (& $fmt $state.total3); $sf = $f3 }
        }
        $elapsed = ((Get-Date) - $state.began).TotalSeconds
        $parts = @()
        if ($detail) { $parts += $detail }
        $parts += ($tx.Elapsed -f (Format-Span $elapsed $tx))
        if ($frac -gt 0.03 -and $elapsed -gt 20) { $parts += ($tx.Left -f (Format-Span ($elapsed / $frac - $elapsed) $tx)) }
        $ui.Detail.Text = $parts -join '   ·   '
        $ui.Percent.Text = '{0:N0}%' -f (100 * $frac)
        $width = $ui.Fill.Parent.ActualWidth
        if ($width -gt 0) { $ui.Fill.Width = [Math]::Max(14, $width * $frac) }

        if ($proc.HasExited -and -not $state.finished) {
            foreach ($raw in (& $readLines)) { if ($Writer) { $Writer.WriteLine("# preload: $raw") } }
            $state.finished = $true
            $ui.Cancel.IsEnabled = $false
            if ($state.cancelled) { $ui.Step.Text = $tx.Stopped }
            elseif ($proc.ExitCode -ne 0) { $ui.Step.Text = $tx.Failed -f $proc.ExitCode }
            else {
                $ui.Step.Text = $tx.Done; $ui.Fill.Width = $width; $ui.Percent.Text = '100%'
                if ($state.shaders -gt 1000) { try { Set-Content -LiteralPath $StatsFile -Value $state.shaders -ErrorAction SilentlyContinue } catch {} }
            }
            $state.closeAt = (Get-Date).AddSeconds(2)
        }
        if ($state.closeAt -and (Get-Date) -ge $state.closeAt) { $timer.Stop(); $win.Close() }
    }
    $timer = [Windows.Threading.DispatcherTimer]::new()
    $timer.Interval = [TimeSpan]::FromMilliseconds(400)
    $timer.Add_Tick($tick)
    $timer.Start()
    [void]$win.ShowDialog()
    $timer.Stop()
    if (-not $proc.HasExited) { try { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue } catch {} ; $proc.WaitForExit() }
    foreach ($r in $state.readers) { $r.Dispose() }
    Remove-Item -LiteralPath $out, $err -ErrorAction SilentlyContinue
    if ($state.cancelled) { return -1 }
    $proc.ExitCode
}
