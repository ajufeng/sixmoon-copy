# sixmoon's installer window (sixmoon-setup.exe, apps\sixmoon-setup): downloads the newest
# release's zip from the project's GitHub page, checks it against the size and SHA-256 GitHub
# lists for it, unpacks it and runs its `sixmoon.exe install` (the program into
# %LOCALAPPDATA%\Programs\sixmoon, the Start menu and, if asked, the desktop, Windows' list of
# installed apps). The saves, settings and shaders in %LOCALAPPDATA%\sixmoon are not touched.
# In the launcher's look, in Portuguese (Brazil), English or Spanish as Windows is.
#
# -Test <folder>: installs into that folder only (no shortcuts, nothing in Windows' list).
# -Zip <file>: a release zip already on disk instead of the download.
# -Snapshot <folder>: each page saved as a picture there, then closes (nothing is installed).
# -Go: starts at once, without being shown in front, and closes when done (exit code 0 or 1).
param(
    [string]$Pictures = '',
    [string]$Repo = 'srmooon/sixmoon',
    [string]$Test = '',
    [string]$Zip = '',
    [string]$Lang = '',
    [string]$Snapshot = '',
    [switch]$Go
)

$ErrorActionPreference = 'Stop'
# What it did, for a bug report: %TEMP%\sixmoon-setup.log.
if (-not $Snapshot) { try { Start-Transcript -LiteralPath (Join-Path $env:TEMP 'sixmoon-setup.log') -Force | Out-Null } catch {} }
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Net.Http, System.IO.Compression.FileSystem

if (-not $Lang) { $Lang = [Globalization.CultureInfo]::CurrentUICulture.Name }
$L = if ($Lang -like 'pt*') { 0 } elseif ($Lang -like 'es*') { 2 } else { 1 }
function Say([string[]]$Texts) { return $Texts[$L] }

$Words = @{
    Install     = @('Instalar o sixmoon', 'Install sixmoon', 'Instalar sixmoon')
    Update      = @('Atualizar o sixmoon', 'Update sixmoon', 'Actualizar sixmoon')
    Tagline     = @('O seu dump de Xbox Series rodando nativo no PC', 'Your own Xbox Series dump running natively on PC', 'Tu propio dump de Xbox Series corriendo nativo en PC')
    Looking     = @('Procurando a versão mais nova...', 'Looking for the newest version...', 'Buscando la versión más nueva...')
    Newest      = @('Versão {0}, direto do GitHub do projeto', 'Version {0}, straight from the project''s GitHub', 'Versión {0}, directo del GitHub del proyecto')
    FromZip     = @('Versão {0}, do arquivo {1}', 'Version {0}, from the file {1}', 'Versión {0}, del archivo {1}')
    NoNet       = @('Não deu para ver a versão agora. Dá para tentar mesmo assim.', 'Could not see the version right now. You can try anyway.', 'No se pudo ver la versión ahora. Puedes intentarlo igual.')
    Where       = @('Vai para a pasta de programas do Windows, com atalho no menu Iniciar e na lista de aplicativos instalados. Seus saves e configurações não mudam.', 'It goes into Windows'' programs folder, with a shortcut in the Start menu and an entry in the list of installed apps. Your saves and settings stay as they are.', 'Va a la carpeta de programas de Windows, con acceso directo en el menú Inicio y en la lista de aplicaciones instaladas. Tus partidas y ajustes no cambian.')
    Have        = @('Você tem a {0} instalada: ela é trocada pela nova. Seus saves e configurações não mudam.', 'You have {0} installed: it is replaced by the new one. Your saves and settings stay as they are.', 'Tienes la {0} instalada: se cambia por la nueva. Tus partidas y ajustes no cambian.')
    Desktop     = @('Criar atalho na área de trabalho', 'Add a shortcut to the desktop', 'Crear acceso directo en el escritorio')
    Nvidia      = @('Feito para placas de vídeo NVIDIA.', 'Made for NVIDIA graphics cards.', 'Hecho para tarjetas gráficas NVIDIA.')
    Go          = @('Instalar', 'Install', 'Instalar')
    GoUpdate    = @('Atualizar', 'Update', 'Actualizar')
    Installing  = @('Instalando o sixmoon {0}', 'Installing sixmoon {0}', 'Instalando sixmoon {0}')
    StepGet     = @('Baixar', 'Download', 'Descargar')
    StepCheck   = @('Conferir', 'Check', 'Comprobar')
    StepPut     = @('Instalar', 'Install', 'Instalar')
    Close1st    = @('Feche o sixmoon (e o jogo) para continuar...', 'Close sixmoon (and the game) to go on...', 'Cierra sixmoon (y el juego) para seguir...')
    Getting     = @('Baixando...  {0:N1} de {1:N1} MB', 'Downloading...  {0:N1} of {1:N1} MB', 'Descargando...  {0:N1} de {1:N1} MB')
    Checking    = @('Conferindo se o arquivo é igual ao do GitHub...', 'Checking the file is the same as GitHub''s...', 'Comprobando que el archivo es igual al de GitHub...')
    Putting     = @('Colocando o sixmoon no lugar...', 'Putting sixmoon in place...', 'Poniendo sixmoon en su lugar...')
    Done        = @('Pronto!', 'All set!', '¡Listo!')
    DoneText    = @('O sixmoon {0} está instalado. Você acha ele no menu Iniciar.', 'sixmoon {0} is installed. You will find it in the Start menu.', 'sixmoon {0} está instalado. Lo encuentras en el menú Inicio.')
    DoneDesk    = @('O sixmoon {0} está instalado. Você acha ele no menu Iniciar e na área de trabalho.', 'sixmoon {0} is installed. You will find it in the Start menu and on the desktop.', 'sixmoon {0} está instalado. Lo encuentras en el menú Inicio y en el escritorio.')
    DoneTest    = @('Modo de teste: instalado só em {0}.', 'Test mode: installed into {0} only.', 'Modo de prueba: instalado solo en {0}.')
    Open        = @('Abrir o sixmoon', 'Open sixmoon', 'Abrir sixmoon')
    Close       = @('Fechar', 'Close', 'Cerrar')
    Failed      = @('Não deu certo', 'That did not work', 'No funcionó')
    Again       = @('Tentar de novo', 'Try again', 'Intentar de nuevo')
    ByHand      = @('Você também pode baixar o zip na página do projeto', 'You can also download the zip from the project''s page', 'También puedes descargar el zip en la página del proyecto')
    ErrNet      = @('Não deu para falar com o GitHub. Veja se a internet está ligada. ({0})', 'Could not reach GitHub. Check that the internet is on. ({0})', 'No se pudo hablar con GitHub. Revisa que internet esté encendido. ({0})')
    ErrNoZip    = @('A versão mais nova ainda não tem o zip para baixar. Tente daqui a pouco.', 'The newest version has no zip to download yet. Try again in a little while.', 'La versión más nueva aún no tiene el zip. Inténtalo en un rato.')
    ErrGet      = @('O download parou no meio. ({0})', 'The download stopped halfway. ({0})', 'La descarga se cortó. ({0})')
    ErrShort    = @('O arquivo chegou incompleto ({0:N0} de {1:N0} bytes).', 'The file arrived incomplete ({0:N0} of {1:N0} bytes).', 'El archivo llegó incompleto ({0:N0} de {1:N0} bytes).')
    ErrHash     = @('O arquivo baixado não é igual ao do GitHub, então nada foi instalado.', 'The downloaded file is not the same as GitHub''s, so nothing was installed.', 'El archivo descargado no es igual al de GitHub, así que no se instaló nada.')
    ErrPut      = @('A instalação falhou: {0}', 'The install failed: {0}', 'La instalación falló: {0}')
    TestMode    = @('MODO DE TESTE', 'TEST MODE', 'MODO DE PRUEBA')
}
function Tx([string]$Key) { return $Words[$Key][$L] }

# ---------------------------------------------------------------- window -------------------------

[xml]$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="sixmoon" Width="788" Height="498" WindowStyle="None" AllowsTransparency="True"
        Background="Transparent" ResizeMode="NoResize" WindowStartupLocation="CenterScreen"
        Foreground="#EDE7FF" FontFamily="Segoe UI" FontSize="14" UseLayoutRounding="True">
  <Window.Resources>
    <LinearGradientBrush x:Key="PinkGrad" StartPoint="0,0" EndPoint="1,1">
      <GradientStop Color="#F9A8D4" Offset="0"/>
      <GradientStop Color="#EC4899" Offset="1"/>
    </LinearGradientBrush>
    <Style x:Key="Primary" TargetType="Button">
      <Setter Property="Foreground" Value="#2A0A1E"/>
      <Setter Property="FontWeight" Value="Bold"/>
      <Setter Property="FontSize" Value="17"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Margin" Value="0,0,12,0"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="b" Background="{StaticResource PinkGrad}" CornerRadius="14" Padding="34,13">
              <Border.Effect><DropShadowEffect Color="#EC4899" BlurRadius="28" ShadowDepth="0" Opacity="0.55"/></Border.Effect>
              <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Opacity" Value="0.88"/></Trigger>
              <Trigger Property="IsEnabled" Value="False"><Setter TargetName="b" Property="Opacity" Value="0.45"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style x:Key="Btn" TargetType="Button">
      <Setter Property="Foreground" Value="#EDE7FF"/>
      <Setter Property="FontSize" Value="15"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="b" Background="#2A2248" BorderBrush="#3D3370" BorderThickness="1" CornerRadius="12" Padding="24,12">
              <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Background" Value="#382D62"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style x:Key="Shut" TargetType="Button">
      <Setter Property="Foreground" Value="#CFC5F0"/>
      <Setter Property="FontSize" Value="13"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="b" Background="#00000000" CornerRadius="9" Width="34" Height="34">
              <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Background" Value="#5A2A4A"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style x:Key="Tick" TargetType="CheckBox">
      <Setter Property="Foreground" Value="#EDE7FF"/>
      <Setter Property="FontSize" Value="14"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="CheckBox">
            <StackPanel Orientation="Horizontal" Background="Transparent">
              <Border x:Name="box" Width="22" Height="22" CornerRadius="7" Background="#2A2248" BorderBrush="#4A3F80" BorderThickness="1">
                <TextBlock x:Name="mark" Text="&#x2713;" FontSize="14" FontWeight="Bold" Foreground="#2A0A1E" HorizontalAlignment="Center" VerticalAlignment="Center" Visibility="Collapsed"/>
              </Border>
              <ContentPresenter Margin="10,0,0,0" VerticalAlignment="Center"/>
            </StackPanel>
            <ControlTemplate.Triggers>
              <Trigger Property="IsChecked" Value="True">
                <Setter TargetName="box" Property="Background" Value="{StaticResource PinkGrad}"/>
                <Setter TargetName="box" Property="BorderBrush" Value="#F9A8D4"/>
                <Setter TargetName="mark" Property="Visibility" Value="Visible"/>
              </Trigger>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="box" Property="BorderBrush" Value="#F9A8D4"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
  </Window.Resources>
  <Grid Margin="14">
    <Border CornerRadius="20" Background="#0E0B1A">
      <Border.Effect><DropShadowEffect BlurRadius="22" ShadowDepth="0" Opacity="0.7" Color="#000000"/></Border.Effect>
    </Border>
    <Border x:Name="Frame" CornerRadius="20" Background="#0E0B1A" BorderBrush="#2E2650" BorderThickness="1">
      <Border CornerRadius="20">
        <Border.Background>
          <LinearGradientBrush StartPoint="0,0" EndPoint="1,0">
            <GradientStop Color="#F50E0B1A" Offset="0"/>
            <GradientStop Color="#D80E0B1A" Offset="0.44"/>
            <GradientStop Color="#300E0B1A" Offset="0.64"/>
            <GradientStop Color="#000E0B1A" Offset="1"/>
          </LinearGradientBrush>
        </Border.Background>
        <Grid>
          <Grid.RowDefinitions>
            <RowDefinition Height="Auto"/>
            <RowDefinition Height="*"/>
            <RowDefinition Height="Auto"/>
          </Grid.RowDefinitions>
          <DockPanel Grid.Row="0" Margin="38,24,18,0" LastChildFill="False">
            <Image x:Name="Logo" DockPanel.Dock="Left" Height="34"/>
            <Border x:Name="TestTag" DockPanel.Dock="Left" Margin="14,0,0,0" Padding="10,3" CornerRadius="8" Background="#F59E0B" VerticalAlignment="Center" Visibility="Collapsed">
              <TextBlock x:Name="TestText" Foreground="#1F1300" FontSize="11" FontWeight="Bold"/>
            </Border>
            <Button x:Name="Shut" DockPanel.Dock="Right" Style="{StaticResource Shut}" Content="&#x2715;" VerticalAlignment="Top"/>
          </DockPanel>
          <StackPanel x:Name="Body" Grid.Row="1" Margin="40,0,40,0" Width="400" HorizontalAlignment="Left" VerticalAlignment="Center"/>
          <TextBlock x:Name="Link" Grid.Row="2" Margin="40,0,0,22" Foreground="#8F84B8" FontSize="12" Cursor="Hand" HorizontalAlignment="Left"/>
        </Grid>
      </Border>
    </Border>
  </Grid>
</Window>
'@

$Win = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $xaml))
function Find([string]$Name) { return $Win.FindName($Name) }
$Body = Find 'Body'
$Brushes = New-Object Windows.Media.BrushConverter
function Brush([string]$Color) { return $Brushes.ConvertFromString($Color) }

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
$backdrop = New-Bitmap 'backdrop.jpg'
if ($backdrop) {
    $bg = New-Object Windows.Media.ImageBrush $backdrop
    $bg.Stretch = 'UniformToFill'; $bg.AlignmentX = 'Right'
    (Find 'Frame').Background = $bg
}
if ($Test) { (Find 'TestTag').Visibility = 'Visible'; (Find 'TestText').Text = Tx 'TestMode' }

$Releases = "https://github.com/$Repo/releases"
$link = Find 'Link'
$link.Text = "github.com/$Repo"
# (On the press, and taken: the window's dragging would swallow the release.)
$link.Add_MouseLeftButtonDown({ $_.Handled = $true; Start-Process $Releases })
$Win.Add_MouseLeftButtonDown({ try { $Win.DragMove() } catch {} })

# ---------------------------------------------------------------- small builders -----------------

function New-Text([string]$Text, [double]$Size = 14, [string]$Weight = 'Normal', [string]$Color = '#EDE7FF') {
    $t = New-Object Windows.Controls.TextBlock
    $t.Text = $Text; $t.FontSize = $Size; $t.FontWeight = $Weight; $t.Foreground = Brush $Color
    $t.TextWrapping = 'Wrap'
    return $t
}
function Add([Windows.UIElement]$Element) { $Body.Children.Add($Element) | Out-Null; return $Element }
function New-Button([string]$Text, [scriptblock]$OnClick, [string]$Style = 'Btn') {
    $b = New-Object Windows.Controls.Button
    $b.Content = $Text; $b.Style = $Win.Resources[$Style]; $b.Add_Click($OnClick)
    return $b
}
function New-Row {
    $r = New-Object Windows.Controls.StackPanel
    $r.Orientation = 'Horizontal'
    return $r
}
# A round badge: the pink check of the end, the red mark of an error.
function New-Badge([string]$Mark, [string]$From, [string]$To, [string]$Ink) {
    $b = New-Object Windows.Controls.Border
    $b.Width = 62; $b.Height = 62; $b.CornerRadius = 31; $b.HorizontalAlignment = 'Left'; $b.Margin = '0,0,0,18'
    $b.Background = New-Object Windows.Media.LinearGradientBrush ([Windows.Media.ColorConverter]::ConvertFromString($From)), ([Windows.Media.ColorConverter]::ConvertFromString($To)), 45.0
    $glow = New-Object Windows.Media.Effects.DropShadowEffect
    $glow.Color = [Windows.Media.ColorConverter]::ConvertFromString($To); $glow.BlurRadius = 30; $glow.ShadowDepth = 0; $glow.Opacity = 0.6
    $b.Effect = $glow
    $t = New-Text $Mark 30 'Bold' $Ink
    $t.HorizontalAlignment = 'Center'; $t.VerticalAlignment = 'Center'
    $b.Child = $t
    return $b
}

# Keeps the window drawn and answering while something long runs.
function Pump { $Win.Dispatcher.Invoke([Action]{}, [Windows.Threading.DispatcherPriority]::Background) }
function Wait-Task($Task) {
    while (-not $Task.IsCompleted) {
        Pump
        if ($script:Cancel) { throw 'cancel' }
        Start-Sleep -Milliseconds 40
    }
    if ($Task.IsFaulted) { throw $Task.Exception.GetBaseException() }
    if ($Task.IsCanceled) { throw 'cancel' }
    return $Task.Result
}

# ---------------------------------------------------------------- what is there ------------------

$Target = if ($Test) { [IO.Path]::GetFullPath($Test) } else { Join-Path $env:LOCALAPPDATA 'Programs\sixmoon' }
$script:Release = $null
$script:Asset = $null
$script:Version = ''
$script:Busy = $false
$script:Cancel = $false
$script:Desktop = $true
$script:Code = 0

# The version installed now, from its program's file (none: a new install).
function Get-Installed {
    $exe = Join-Path $Target 'sixmoon.exe'
    if (-not (Test-Path -LiteralPath $exe)) { return '' }
    $v = (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
    if ($v) { return [string]$v } else { return '?' }
}
$Installed = Get-Installed

$Http = New-Object System.Net.Http.HttpClient
$Http.Timeout = [TimeSpan]::FromMinutes(10)
$Http.DefaultRequestHeaders.UserAgent.ParseAdd('sixmoon-setup')
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

# The newest release and its zip, from GitHub's list.
function Get-Release {
    $text = Wait-Task ($Http.GetStringAsync("https://api.github.com/repos/$Repo/releases/latest"))
    $release = $text | ConvertFrom-Json
    $asset = @($release.assets | Where-Object { $_.name -like 'sixmoon-*-windows.zip' }) | Select-Object -First 1
    $script:Release = $release
    $script:Asset = $asset
    $script:Version = ([string]$release.tag_name).TrimStart('v')
}

# ---------------------------------------------------------------- pages --------------------------

$script:VersionLine = $null
$script:GoButton = $null

function Show-Welcome {
    $Body.Children.Clear()
    $title = if ($Installed) { Tx 'Update' } else { Tx 'Install' }
    (Add (New-Text $title 32 'SemiBold')).Margin = '0,0,0,6'
    (Add (New-Text (Tx 'Tagline') 15 'Normal' '#E9DDFF')).Margin = '0,0,0,18'
    $script:VersionLine = Add (New-Text (Tx 'Looking') 13 'SemiBold' '#F9A8D4')
    $script:VersionLine.Margin = '0,0,0,8'
    Set-VersionLine
    $where = if ($Installed) { (Tx 'Have') -f $Installed } else { Tx 'Where' }
    (Add (New-Text $where 14 'Normal' '#BDB2E0')).Margin = '0,0,0,18'
    $tick = New-Object Windows.Controls.CheckBox
    $tick.Style = $Win.Resources['Tick']; $tick.Content = Tx 'Desktop'; $tick.IsChecked = $script:Desktop
    $tick.Add_Click({ $script:Desktop = [bool]$this.IsChecked })
    if ($Test) { $tick.IsEnabled = $false; $tick.Opacity = 0.5 }
    (Add $tick).Margin = '0,0,0,26'
    $row = New-Row
    $goText = if ($Installed) { Tx 'GoUpdate' } else { Tx 'Go' }
    $script:GoButton = New-Button $goText { Start-Install } 'Primary'
    $row.Children.Add($script:GoButton) | Out-Null
    Add $row | Out-Null
    (Add (New-Text (Tx 'Nvidia') 12 'Normal' '#7E73A6')).Margin = '2,16,0,0'
}

function Set-VersionLine {
    if (-not $script:VersionLine) { return }
    if ($Zip) {
        $script:VersionLine.Text = (Tx 'FromZip') -f $script:Version, (Split-Path -Leaf $Zip)
    } elseif ($script:Version) {
        $script:VersionLine.Text = (Tx 'Newest') -f $script:Version
    } elseif ($script:LookFailed) {
        $script:VersionLine.Text = Tx 'NoNet'
    } else {
        $script:VersionLine.Text = Tx 'Looking'
    }
}

$script:StepDots = @()
$script:Status = $null
$script:Fill = $null
$script:Percent = $null
$BarWidth = 400

function Show-Working {
    $Body.Children.Clear()
    $v = if ($script:Version) { $script:Version } else { '' }
    (Add (New-Text (((Tx 'Installing') -f $v).Trim()) 28 'SemiBold')).Margin = '0,0,0,24'
    $steps = New-Row
    $steps.Margin = '0,0,0,26'
    $script:StepDots = @()
    $n = 0
    foreach ($name in @((Tx 'StepGet'), (Tx 'StepCheck'), (Tx 'StepPut'))) {
        $n++
        $dot = New-Object Windows.Controls.Border
        $dot.Width = 30; $dot.Height = 30; $dot.CornerRadius = 15; $dot.BorderThickness = 1.5
        $num = New-Text ([string]$n) 13 'Bold'
        $num.HorizontalAlignment = 'Center'; $num.VerticalAlignment = 'Center'
        $dot.Child = $num
        $label = New-Text $name 14 'SemiBold'
        $label.Margin = '10,0,0,0'; $label.VerticalAlignment = 'Center'
        $cell = New-Row
        $cell.Children.Add($dot) | Out-Null; $cell.Children.Add($label) | Out-Null
        if ($n -lt 3) {
            $line = New-Object Windows.Controls.Border
            $line.Width = 34; $line.Height = 2; $line.Margin = '14,0,14,0'; $line.Background = Brush '#3D3370'; $line.VerticalAlignment = 'Center'
            $cell.Children.Add($line) | Out-Null
        }
        $steps.Children.Add($cell) | Out-Null
        $script:StepDots += , @($dot, $num, $label)
    }
    Add $steps | Out-Null
    $script:Status = Add (New-Text '' 14 'Normal' '#BDB2E0')
    $script:Status.Margin = '0,0,0,12'
    $bar = New-Object Windows.Controls.Grid
    $bar.Width = $BarWidth; $bar.HorizontalAlignment = 'Left'; $bar.Height = 12
    $track = New-Object Windows.Controls.Border
    $track.CornerRadius = 6; $track.Background = Brush '#2A2248'
    $bar.Children.Add($track) | Out-Null
    $script:Fill = New-Object Windows.Controls.Border
    $script:Fill.CornerRadius = 6; $script:Fill.Background = $Win.Resources['PinkGrad']; $script:Fill.HorizontalAlignment = 'Left'; $script:Fill.Width = 0
    $glow = New-Object Windows.Media.Effects.DropShadowEffect
    $glow.Color = [Windows.Media.ColorConverter]::ConvertFromString('#EC4899'); $glow.BlurRadius = 16; $glow.ShadowDepth = 0; $glow.Opacity = 0.7
    $script:Fill.Effect = $glow
    $bar.Children.Add($script:Fill) | Out-Null
    Add $bar | Out-Null
    $script:Percent = Add (New-Text '0%' 13 'SemiBold' '#F9A8D4')
    $script:Percent.Margin = '0,10,0,0'
}

# Step 1 to 3 as it stands: the ones before it done (a pink check), it under way (pink ring).
function Set-Step([int]$Now) {
    for ($k = 0; $k -lt $script:StepDots.Count; $k++) {
        $dot, $num, $label = $script:StepDots[$k]
        if ($k + 1 -lt $Now) {
            $dot.Background = $Win.Resources['PinkGrad']; $dot.BorderBrush = Brush '#F9A8D4'
            $num.Text = [string][char]0x2713; $num.Foreground = Brush '#2A0A1E'; $label.Foreground = Brush '#EDE7FF'
        } elseif ($k + 1 -eq $Now) {
            $dot.Background = Brush '#2A1838'; $dot.BorderBrush = Brush '#F472B6'
            $num.Text = [string]($k + 1); $num.Foreground = Brush '#F9A8D4'; $label.Foreground = Brush '#F9A8D4'
        } else {
            $dot.Background = Brush '#1A1530'; $dot.BorderBrush = Brush '#3D3370'
            $num.Text = [string]($k + 1); $num.Foreground = Brush '#7E73A6'; $label.Foreground = Brush '#7E73A6'
        }
    }
}

function Set-Progress([string]$Text, [double]$Part) {
    if ($Text) { $script:Status.Text = $Text }
    $p = [Math]::Min(1.0, [Math]::Max(0.0, $Part))
    $script:Fill.Width = [Math]::Max(12, $BarWidth * $p)
    $script:Percent.Text = '{0:N0}%' -f (100 * $p)
    Pump
}

function Show-Done {
    $Body.Children.Clear()
    Add (New-Badge ([string][char]0x2713) '#F9A8D4' '#EC4899' '#2A0A1E') | Out-Null
    (Add (New-Text (Tx 'Done') 32 'SemiBold')).Margin = '0,0,0,10'
    $text = if ($Test) { (Tx 'DoneTest') -f $Target } elseif ($script:Desktop) { (Tx 'DoneDesk') -f $script:Version } else { (Tx 'DoneText') -f $script:Version }
    (Add (New-Text $text 15 'Normal' '#BDB2E0')).Margin = '0,0,0,28'
    $row = New-Row
    $open = New-Button (Tx 'Open') {
        $exe = Join-Path $Target 'sixmoon.exe'
        if (-not $Test -and (Test-Path -LiteralPath $exe)) { Start-Process -FilePath $exe -WorkingDirectory $Target }
        $Win.Close()
    } 'Primary'
    if ($Test) { $open.IsEnabled = $false }
    $row.Children.Add($open) | Out-Null
    $row.Children.Add((New-Button (Tx 'Close') { $Win.Close() })) | Out-Null
    Add $row | Out-Null
}

function Show-Error([string]$Text) {
    $Body.Children.Clear()
    Add (New-Badge '!' '#FCA5A5' '#EF4444' '#2A0A0A') | Out-Null
    (Add (New-Text (Tx 'Failed') 30 'SemiBold')).Margin = '0,0,0,10'
    (Add (New-Text $Text 14 'Normal' '#BDB2E0')).Margin = '0,0,0,26'
    $row = New-Row
    $row.Children.Add((New-Button (Tx 'Again') { Start-Install } 'Primary')) | Out-Null
    $row.Children.Add((New-Button (Tx 'Close') { $Win.Close() })) | Out-Null
    Add $row | Out-Null
    $by = Add (New-Text (Tx 'ByHand') 13 'Normal' '#F9A8D4')
    $by.Margin = '2,18,0,0'; $by.Cursor = 'Hand'; $by.TextDecorations = [Windows.TextDecorations]::Underline
    $by.Add_MouseLeftButtonDown({ $_.Handled = $true; Start-Process $Releases })
}

# ---------------------------------------------------------------- the install --------------------

function Start-Install {
    if ($script:Busy) { return }
    $script:Busy = $true
    $script:Cancel = $false
    $work = Join-Path $env:TEMP ('sixmoon-setup-files-' + [Guid]::NewGuid().ToString('N').Substring(0, 8))
    try {
        Show-Working
        Set-Step 1
        Set-Progress (Tx 'Looking') 0
        if ($Zip) {
            $file = [IO.Path]::GetFullPath($Zip)
        } else {
            if (-not $script:Asset) {
                try { Get-Release } catch { if ($script:Cancel) { throw } ; throw ((Tx 'ErrNet') -f $_.Exception.Message) }
                if (-not $script:Asset) { throw (Tx 'ErrNoZip') }
                Show-Working; Set-Step 1
            }
            $url = [string]$script:Asset.browser_download_url
            if ($url -notlike "https://github.com/$Repo/releases/download/*") { throw "Unexpected download address: $url" }
            New-Item -ItemType Directory -Force -Path $work | Out-Null
            $file = Join-Path $work ([string]$script:Asset.name)
            $size = [int64]$script:Asset.size
            try {
                $response = Wait-Task ($Http.GetAsync($url, [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead))
                if (-not $response.IsSuccessStatusCode) { throw "HTTP $([int]$response.StatusCode)" }
                $source = Wait-Task ($response.Content.ReadAsStreamAsync())
                $sink = [IO.File]::Create($file)
                try {
                    $copy = $source.CopyToAsync($sink)
                    while (-not $copy.IsCompleted) {
                        if ($script:Cancel) { throw 'cancel' }
                        Set-Progress ((Tx 'Getting') -f ($sink.Position / 1MB), ($size / 1MB)) (0.8 * $sink.Position / [Math]::Max(1, $size))
                        Start-Sleep -Milliseconds 60
                    }
                    if ($copy.IsFaulted) { throw $copy.Exception.GetBaseException() }
                } finally { $sink.Close(); $source.Close() }
            } catch {
                if ($script:Cancel) { throw }
                throw ((Tx 'ErrGet') -f $_.Exception.Message)
            }

            # What arrived is what GitHub lists.
            Set-Step 2
            Set-Progress (Tx 'Checking') 0.82
            $got = (Get-Item -LiteralPath $file).Length
            if ($got -ne $size) { throw ((Tx 'ErrShort') -f $got, $size) }
            if ($script:Asset.digest -and ([string]$script:Asset.digest) -like 'sha256:*') {
                $want = ([string]$script:Asset.digest).Substring(7).ToLowerInvariant()
                $have = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
                if ($have -ne $want) { throw (Tx 'ErrHash') }
            }
        }
        Set-Step 2
        Set-Progress (Tx 'Checking') 0.86
        $files = Join-Path $work 'files'
        if (Test-Path -LiteralPath $files) { Remove-Item -LiteralPath $files -Recurse -Force }
        New-Item -ItemType Directory -Force -Path $files | Out-Null
        [IO.Compression.ZipFile]::ExtractToDirectory($file, $files)
        $fresh = Join-Path $files 'sixmoon.exe'
        if (-not (Test-Path -LiteralPath $fresh)) { throw 'The zip holds no sixmoon.exe.' }
        if (-not $script:Version) { $script:Version = [string](Get-Item -LiteralPath $fresh).VersionInfo.ProductVersion }

        # Every sixmoon.exe of the installed folder (the launcher, a game) has ended.
        Set-Step 3
        while ($true) {
            $open = @(Get-Process -Name 'sixmoon' -ErrorAction SilentlyContinue | Where-Object {
                $_.Path -and ([IO.Path]::GetDirectoryName([IO.Path]::GetFullPath($_.Path)).TrimEnd('\') -eq $Target.TrimEnd('\'))
            })
            if ($open.Count -eq 0) { break }
            Set-Progress (Tx 'Close1st') 0.9
            for ($k = 0; $k -lt 10; $k++) { if ($script:Cancel) { throw 'cancel' }; Pump; Start-Sleep -Milliseconds 50 }
        }
        Set-Progress (Tx 'Putting') 0.92
        if ($Test) {
            New-Item -ItemType Directory -Force -Path $Target | Out-Null
            foreach ($item in Get-ChildItem -LiteralPath $files) { Copy-Item -LiteralPath $item.FullName -Destination $Target -Recurse -Force }
        } else {
            # sixmoon's own install: the files, the shortcuts, Windows' list of installed apps.
            $info = New-Object System.Diagnostics.ProcessStartInfo
            $info.FileName = $fresh
            $info.Arguments = if ($script:Desktop) { 'install --desktop' } else { 'install' }
            $info.WorkingDirectory = $files
            $info.UseShellExecute = $false; $info.CreateNoWindow = $true
            $info.RedirectStandardOutput = $true; $info.RedirectStandardError = $true
            $p = [Diagnostics.Process]::Start($info)
            $out = $p.StandardOutput.ReadToEndAsync(); $err = $p.StandardError.ReadToEndAsync()
            while (-not $p.HasExited) { Pump; Start-Sleep -Milliseconds 50 }
            $p.WaitForExit()
            $said = ([string]$err.Result + ' ' + [string]$out.Result).Trim()
            Write-Host "sixmoon install: exit $($p.ExitCode): $said"
            if ($p.ExitCode -ne 0) { throw ((Tx 'ErrPut') -f $said) }
        }
        if (-not (Test-Path -LiteralPath (Join-Path $Target 'sixmoon.exe'))) { throw ((Tx 'ErrPut') -f $Target) }
        Set-Step 4
        Set-Progress '' 1
        Start-Sleep -Milliseconds 350
        Show-Done
    } catch {
        if ($script:Cancel) { $Win.Close(); return }
        $text = if ($_.Exception.Message) { $_.Exception.Message } else { [string]$_ }
        Write-Host "setup failed: $text"
        $script:Code = 1
        Show-Error $text
    } finally {
        $script:Busy = $false
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    }
}

(Find 'Shut').Add_Click({ if ($script:Busy) { $script:Cancel = $true } else { $Win.Close() } })
$Win.Add_Closing({ if ($script:Busy) { $script:Cancel = $true } })

# ---------------------------------------------------------------- start --------------------------

if ($Zip -and -not $script:Version) {
    if ((Split-Path -Leaf $Zip) -match '^sixmoon-(.+)-windows\.zip$') { $script:Version = $Matches[1] }
}

if ($Snapshot) {
    # Each page as a picture, with made-up progress; nothing is downloaded or installed.
    New-Item -ItemType Directory -Force -Path $Snapshot | Out-Null
    if (-not $script:Version) { $script:Version = '1.2.2' }
    $Win.WindowStartupLocation = 'Manual'; $Win.Left = -4000; $Win.Top = 0; $Win.ShowActivated = $false
    $Win.Show()
    $pages = [ordered]@{
        welcome = { Show-Welcome }
        working = { Show-Working; Set-Step 1; Set-Progress ((Tx 'Getting') -f 4.2, 10.0) 0.34 }
        done    = { Show-Done }
        error   = { Show-Error ((Tx 'ErrNet') -f 'No such host is known.') }
    }
    foreach ($name in $pages.Keys) {
        & $pages[$name]
        $Win.Dispatcher.Invoke([Action]{}, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
        $root = $Win.Content
        $w = [int]$Win.ActualWidth; $h = [int]$Win.ActualHeight
        $bmp = New-Object Windows.Media.Imaging.RenderTargetBitmap $w, $h, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32)
        $dv = New-Object Windows.Media.DrawingVisual
        $dc = $dv.RenderOpen()
        $dc.DrawRectangle((New-Object Windows.Media.VisualBrush $root), $null, [Windows.Rect]::new(0, 0, $w, $h))
        $dc.Close()
        $bmp.Render($dv)
        $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder
        $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bmp))
        $fs = [IO.File]::Create((Join-Path $Snapshot "setup-$name.png")); $enc.Save($fs); $fs.Close()
    }
    $Win.Close()
    return
}

Show-Welcome
if ($Go) { $Win.ShowActivated = $false }
$Win.Add_ContentRendered({
    if ($Go) { Start-Install; $Win.Close(); return }
    if ($Zip) { return }
    # The newest version for the welcome page, without holding the window up.
    $script:Busy = $true
    if ($script:GoButton) { $script:GoButton.IsEnabled = $false }
    try { Get-Release } catch { $script:LookFailed = $true }
    $script:Busy = $false
    if ($script:Cancel) { $Win.Close(); return }
    if ($script:GoButton) { $script:GoButton.IsEnabled = $true }
    Set-VersionLine
})
$null = $Win.ShowDialog()
$Http.Dispose()
exit $script:Code
