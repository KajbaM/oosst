OOSST for Windows (experimental)
================================

This is an experimental build of OOSST for Windows 10 and Windows 11.
The station works with a USB camera and a microphone, or with a simulated
camera and microphone. The Windows build is tested less than the Linux
build. Report problems on the issues page of the project (see below).

Install with the msi
--------------------
1. Double-click oosst-<version>-windows-x86_64.msi.
   Windows can show "Windows protected your PC", because the files have no
   signature. Click "More info", then click "Run anyway".
2. The installer needs no administrator rights. It installs OOSST for
   your Windows user in %LOCALAPPDATA%\Programs\OOSST and adds three
   entries to the start menu: "OOSST", "OOSST simulator" and "OOSST range
   hub". The range hub shows all lanes of a range and uses no camera.
3. To remove OOSST, open Settings > Apps, select OOSST and click
   Uninstall. Your data stays (see below).

Use the zip (portable)
----------------------
1. Extract the zip to a folder.
2. Double-click oosst-station.exe to start OOSST with your camera,
   oosst-simulator.cmd to start it with the simulated camera and
   microphone, or oosst-hub.cmd to start the range hub.
3. To remove OOSST, delete the folder. Your data stays (see below).

Start and stop OOSST
--------------------
1. Start OOSST from the start menu, or from the folder of the zip.
   A console window opens.
2. The browser opens OOSST. If it does not open, open
   http://127.0.0.1:8080/ in your browser.
3. An icon in the notification area of the taskbar shows the state of
   OOSST: a green ring (ready), a red circle (a session runs), two amber
   bars (the session is paused) or an orange triangle (the camera is
   lost). Windows can hide a new icon behind the arrow "^" of the
   notification area. Click the icon to open OOSST in the browser.
   Right-click the icon for the menu.
4. To stop OOSST, click Quit in the menu of the icon, or close the
   console window.

oosst-station.exe --help in a terminal shows the options.

Camera and microphone
---------------------
- OOSST uses USB cameras through Media Foundation. In Settings, the
  group Camera shows the camera, its modes and its controls.
- When the camera has a microphone, OOSST selects that microphone
  automatically. In Settings, the group Sound shows the inputs.

Where OOSST keeps your data
---------------------------
- The library (sessions, shots, traces): %LOCALAPPDATA%\OOSST\
- The settings: %APPDATA%\OOSST\
- Portable use: put an empty file with the name "portable" beside
  oosst-station.exe. OOSST then keeps all data in the folder "data"
  beside the executable.

An uninstall does not delete these folders. To delete your data too,
delete them.

Report problems on the issues page of the project:
https://github.com/KajbaM/oosst/issues
