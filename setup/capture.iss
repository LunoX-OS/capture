; Setup fuer Lunox Capture, uebersetzt mit Inno Setup 7: ISCC /DExe=<Pfad der fertigen exe> /DSymbol=<Pfad von res/symbol.ico> capture.iss
#define Name "Lunox Capture"
#define Kennung "Lunox-Capture"
#ifndef Exe
  #define Exe AddBackslash(SourcePath) + "..\target\release\lunox-capture.exe"
#endif
#ifndef Symbol
  #define Symbol "..\res\symbol.ico"
#endif
; Hintergrund und Fenster sind zwei Prozesse, das Fenster meldet sich unter seinem eigenen Namen
#define Sperre "Local\Lunox-Capture,Local\Lunox-Capture-Fenster"
#define Meldet "Lunox-Capture-Fenster"
; Das Fenster holt den Hintergrund selbst dazu. Andersherum traefe die Rueckkehr den falschen Prozess
#define StartMit "--fenster"
; So heisst der Eintrag beim Start mit Windows: nach der Kennung, nicht nach dem Namen
#define Autostart2 "Lunox-Capture"
; Erst das Fenster, dann der Teil neben der Uhr
#define Zumachen "Lunox-Capture-Fenster|LunoxCaptureDienst"
#include "lunox.iss"

#ifndef Probe
[Setup]
; Sagt Windows am Ende, dass sich Zuordnungen geaendert haben
ChangesAssociations=yes

[Registry]
; Win+Umschalt+S schaltet das Programm selbst, siehe src/schnippen.rs. Hier geht nur alles davon mit weg.
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: none; ValueName: "{#Name}"; Flags: dontcreatekey uninsdeletevalue
Root: HKCU; Subkey: "Software\Lunox-Capture"; ValueType: none; Flags: dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Lunox-Capture.Screenshot"; ValueType: none; Flags: dontcreatekey uninsdeletekey
#endif

[Setup]
; Bilder im Fenster des Setups
WizardImageFile=seite.png
WizardSmallImageFile=klein.png
WizardSmallImageBackColor=none
; Ohne diese Zeilen kaeme im dunklen Windows das Standardbild von Inno Setup
WizardImageFileDynamicDark=seite.png
WizardSmallImageFileDynamicDark=klein.png
WizardSmallImageBackColorDynamicDark=none
