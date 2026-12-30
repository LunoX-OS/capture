//! Neue Fassung dieses Programms. Sie liegt neben der laufenden exe im Ordner „Neu“ und kommt mit einem Klick an ihren Platz.

use super::*;
use crate::daten::fassung;
use crate::name::KENNUNG;

#[derive(Clone, PartialEq)]
pub(super) struct Neu {
    pub bau: u64,
    /// None: Sie liegt schon am Platz, etwa weil Lunox OS sie eingespielt hat. Dann fehlt nur der Neustart
    pfad: Option<PathBuf>,
}
#[derive(Default)]
pub(super) struct Arbeit {
    pub neu: Option<Neu>,
    gesehen: Option<f64>,
    laeuft: Option<Receiver<Result<(), String>>>,
    /// Mit dem Setup installiert: Nur dann geht es um Versionen im Netz
    pub installiert: bool,
    frage: Option<Receiver<Option<u64>>>,
}
impl Arbeit {
    /// Beim Beenden: Geht die neue Fassung doch nicht auf, muss die alte noch an ihren Platz zurueck
    pub fn abwarten(&mut self) {
        if let Some(n) = self.laeuft.take() {
            let _ = n.recv();
        }
    }
}
fn suchen(exe: &Path) -> Option<Neu> {
    let neuer = |p: &Path| exe::lesen(p).filter(|e| e.kennung == KENNUNG && e.bau > fassung::eigene());
    let bei = exe.parent()?.join("Neu").join(exe.file_name()?);
    let (dort, hier) = (neuer(&bei), neuer(exe));
    match (dort, hier) {
        (Some(d), h) if h.as_ref().is_none_or(|h| d.bau > h.bau) => Some(Neu { bau: d.bau, pfad: Some(bei) }),
        (_, Some(h)) => Some(Neu { bau: h.bau, pfad: None }),
        _ => None,
    }
}
impl App {
    pub(super) fn arbeit_holen(&mut self) {
        if let Some(r) = self.arbeit.laeuft.as_ref().and_then(|n| n.try_recv().ok()) {
            self.arbeit.laeuft = None;
            match r {
                Ok(()) => self.wuensche.push(Wunsch::Zu),
                Err(e) => self.hinweisen(&e),
            }
            self.arbeit.gesehen = None;
        }
        if self.arbeit.laeuft.is_some() {
            self.bew.unruhig = true;
        } else if self.arbeit.gesehen.is_none_or(|g| self.zeit - g > 5.0) {
            self.arbeit.gesehen = Some(self.zeit);
            let Ok(exe) = std::env::current_exe() else { return };
            self.arbeit.installiert = neuigkeit::installiert(&exe);
            if !self.stumm {
                self.arbeit.neu = suchen(&exe);
                self.netz_fragen();
            }
        }
        if let Some(antwort) = self.arbeit.frage.as_ref().and_then(|f| f.try_recv().ok()) {
            self.arbeit.frage = None;
            if let Some(bau) = antwort {
                (self.eigene.neueste, self.eigene.geantwortet) = (bau, self.eigene.nachgesehen);
            }
        }
    }
    /// Beim Ausprobieren nie, und auch nicht, wenn sich die Zeit der Frage nicht merken laesst
    fn netz_fragen(&mut self) {
        let jetzt = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        if !self.arbeit.installiert || !self.eigene.nachsehen || self.eigene_fest || dienst::ist_probe() || !neuigkeit::faellig(self.eigene.nachgesehen, jetzt) {
            return;
        }
        self.eigene.nachgesehen = jetzt;
        self.sichern();
        let (tx, rx) = channel();
        self.arbeit.frage = Some(rx);
        let w = self.wecken.clone();
        std::thread::spawn(move || {
            let _ = tx.send(neuigkeit::fragen());
            w();
        });
    }
    /// Baudatum einer neueren Version auf der Download-Seite. Einmal bekannt, bleibt sie es, auch ohne weiteres Nachsehen
    pub(super) fn im_netz(&self) -> Option<u64> {
        Some(self.eigene.neueste).filter(|n| self.arbeit.installiert && *n > fassung::eigene())
    }
    /// Einspielen und neu starten. Dieses Fenster geht erst zu, wenn das neue steht
    fn erneuern(&mut self) {
        let Some(neu) = self.arbeit.neu.clone().filter(|_| self.arbeit.laeuft.is_none() && !self.stumm) else { return };
        if self.drueben.stand.nimmt_auf {
            return self.hinweisen("Beende zuerst die Aufnahme.");
        }
        if self.schnitt.is_some() {
            return self.hinweisen("Speichere oder schließe zuerst den Clip.");
        }
        self.look_schreiben();
        self.sichern();
        let mut mit: Vec<String> = std::env::args().skip(1).collect();
        if let Some(i) = mit.iter().position(|a| a == "--nach") {
            mit.drain(i..(i + 2).min(mit.len()));
        }
        let (tx, rx) = channel();
        self.arbeit.laeuft = Some(rx);
        let (kennung, w) = (self.kennung.clone(), self.wecken.clone());
        std::thread::spawn(move || {
            let r = std::env::current_exe().map_err(|e| e.to_string()).and_then(|platz| {
                if let Some(p) = &neu.pfad {
                    fassung::einspielen(p, KENNUNG, neu.bau, &platz)?;
                }
                fassung::neu_starten(&kennung, &mit, std::time::Duration::from_secs(40))
            });
            let _ = tx.send(r);
            w();
        });
    }
    pub(super) fn logo_malen(&mut self, q: Rect) {
        let g = (q.width() * self.z.ppp).round() as usize;
        if self.logo.as_ref().is_none_or(|l| l.0 != g) {
            self.logo = Some((g, scharf(&self.z.ctx, "logo", include_bytes!("../../res/symbol-256.png"), [g, g])));
        }
        if let Some(t) = self.logo.as_ref().map(|l| l.1.id()) {
            self.z.bild(t, punktgenau(q.center(), [g, g], self.z.ppp), 0.0, 1.0);
        }
    }
    pub(super) fn fassung(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        let k = self.auftritt(t0, 1);
        let m = self.z.mit(k, vec2(0.0, 10.0 * (1.0 - k)));
        self.tafelkopf(r, "Updates");
        let c = pos2(r.center().x, r.top() + 150.0);
        self.z.licht(c, Vec2::splat(120.0), mit(glut2(), 0.16));
        self.logo_malen(Rect::from_center_size(c, Vec2::splat(104.0)));
        self.z.mittig(c.x, c.y + 86.0, "Lunox Capture", stil(19.0, 660.0, t1()));
        self.z.mittig(c.x, c.y + 110.0, &format!("Stand {}", exe::wann(fassung::eigene())), stil(13.0, 440.0, t3()));
        let y = c.y + 162.0;
        match (self.arbeit.neu.clone(), self.im_netz()) {
            (Some(n), _) => {
                self.z.mittig(c.x, y, "Es gibt eine neue Fassung", stil(15.0, 620.0, t1()));
                self.z.mittig(c.x, y + 22.0, &format!("vom {}", exe::wann(n.bau)), stil(13.0, 440.0, t3()));
                let an = self.arbeit.laeuft.is_some();
                let q = Rect::from_min_size(pos2(r.left() + 20.0, y + 46.0), vec2(r.width() - 40.0, 46.0));
                if self.pille(ui, Id::unique("erneuern"), q, None, if an { "Einen Moment …" } else { "Jetzt aktualisieren" }, true, 15.0) {
                    self.erneuern();
                }
                self.z.text_in(pos2(c.x, y + 108.0), Align2::CENTER_TOP, "Deine Clips und alles, was du eingestellt hast, bleiben.", stil(12.5, 440.0, t3()), r.width() - 40.0, 2);
            }
            (_, Some(n)) => {
                let wann = exe::wann(n);
                self.z.mittig(c.x, y, &format!("Neue Version vom {} da", wann.split(',').next().unwrap_or_default()), stil(15.0, 620.0, t1()));
                let q = Rect::from_min_size(pos2(r.left() + 20.0, y + 28.0), vec2(r.width() - 40.0, 46.0));
                if self.pille(ui, Id::unique("download"), q, None, "Zur Download-Seite", true, 15.0) && !self.stumm {
                    griff::oeffnen(neuigkeit::SEITE.as_ref());
                }
                self.z.text_in(pos2(c.x, y + 90.0), Align2::CENTER_TOP, "Beende Capture vor dem Installieren ganz, auch neben der Uhr. Deine Clips und Einstellungen bleiben.", stil(12.5, 440.0, t3()), r.width() - 40.0, 3);
            }
            // Ob es die neueste ist, weiss nur, wer schon einmal eine Antwort hatte
            _ if self.arbeit.installiert && self.eigene.geantwortet == 0 => {
                let t = if self.eigene.nachsehen { "Einmal am Tag wird bei GitHub nach einer neuen Version gesehen." } else { "Von selbst wird nicht nach neuen Versionen gesehen." };
                self.z.text_in(pos2(c.x, y - 8.0), Align2::CENTER_TOP, t, stil(13.0, 480.0, t3()), r.width() - 40.0, 2);
            }
            _ => {
                if let Some(t) = chrono::DateTime::from_timestamp(self.eigene.geantwortet, 0).filter(|_| self.arbeit.installiert) {
                    self.z.mittig(c.x, y + 24.0, &t.with_timezone(&chrono::Local).format("Nachgesehen am %d.%m.%Y").to_string(), stil(13.0, 440.0, t3()));
                }
                // Haken (16) und Abstand (8) zaehlen beim Mitteln mit
                let r = self.z.mittig(c.x + 12.0, y, "Auf dem neuesten Stand", stil(14.0, 560.0, t2()));
                self.z.symbol("haken", pos2(r.left() - 16.0, y), 16.0, gut());
            }
        }
        self.z.zurueck(m);
    }
}
