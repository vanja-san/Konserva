@echo off
setlocal EnableExtensions

for /F %%a in ('echo prompt $E ^| cmd') do set "ESC=%%a"
set "RESET=%ESC%[0m"
set "BOLD=%ESC%[1m"
set "CYAN=%ESC%[96m"
set "BLUE=%ESC%[94m"
set "GREEN=%ESC%[92m"
set "YELLOW=%ESC%[93m"
set "RED=%ESC%[91m"
set "GRAY=%ESC%[90m"

pushd "%~dp0" || (echo %RED%Failed to enter script directory.%RESET% & exit /b 1)

echo %CYAN%%BOLD%============================================%RESET%
echo %CYAN%%BOLD%  Konserva build script%RESET%
echo %CYAN%%BOLD%============================================%RESET%
echo.
echo %BOLD%Select build target:%RESET%
echo   %GREEN%[1]%RESET% Debug
echo   %GREEN%[2]%RESET% Release
echo   %GREEN%[3]%RESET% Both
echo %GRAY%Hint: press the number key (1-3), no Enter needed.%RESET%
echo.
choice /C 123 /N /M "Choice [1-3]: "
set "TARGET=%ERRORLEVEL%"

set "DO_DEBUG=0"
set "DO_RELEASE=0"
if "%TARGET%"=="1" (
    set "DO_DEBUG=1"
) else if "%TARGET%"=="2" (
    set "DO_RELEASE=1"
) else if "%TARGET%"=="3" (
    set "DO_DEBUG=1"
    set "DO_RELEASE=1"
) else (
    echo %RED%Invalid choice.%RESET%
    popd
    pause
    exit /b 1
)

echo.
echo %BOLD%Clean old build output before building?%RESET%
echo   %GREEN%[1]%RESET% Yes - delete old profile output folders
echo   %GREEN%[2]%RESET% No  - keep existing build output
echo %GRAY%Hint: press 1 for clean, 2 to keep (no Enter needed).%RESET%
echo.
choice /C 12 /N /M "Choice [1-2]: "
if errorlevel 2 (
    set "DO_CLEAN=0"
) else (
    set "DO_CLEAN=1"
)

if "%DO_CLEAN%"=="1" (
    if "%DO_DEBUG%"=="1" (
        call :clean_dir "target\debug"
        if errorlevel 1 goto :failed
    )
    if "%DO_RELEASE%"=="1" (
        call :clean_dir "target\release"
        if errorlevel 1 goto :failed
    )
)

if "%DO_DEBUG%"=="1" (
    echo.
    echo %BLUE%%BOLD%=== Building Debug ===%RESET%
    cargo build
    if errorlevel 1 goto :failed
)

if "%DO_RELEASE%"=="1" (
    echo.
    echo %BLUE%%BOLD%=== Building Release ===%RESET%
    cargo build --release
    if errorlevel 1 goto :failed
)

echo.
echo %GREEN%%BOLD%Build completed successfully.%RESET%
if "%DO_DEBUG%"=="1" echo   %GREEN%Debug:%RESET%   %CYAN%target\debug\konserva.exe%RESET%
if "%DO_RELEASE%"=="1" echo   %GREEN%Release:%RESET% %CYAN%target\release\konserva.exe%RESET%
popd
echo.
echo %GRAY%Closing in 5 seconds ^(press any key to close now^)...%RESET%
timeout /t 5 >nul
exit /b 0

:clean_dir
if not exist "%~1" exit /b 0
echo %YELLOW%Removing %~1 ...%RESET%
rmdir /s /q "%~1" 2>nul
if not exist "%~1" exit /b 0
REM A process sitting in the folder (or holding the exe) keeps an empty dir alive.
dir /a /b "%~1" 2>nul | findstr /r /c:"^." >nul
if errorlevel 1 (
    echo %YELLOW%WARNING: %~1 contents removed, but the empty folder itself is in use.%RESET%
    exit /b 0
)
echo %RED%ERROR: could not fully remove %~1 ^(close konserva.exe or any terminal/explorer inside it^)%RESET%
exit /b 1

:failed
echo.
echo %RED%%BOLD%BUILD FAILED%RESET%
popd
pause
exit /b 1
