@echo off
echo Installing Python dependencies...
winget install Python.Python.3.11 --silent --accept-package-agreements --accept-source-agreements

echo Starting League Overlay...
python league_overlay.py

pause
