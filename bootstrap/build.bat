@echo off
rem Builds the Hesychia compiler, bootstrap\hsy.exe, from the C it was translated to, with MinGW's
rem gcc (or the C compiler CC names).
setlocal
cd /d "%~dp0"
set arch=x86_64
if /i "%PROCESSOR_ARCHITECTURE%"=="ARM64" set arch=aarch64
if "%CC%"=="" set CC=gcc
%CC% -std=c11 -O2 -fno-strict-aliasing -o hsy.exe %arch%-windows-gnu.c -static -Wl,--stack,8388608 -lm || exit /b 1
echo built %cd%\hsy.exe
