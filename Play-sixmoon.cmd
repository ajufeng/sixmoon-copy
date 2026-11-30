@echo off
setlocal EnableExtensions DisableDelayedExpansion
if not "%~1"=="" if /i not "%~1"=="pareto-residency" (
  echo Usage: Play-sixmoon.cmd pareto-residency 1>&2
  exit /b 2
)
if not defined SIXMOON_GAME_DIR set "SIXMOON_GAME_DIR=%~dp0..\game"
if not exist "%SIXMOON_GAME_DIR%\game_scarlett_master.exe" (
  echo Set SIXMOON_GAME_DIR to your own dump folder containing game_scarlett_master.exe. 1>&2
  exit /b 2
)
set "runner=%~dp0sixmoon-3d-rtx-pareto-residency.exe"
if not exist "%runner%" set "runner=%~dp0target\release\sixmoon.exe"
if not exist "%runner%" (
  echo Extract the Windows release or run cargo build --release --locked -p sixmoon. 1>&2
  exit /b 2
)
if not defined SIXMOON_AMBIENT_AIR set "SIXMOON_AMBIENT_AIR=1.5"
if not defined SIXMOON_CACHE_DIR if defined SIXMOON_HOME set "SIXMOON_CACHE_DIR=%SIXMOON_HOME%\cache-pareto"
if not defined SIXMOON_CACHE_DIR set "SIXMOON_CACHE_DIR=%LOCALAPPDATA%\sixmoon\cache-pareto"
if not defined SIXMOON_TEXTURE_NO_WAIT set "SIXMOON_TEXTURE_NO_WAIT=1"
if not defined SIXMOON_RELAY set "SIXMOON_RELAY=2"
if not defined SIXMOON_WIDE_BACK set "SIXMOON_WIDE_BACK=1"
if not defined SIXMOON_CARD_REHASH_RUNS set "SIXMOON_CARD_REHASH_RUNS=1"
if not defined SIXMOON_JOIN_COPIES set "SIXMOON_JOIN_COPIES=1"
if not defined SIXMOON_INDIRECT_WINDOW set "SIXMOON_INDIRECT_WINDOW=1"
if not defined SIXMOON_RELAY_COPY set "SIXMOON_RELAY_COPY=1"
if not defined SIXMOON_CARD_STEPS set "SIXMOON_CARD_STEPS=2"
if not defined SIXMOON_INDIRECT_BATCH set "SIXMOON_INDIRECT_BATCH=2"
if not defined SIXMOON_MAP_THREADS set "SIXMOON_MAP_THREADS=1"
if not defined SIXMOON_CARD_AWAKE set "SIXMOON_CARD_AWAKE=0"
if not defined SIXMOON_SHOW_AFTER set "SIXMOON_SHOW_AFTER=1"
if not defined SIXMOON_AMBIENT set "SIXMOON_AMBIENT=0.8"
if not defined SIXMOON_THIN set "SIXMOON_THIN=1"
if not defined SIXMOON_JOIN_PARTS set "SIXMOON_JOIN_PARTS=8"
if not defined SIXMOON_UPLOAD_AHEAD set "SIXMOON_UPLOAD_AHEAD=1"
if not defined SIXMOON_LEVELS_ON_DEMAND set "SIXMOON_LEVELS_ON_DEMAND=1"
if not defined SIXMOON_CARD_BUFFERS_MIN_KB set "SIXMOON_CARD_BUFFERS_MIN_KB=64"
if not defined SIXMOON_LOG if not defined RUST_LOG set "SIXMOON_LOG=warn"
"%runner%" run "%SIXMOON_GAME_DIR%\game_scarlett_master.exe" --console series-s --execute
exit /b %errorlevel%
