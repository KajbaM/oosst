OOSST for Windows (experimental)
================================

This zip is an experimental build of OOSST for Windows 10 and Windows 11.
It runs the station with a simulated camera and microphone.

What works
----------
- The station, and the user interface in your browser.
- Sessions, shots, History and the library.
- The simulated camera and microphone.

What does not work yet
----------------------
- Cameras. The Windows camera adapter is not done. The station shows no
  camera.
- The microphone is not tested on Windows.
- There is no installer and no start menu entry.

Start OOSST with the simulator
------------------------------
1. Extract the zip to a folder.
2. Double-click oosst-simulator.cmd.
   Windows can show "Windows protected your PC", because the files have no
   signature. Click "More info", then click "Run anyway".
3. The browser opens OOSST. If it does not open, open
   http://127.0.0.1:8080/ in your browser.
4. An icon in the notification area of the taskbar shows the state of
   OOSST: a green ring (ready), a red circle (a session runs), two amber
   bars (the session is paused) or an orange triangle (the camera is
   lost). Click the icon to open OOSST in the browser. Right-click the
   icon for the menu.
5. To stop OOSST, click Quit in the menu of the icon, or close the
   console window.

oosst-station.exe without options starts the station without the
simulator. Run "oosst-station.exe --help" in a terminal for the options.

Where OOSST keeps your data
---------------------------
- The library (sessions, shots, traces): %LOCALAPPDATA%\OOSST\
- The settings: %APPDATA%\OOSST\
- Portable use: put an empty file with the name "portable" beside
  oosst-station.exe. OOSST then keeps all data in the folder "data"
  beside the executable.

To remove OOSST, delete the folder. Your data stays in the folders above.

Report problems on the issues page of the project:
https://github.com/KajbaM/oosst/issues
