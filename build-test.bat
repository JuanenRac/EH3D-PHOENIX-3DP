@echo off
rem EH3D-PHOENIX-3DP build-test launcher: a build that is checked and not kept, shown in a live panel; the version, the manifest and the CHANGELOG are never changed. GPL-3.0-or-later.
rem PRETTY_RUN_BEGIN
set "NOPAUSE=1"
if not defined PRETTY_MODE set "PRETTY_MODE=build-test"
set "PRETTY_PY=python"
where py >nul 2>&1 && set "PRETTY_PY=py -3"
if defined PRETTY_RUN goto :pretty_done
if not exist "%~dp0tools\pretty_run.py" goto :pretty_done
set "PRETTY_RUN=1"
%PRETTY_PY% "%~dp0tools\pretty_run.py" --wrap --mode %PRETTY_MODE% -- cmd /d /c "%~f0" %*
exit /b %ERRORLEVEL%
:pretty_done
rem PRETTY_RUN_END
cd /d "%~dp0"
cargo build --release --locked
if errorlevel 1 exit /b %ERRORLEVEL%
cargo test --no-run --locked
exit /b %ERRORLEVEL%
