@echo off
mkdir C:\agent
copy C:\OEM\agent.ps1 C:\agent\agent.ps1
reg add HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v agent /t REG_SZ /d "powershell -ExecutionPolicy Bypass -WindowStyle Minimized -File C:\agent\agent.ps1" /f
start "" powershell -ExecutionPolicy Bypass -WindowStyle Minimized -File C:\agent\agent.ps1
