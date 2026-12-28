@echo off
setlocal EnableExtensions DisableDelayedExpansion
if not "%~1"=="" (
    cd /d "%~1" || exit /b 2
) else if exist "%~dp0bedrock_server_mod.exe" (
    cd /d "%~dp0" || exit /b 2
)
if not exist ".\bedrock_server_mod.exe" (
    echo Usage: crossbind-debug.cmd "path to BDS directory" 1>&2
    exit /b 2
)
set "CROSSBIND_DIAG=1"
set "CROSSBIND_TRACE=1"
set "CROSSBIND_TRACE_LIMIT=10000"
echo [CrossBind] Diagnostic run: "%CD%"
echo [CrossBind] DIAG=%CROSSBIND_DIAG% TRACE=%CROSSBIND_TRACE% LIMIT=%CROSSBIND_TRACE_LIMIT%
".\bedrock_server_mod.exe"
exit /b %errorlevel%
