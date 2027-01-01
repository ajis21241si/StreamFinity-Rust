[Setup]
AppName=StreamFinity
AppVersion=1.5.0
AppId=StreamFinity
; dipasang per pengguna: tidak perlu admin, dan folder aplikasi bisa ditulisi
DefaultDirName={localappdata}\Programs\StreamFinity
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
OutputDir=.
OutputBaseFilename=StreamFinity-Setup
SetupIconFile=overlay-server\icon.ico
UninstallDisplayIcon={app}\StreamFinity.exe

[Tasks]
Name: "autostart"; Description: "Jalankan StreamFinity otomatis saat Windows menyala (overlay siap sebelum OBS / TikTok Live Studio dibuka)"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "StreamFinity"; ValueData: """{app}\StreamFinity.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Files]
Source: "StreamFinity.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\StreamFinity"; Filename: "{app}\StreamFinity.exe"
Name: "{autodesktop}\StreamFinity"; Filename: "{app}\StreamFinity.exe"

[Run]
Filename: "{app}\StreamFinity.exe"; Description: "Jalankan StreamFinity"; Flags: nowait postinstall skipifsilent
