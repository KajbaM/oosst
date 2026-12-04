@echo off
rem Starts OOSST with the simulated camera and microphone.
rem The browser opens the user interface. Close this window to stop OOSST.
"%~dp0oosst-station.exe" --simulate "%~dp0scenarios\basic_ap10.json" %*
if errorlevel 1 pause
