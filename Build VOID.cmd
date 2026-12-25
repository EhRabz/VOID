@echo off
setlocal
set "VOID_BUILD_ROOT=%~dp0"
cd /d "%VOID_BUILD_ROOT%"
if /i "%~1"=="original" goto original
if /i "%~1"=="forge" goto forge
if /i "%~1"=="reuse" goto reuse
where node >nul 2>nul || (echo Node.js is required. & goto fail)
where cargo >nul 2>nul || (echo Rust with the Windows MSVC toolchain is required. & goto fail)
where pnpm >nul 2>nul || (echo pnpm is required. Install with npm install -g pnpm. & goto fail)
if not exist "%VOID_BUILD_ROOT%bin\larp.exe" (echo VOID files are missing. Extract the complete ZIP. & goto fail)
where py >nul 2>nul
if errorlevel 1 (
    where python >nul 2>nul || (echo Python 3.10 or newer is required. & goto fail)
    set "PYTHON_CMD=python"
) else (
    set "PYTHON_CMD=py -3"
)
%PYTHON_CMD% -c "import sys; sys.exit(0 if sys.version_info >= (3,10) else 1)"
if errorlevel 1 (echo Python 3.10 or newer is required. & goto fail)
%PYTHON_CMD% "%VOID_BUILD_ROOT%setup\ci_release.py" --check-only
if errorlevel 1 goto fail
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%VOID_BUILD_ROOT%setup\build_preflight.ps1"
if errorlevel 1 goto fail
set "RUSTFLAGS="
set "CARGO_ENCODED_RUSTFLAGS="
if not defined CARGO_TARGET_DIR set "CARGO_TARGET_DIR=%LOCALAPPDATA%\VOID\build-cache\launcher"
for %%I in ("%CARGO_TARGET_DIR%") do set "CARGO_TARGET_DIR=%%~fI"
if not defined VOID_ENGINE_PROFILE set "VOID_ENGINE_PROFILE=release"
if /i "%~1"=="release" set "VOID_ENGINE_PROFILE=release"
if /i "%~1"=="dist" set "VOID_ENGINE_PROFILE=dist"
if /i "%~1"=="fast" set "VOID_ENGINE_PROFILE=fast"
if /i "%~1"=="shaders" set "VOID_RECHECK_SHADERS=1"
if /i "%~1"=="launcher" (
    %PYTHON_CMD% "%VOID_BUILD_ROOT%setup\pack_release.py" --check-engine
    if not errorlevel 1 goto launcher
    echo No matching compiled engines in this folder. Building them once before launcher.
)
echo Building VOID engine (unchanged builds are skipped)...
if /i "%~1"=="clean" set "VOID_FORCE_ENGINE_BUILD=1"
%PYTHON_CMD% "%VOID_BUILD_ROOT%setup\void_engine.py"
if errorlevel 1 goto fail
echo Building the native engine (unchanged builds are skipped)...
%PYTHON_CMD% "%VOID_BUILD_ROOT%setup\void_native.py"
if errorlevel 1 goto fail
if /i "%~1"=="engine" goto complete
:launcher
pushd "%VOID_BUILD_ROOT%launcher"
call pnpm install --frozen-lockfile
if errorlevel 1 (popd & goto fail)
call pnpm build
if errorlevel 1 (popd & goto fail)
pushd src-tauri
%PYTHON_CMD% "%VOID_BUILD_ROOT%setup\build_cache.py" --launcher
if errorlevel 1 (popd & popd & goto fail)
if /i "%~1"=="clean" (
    cargo clean
    if errorlevel 1 (popd & popd & goto fail)
)
cargo build --release --locked --timings
if errorlevel 1 (popd & popd & goto fail)
popd
popd
%PYTHON_CMD% "%VOID_BUILD_ROOT%setup\pack_release.py" "%CARGO_TARGET_DIR%\release\void-launcher.exe"
if errorlevel 1 goto fail
:shortcut
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%VOID_BUILD_ROOT%setup\shortcut.ps1"
if errorlevel 1 echo Desktop shortcut could not be created. Open VOID.exe directly.
:complete
echo Build complete. Open VOID.exe.
pause
exit /b 0
:forge
where py >nul 2>nul
if errorlevel 1 (
    python "%VOID_BUILD_ROOT%setup\forge_variant.py" %2 %3 %4
) else (
    py -3 "%VOID_BUILD_ROOT%setup\forge_variant.py" %2 %3 %4
)
set "RESULT=%ERRORLEVEL%"
pause
exit /b %RESULT%
:reuse
where py >nul 2>nul
if errorlevel 1 (
    python "%VOID_BUILD_ROOT%setup\reuse_engine.py" "%~2"
) else (
    py -3 "%VOID_BUILD_ROOT%setup\reuse_engine.py" "%~2"
)
set "RESULT=%ERRORLEVEL%"
pause
exit /b %RESULT%
:original
where py >nul 2>nul
if errorlevel 1 (
    python "%VOID_BUILD_ROOT%setup\void_engine.py" restore
) else (
    py -3 "%VOID_BUILD_ROOT%setup\void_engine.py" restore
)
set "RESULT=%ERRORLEVEL%"
pause
exit /b %RESULT%
:fail
echo VOID build failed. Any successfully built launcher and original runtime are retained.
pause
exit /b 1
