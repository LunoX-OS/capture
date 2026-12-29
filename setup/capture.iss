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
#include "lunox.iss"

[Setup]
; Bilder im Fenster des Setups
WizardImageFile=seite.png
WizardSmallImageFile=klein.png
WizardSmallImageBackColor=none
