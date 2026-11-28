# Starts the title with the settings this fork is played with (README.md, "How to run it").
#   scripts\play.ps1 -Exe <path of your own copy's executable>
# -Safe         without the newer, faster ways (the first thing to try when something is wrong)
# -RayTracing   the title's own ray-traced indirect light: lit interiors, about a third slower
# -Build        target\diag (the default, the build all measurements are of) or target\release
# -More         other settings: -More @{SIXMOON_PANEL='1'}
# Run it from a normal window, not as administrator: the driver then keeps its shader cache elsewhere.
param(
    [Parameter(Mandatory)][string]$Exe,
    [switch]$Safe,
    [switch]$RayTracing,
    [ValidateSet('diag', 'release')][string]$Build = 'diag',
    [hashtable]$More = @{}
)
$settings = @{
    SIXMOON_TEXTURE_NO_WAIT = '1'; SIXMOON_RELAY = '2'; SIXMOON_WIDE_BACK = '1'; SIXMOON_CARD_REHASH_RUNS = '1'
    SIXMOON_JOIN_COPIES = '1'; SIXMOON_INDIRECT_WINDOW = '1'; SIXMOON_RELAY_COPY = '1'; SIXMOON_CARD_STEPS = '2'
    SIXMOON_INDIRECT_BATCH = '2'; SIXMOON_MAP_THREADS = '1'; SIXMOON_TITLE_PRIORITIES = '0'; SIXMOON_CARD_AWAKE = '1'
    SIXMOON_SHOW_AFTER = '1'; SIXMOON_AMBIENT = '0.8'; SIXMOON_D3D12_DRED = 'light'; SIXMOON_SKIP_PIPELINES = 'none'
}
if ($Safe) {
    $settings.SIXMOON_UNDER_WIDE = '0'; $settings.SIXMOON_LAND_ECHO = '0'
} else {
    $settings.SIXMOON_THIN = '1'; $settings.SIXMOON_JOIN_PARTS = '8'; $settings.SIXMOON_UPLOAD_AHEAD = '1'
}
if ($RayTracing) { $settings.SIXMOON_BVH_BUILDER = '1' }
foreach ($k in $More.Keys) { $settings[$k] = $More[$k] }

$sixmoon = Join-Path $PSScriptRoot "..\target\$Build\sixmoon.exe"
if (-not (Test-Path $sixmoon)) { Write-Host "No $sixmoon. Build it first (README.md)."; return }
if (-not (Test-Path $Exe)) { Write-Host "No $Exe."; return }
# (Other settings left over in this window go; where your files are stays.)
$paths = 'SIXMOON_CONFIG', 'SIXMOON_GAME_DIR', 'SIXMOON_CACHE_DIR', 'SIXMOON_DATA_DIR'
Get-ChildItem Env:SIXMOON_* | Where-Object { $_.Name -notin $paths } | ForEach-Object { Remove-Item "Env:$($_.Name)" }
foreach ($k in $settings.Keys) { Set-Item "Env:$k" $settings[$k] }
$Exe = (Resolve-Path $Exe).Path
Push-Location (Join-Path $PSScriptRoot '..')   # sixmoon.toml is looked for here
try { & $sixmoon run $Exe --execute } finally { Pop-Location }
