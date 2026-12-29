@echo off
rem Starts the OOSST range hub: all lanes of a range on one screen.
rem The hub uses no camera. The browser opens the page "Range hub".
rem Close this window to stop the hub.
"%~dp0oosst-station.exe" --hub %*
if errorlevel 1 pause
