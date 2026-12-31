//! Das Fenster: echter Windows-Rahmen (Schatten, runde Ecken, Einrasten), aber eigene Kopfzeile.
//! Gezeichnet wird nur, wenn es etwas zu sehen gibt: im Takt des Bildschirms, solange sich etwas bewegt,
//! sonst 30-mal je Sekunde fuer den Hintergrund (der von „Polarlicht“ steht), verdeckt oder verkleinert gar nicht.

use crate::daten::Orte;
use crate::gpu::{geschuetzt, Auftrag, Grafik};
use crate::name::NAME;
use crate::ui::{App, Wunsch, KOPF_H};
use egui::{pos2, Pos2, Rect, ViewportId};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CLOAKED, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows::Win32::UI::WindowsAndMessaging::*;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
use winit::window::{Fullscreen, Icon, Window, WindowId};

/// Was beim Start mitgegeben wurde, alles nur fuer Pruefungen
pub struct Schalter {
    pub messen: bool,
    /// Auf dem Nebenbildschirm zeigen, ohne den Fokus zu nehmen
    pub ruhig: bool,
    pub orte: Orte,
    /// Damit bekommt der stille Teil denselben Ordner
    pub mit: Vec<String>,
    /// Nummer der vorigen Fassung, die auf dieses Fenster wartet
    pub nach: Option<u32>,
}

/// Fensterklasse und Schloss. Der stille Teil hat eigene, denn beide laufen nebeneinander
const KENNUNG: &str = "Lunox-Capture-Fenster";
const KLEINSTES: LogicalSize<f64> = LogicalSize::new(1120.0, 700.0);

/// Neue Daten sind da
struct Neu;

struct Offen {
    fenster: Arc<Window>,
    hwnd: HWND,
    flaeche: wgpu::Surface<'static>,
    werte: wgpu::SurfaceConfiguration,
    grafik: Grafik,
    eingabe: egui_winit::State,
    gezeigt: bool,
    /// So gross ging es auf. Gemerkt wird erst, was jemand daran aendert: Vielleicht war nur dieser Bildschirm zu klein
    anfang: Option<(f32, f32)>,
}
struct Programm {
    ctx: egui::Context,
    app: App,
    orte: Orte,
    mit: Vec<String>,
    offen: Option<Offen>,
    start: Instant,
    zuletzt: Instant,
    /// Zeit des bewegten Hintergrunds, laeuft nur, solange man ihn sieht
    hg_zeit: f64,
    /// Uhr fuer Schnee, Laub und Wolken, steht mit ihnen, und wann sie zuletzt weiterging
    fall: (f64, Instant),
    /// Der PC laeuft vom Akku, oder ein Spiel ist vorne: Dann faellt nichts
    schonen: bool,
    sichtbar: bool,
    geprueft: Instant,
    /// Letzte Maus- oder Tastenregung (oder das Oeffnen)
    regung: Instant,
    /// Eingabe seit dem letzten Bild
    dran: bool,
    /// So viele Bilder kamen schon auf den Schirm
    bilder: u32,
    fehler: Option<String>,
    messen: Option<Vec<[f32; 3]>>,
    ruhig: bool,
    kennung: String,
}

pub fn laufen(s: Schalter) -> Result<(), String> {
    let Schalter { messen, ruhig, orte, mit, nach } = s;
    // Je Einstellungsordner ein Programm. Die Kennung haengt nicht am Namen, den darf man aendern.
    let kennung = match mit.get(1) {
        Some(o) => format!("{KENNUNG}-{:x}", o.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32)),
        None => KENNUNG.to_string(),
    };
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from("Lunox.Capture"));
        let _ = CreateMutexW(None, false, &HSTRING::from(format!("Local\\{kennung}")));
        // Beim Wechsel der Fassung laeuft die vorige noch einen Augenblick mit
        if GetLastError() == ERROR_ALREADY_EXISTS && nach.is_none() {
            if let Ok(h) = FindWindowW(&HSTRING::from(&kennung), None) {
                if IsIconic(h).as_bool() {
                    let _ = ShowWindow(h, SW_RESTORE);
                }
                let _ = SetForegroundWindow(h);
            }
            return Ok(());
        }
    }
    match nach {
        Some(pid) => crate::daten::fassung::nachher_aufraeumen(pid),
        None => crate::daten::fassung::aufraeumen(),
    }
    let schleife = EventLoop::<Neu>::with_user_event().build().map_err(|e| e.to_string())?;
    let rufer = schleife.create_proxy();
    let wecken: crate::ui::Wecker = Arc::new(move || {
        let _ = rufer.send_event(Neu);
    });
    let ctx = egui::Context::default();
    let n = Instant::now();
    let mut p = Programm {
        app: App::neu(ctx.clone(), orte.clone(), mit.clone(), wecken, false),
        kennung,
        ctx,
        orte,
        mit,
        offen: None,
        start: n,
        zuletzt: n,
        hg_zeit: 40.0,
        fall: (40.0, n),
        schonen: false,
        sichtbar: true,
        geprueft: n,
        regung: n,
        dran: true,
        bilder: 0,
        fehler: None,
        messen: messen.then(Vec::new),
        ruhig,
    };
    p.app.kennung = p.kennung.clone();
    let r = schleife.run_app(&mut p).map_err(|e| e.to_string());
    p.app.schluss();
    if let Some(m) = &p.messen {
        auswerten(m);
    }
    match p.fehler.take() {
        Some(f) => Err(f),
        None => r,
    }
}

fn auswerten(m: &[[f32; 3]]) {
    for (i, name) in ["Bildabstand in Bewegung", "Rechnen", "Zeichnen"].iter().enumerate() {
        let mut s: Vec<f32> = m.iter().map(|x| x[i]).collect();
        if s.is_empty() {
            return;
        }
        s.sort_by(f32::total_cmp);
        let q = |a: f32| s[((s.len() - 1) as f32 * a) as usize];
        println!("{name}: {} Bilder, Mitte {:.2} ms, 95 % {:.2} ms, 99 % {:.2} ms, laengstes {:.2} ms", s.len(), q(0.5), q(0.95), q(0.99), q(1.0));
    }
}

impl Programm {
    fn oeffnen(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        // Wunschgroesse 1600x950, auf kleinen Bildschirmen weniger; mittig auf dem Hauptbildschirm
        let haupt = el.primary_monitor();
        let neben = el.available_monitors().find(|m| Some(m) != haupt.as_ref()).filter(|_| self.ruhig);
        let schirm = neben.or(haupt).or_else(|| el.available_monitors().next());
        let e = &self.app.eigene;
        let gemerkt = e.breite >= 1.0 && e.hoehe >= 1.0;
        let (mut g, mut ort) = (if gemerkt { LogicalSize::new(e.breite as f64, e.hoehe as f64) } else { LogicalSize::new(1600.0, 950.0) }, None);
        if let Some(m) = &schirm {
            let s = m.size().to_logical::<f64>(m.scale_factor());
            let k = if gemerkt { (1.0, 0.95) } else { (0.94, 0.88) };
            g = LogicalSize::new(g.width.min(s.width * k.0), g.height.min(s.height * k.1));
            let p = g.to_physical::<f64>(m.scale_factor());
            ort = Some(PhysicalPosition::new(m.position().x + ((m.size().width as f64 - p.width) * 0.5) as i32, m.position().y + ((m.size().height as f64 - p.height) * 0.42) as i32));
        }
        let symbol = |n: u32| Icon::from_resource(1, Some(winit::dpi::PhysicalSize::new(n, n))).ok();
        let mut a = Window::default_attributes()
            .with_title(NAME)
            .with_class_name(self.kennung.clone())
            .with_inner_size(g)
            .with_min_inner_size(KLEINSTES)
            .with_visible(false)
            .with_active(!self.ruhig)
            .with_window_icon(symbol(32))
            .with_taskbar_icon(symbol(256))
            .with_theme(Some(winit::window::Theme::Dark));
        if let Some(o) = ort {
            a = a.with_position(o);
        }
        let f = Arc::new(el.create_window(a).map_err(|e| format!("Fenster: {e}"))?);
        let hwnd = match f.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => HWND(h.hwnd.get() as *mut _),
            _ => return Err("Fenster ohne Kennung".into()),
        };
        TEST.set(self.ruhig);
        kopf_einrichten(hwnd);
        einpassen(hwnd);
        let anfang = Some(logisch(&f));
        // Erst jetzt: Sonst merkt sich Windows zum Wiederherstellen noch die Hoehe mit Titelzeile, und es waechst bei jedem Start
        if self.app.eigene.maximiert && !self.ruhig {
            f.set_maximized(true);
        }
        let (grafik, flaeche) = Grafik::neu(Some(f.clone().into()))?;
        let flaeche = flaeche.ok_or("Keine Anzeige")?;
        let s = f.inner_size();
        let mut werte = flaeche.get_default_config(&grafik.adapter, s.width.max(1), s.height.max(1)).ok_or("Grafikkarte kann dieses Fenster nicht bedienen")?;
        werte.format = grafik.format;
        // Nicht AutoVsync: das nimmt FifoRelaxed, und dort darf ein verspaetetes Bild mitten im Bildaufbau erscheinen
        werte.present_mode = wgpu::PresentMode::Fifo;
        werte.desired_maximum_frame_latency = 1;
        werte.view_formats = vec![];
        flaeche.configure(&grafik.dev, &werte);
        if self.messen.is_some() {
            let i = grafik.adapter.get_info();
            println!("Grafik: {:?}, {}, Ausgabe {:?} aus {:?}", i.backend, i.name, werte.present_mode, flaeche.get_capabilities(&grafik.adapter).present_modes);
        }
        let eingabe = egui_winit::State::new(self.ctx.clone(), ViewportId::ROOT, el, Some(f.scale_factor() as f32), None, Some(grafik.dev.limits().max_texture_dimension_2d as usize));
        self.offen = Some(Offen { fenster: f, hwnd, flaeche, werte, grafik, eingabe, gezeigt: false, anfang });
        self.start = Instant::now();
        self.zuletzt = self.start;
        Ok(())
    }

    /// Bedient gerade jemand? Dann laeuft alles im vollen Takt des Bildschirms
    fn nah(&self) -> bool {
        self.regung.elapsed().as_secs_f32() < 3.0
    }

    /// 0, wenn gerade nichts fallen soll
    fn fall_tempo(&self) -> f64 {
        if self.schonen { 0.0 } else { self.app.fall_tempo() as f64 }
    }
    fn fall_weiter(&mut self, jetzt: Instant) {
        self.fall = (self.fall.0 + (jetzt - self.fall.1).as_secs_f64().min(0.6) * self.fall_tempo(), jetzt);
    }
    /// Nur was vor dem stehenden Bild faellt, einen Schritt weiter
    fn fall_bild(&mut self, jetzt: Instant) {
        self.fall_weiter(jetzt);
        let Some(o) = &mut self.offen else { return };
        use wgpu::CurrentSurfaceTexture as T;
        // Passt die Flaeche nicht mehr, richtet das naechste ganze Bild sie neu ein
        if let T::Success(f) | T::Suboptimal(f) = o.flaeche.get_current_texture() {
            o.grafik.nur_zeit(&f.texture.create_view(&Default::default()), self.fall.0 as f32);
            o.grafik.queue.present(f);
        }
    }

    /// Die Grafikkarte ist weg: einmal von vorn. Passiert es gleich nach dem Start wieder, hilft das nicht.
    /// Ohne Grafikkarte dauert ein Bild auch mal Sekunden, darum zaehlen Zeit und Bilder
    fn ausfall(&mut self, el: &ActiveEventLoop, warum: &str) {
        self.app.sichern();
        if self.bilder < 60 || self.start.elapsed().as_secs() < 20 || !crate::daten::fassung::von_vorn(&crate::daten::fassung::startworte()) {
            self.fehler = Some(format!("Der Grafiktreiber antwortet nicht mehr. Starte den PC neu oder aktualisiere den Treiber.\n\n{warum}"));
        }
        el.exit();
    }

    fn bild(&mut self, el: &ActiveEventLoop) {
        let nah = self.nah();
        self.fall_weiter(Instant::now());
        let Some(o) = &mut self.offen else { return };
        if let Some(warum) = o.grafik.weg.get().cloned() {
            return self.ausfall(el, &warum);
        }
        let g = o.fenster.inner_size();
        // Klein in der Taskleiste misst das Fenster nur noch einen Streifen: dann nichts zeichnen und nichts umordnen
        if g.width == 0 || g.height == 0 || unsafe { IsIconic(o.hwnd).as_bool() } {
            return;
        }
        let jetzt = Instant::now();
        let dt = (jetzt - self.zuletzt).as_secs_f64();
        self.zuletzt = jetzt;
        self.hg_zeit += dt.min(0.1);
        let bewegt = self.app.schnell_an && nah;
        if (g.width, g.height) != (o.werte.width, o.werte.height) {
            (o.werte.width, o.werte.height) = (g.width, g.height);
            o.flaeche.configure(&o.grafik.dev, &o.werte);
        }
        let ppp = o.fenster.scale_factor() as f32;
        // Maximiert ein anderes Programm das Fenster, weiss winit es einen Moment zu spaet, und die volle Groesse wuerde gemerkt
        self.app.maximiert = unsafe { IsZoomed(o.hwnd) }.as_bool();
        self.app.vollbild = o.fenster.fullscreen().is_some();
        // Das Vollbild ist nur fuer jetzt: Beim naechsten Start gilt wieder das Fenster von davor
        let merken = o.gezeigt && !self.app.vollbild;
        if !self.app.maximiert && merken {
            let neu = logisch(&o.fenster);
            // Ein anderer Bildschirm rundet anders, das ist noch keine neue Groesse
            if o.anfang.is_none_or(|a| (a.0 - neu.0).abs().max((a.1 - neu.1).abs()) > 1.0) {
                (self.app.eigene.breite, self.app.eigene.hoehe) = neu;
                o.anfang = None;
            }
        }
        if merken {
            self.app.eigene.maximiert = self.app.maximiert;
        }
        self.app.griff = o.hwnd.0 as isize;
        let k = self.app.massstab(g.width as f32 / ppp, g.height as f32 / ppp);
        if self.ctx.zoom_factor() != k {
            self.ctx.set_zoom_factor(k);
        }
        let roh = o.eingabe.take_egui_input(&o.fenster);
        let t = (jetzt - self.start).as_secs_f64();
        self.app.zeiger_oben = zeiger_im_kopf(o.hwnd);
        let app = &mut self.app;
        let aus = self.ctx.run_ui(roh, |ui| app.rahmen(ui, t));
        o.eingabe.handle_platform_output(&o.fenster, aus.platform_output);
        let ppp = aus.pixels_per_point;
        ZIEHEN.with(|z| *z.borrow_mut() = self.app.ziehen.clone());
        PPP.set(ppp);
        self.dran = false;

        let (lagen, formen, hg) = crate::vorschau::lagen(&self.ctx, &mut self.app, aus.shapes, ppp);
        let (zeiger, zeiger_an) = self.app.licht();
        let wirkung = self.app.wirkung();
        let gerechnet = jetzt.elapsed();
        let ziel = {
            use wgpu::CurrentSurfaceTexture as T;
            match o.flaeche.get_current_texture() {
                T::Success(f) | T::Suboptimal(f) => Some(f),
                T::Outdated | T::Lost => {
                    o.flaeche.configure(&o.grafik.dev, &o.werte);
                    match o.flaeche.get_current_texture() {
                        T::Success(f) | T::Suboptimal(f) => Some(f),
                        _ => None,
                    }
                }
                _ => None,
            }
        };
        let gewartet = jetzt.elapsed();
        // Ohne Ziel trotzdem in eine Ersatzflaeche malen, damit keine Schrift-Aenderung verloren geht
        let auftrag = Auftrag {
            ppp,
            zeit: t,
            zeiger,
            zeiger_an,
            roehre: self.app.roehre(),
            relief: self.app.relief(),
            schirm: [8.0, 8.0],
            formen: [&formen[0], &formen[1], &formen[2]],
            lagen: [&lagen[0], &lagen[1], &lagen[2], &lagen[3]],
            delta: &aus.textures_delta,
            // Wolken und Nordlicht gehen mit der Uhr der Jahreszeit und stehen mit ihr
            hg_zeit: if self.app.polar() { self.fall.0 as f32 } else { (40.0 + (self.hg_zeit - 40.0) * hg.1 as f64) as f32 },
            hg_staerke: hg.0,
            hg_deckel: self.app.deckel,
            plasma: wirkung.plasma,
            deckkraft: 1.0,
            hintergrund: self.app.hintergrund(),
            hell: wirkung.hell,
            farbton: wirkung.farbton,
            schein: wirkung.schein,
            roehre_kraft: wirkung.roehre,
            polar: self.app.polar_werte(self.fall.0 as f32),
            still: self.app.ruht(),
            still_ganz: self.app.still(),
        };
        self.bilder = self.bilder.saturating_add(ziel.is_some() as u32);
        let gemalt = geschuetzt(|| match ziel {
            Some(f) => {
                let s = f.texture.create_view(&Default::default());
                o.grafik.zeichne(&s, g.width, g.height, &auftrag);
                o.fenster.pre_present_notify();
                o.grafik.queue.present(f);
            }
            None => o.grafik.nur_schrift(&aus.textures_delta),
        });
        if let Err(e) = gemalt {
            let warum = o.grafik.weg.get().cloned().unwrap_or(e);
            return self.ausfall(el, &warum);
        }
        if let Some(m) = self.messen.as_mut().filter(|_| bewegt && o.gezeigt) {
            m.push([dt as f32 * 1000.0, gerechnet.as_secs_f32() * 1000.0, (jetzt.elapsed() - gewartet).as_secs_f32() * 1000.0]);
        }
        if !o.gezeigt {
            o.gezeigt = true;
            self.regung = Instant::now();
            o.fenster.set_visible(true);
            crate::daten::fassung::bereit(&self.kennung);
            if o.grafik.adapter.get_info().device_type == wgpu::DeviceType::Cpu && !self.ruhig {
                // Abgeschickt ist das erste Bild schon. Fertig gemalt ist es erst, wenn das hier ankommt
                let (da, dev, weg) = (Arc::new(AtomicBool::new(false)), o.grafik.dev.clone(), o.grafik.weg.clone());
                let d = da.clone();
                o.grafik.queue.on_submitted_work_done(move || d.store(true, Relaxed));
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(30));
                    // Malt gerade niemand, holt sonst keiner die Antwort ab
                    let _ = dev.poll(wgpu::PollType::Poll);
                    if !da.load(Relaxed) && weg.get().is_none() {
                        crate::kasten(MB_ICONINFORMATION, &format!("{NAME} findet auf diesem PC keine Grafikkarte, deshalb muss der Prozessor das Bild malen. Das kann ein paar Minuten dauern.\n\nBleibt das Fenster leer, hilft meist ein aktueller Grafiktreiber."));
                    }
                });
            }
            // Erst jetzt: Vorher koennte die vorige Fassung noch zurueckkommen
            let (daten, mit, sagen) = (self.orte.daten.clone(), self.mit.clone(), self.app.sagen());
            std::thread::spawn(move || {
                if let Err(e) = crate::dienst::sorgen(&daten, &mit) {
                    let _ = sagen.send(e);
                }
            });
            if !self.ruhig {
                o.fenster.focus_window();
            }
        }
        let mut zu = false;
        for w in std::mem::take(&mut self.app.wuensche) {
            match w {
                Wunsch::Klein => o.fenster.set_minimized(true),
                Wunsch::Voll => o.fenster.set_fullscreen(o.fenster.fullscreen().is_none().then_some(Fullscreen::Borderless(None))),
                Wunsch::Gross if o.fenster.fullscreen().is_some() => o.fenster.set_fullscreen(None),
                Wunsch::Gross => o.fenster.set_maximized(!o.fenster.is_maximized()),
                Wunsch::Zu => zu = true,
            }
        }
        if zu {
            el.exit();
        }
    }
}

impl ApplicationHandler<Neu> for Programm {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.offen.is_none() {
            if let Err(e) = self.oeffnen(el) {
                self.fehler = Some(e);
                el.exit();
                return;
            }
            self.bild(el);
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, _: Neu) {
        self.dran = true;
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match &e {
            WindowEvent::RedrawRequested => {
                self.bild(el);
                return;
            }
            // Alt+F4, Taskleiste oder das Setup. Faehrt Windows herunter, kommt das hier nicht an und haelt niemanden auf
            WindowEvent::CloseRequested => {
                if self.app.darf_zu(self.start.elapsed().as_secs_f64()) {
                    el.exit();
                } else if let Some(o) = &self.offen {
                    // Die Rueckfrage muss man sehen
                    o.fenster.set_minimized(false);
                    o.fenster.focus_window();
                    self.dran = true;
                    self.regung = Instant::now();
                }
                return;
            }
            WindowEvent::Focused(an) => self.app.vorne_setzen(*an),
            _ => {}
        }
        if let Some(o) = &mut self.offen {
            let _ = o.eingabe.on_window_event(&o.fenster, &e);
            self.dran = true;
            self.regung = Instant::now();
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let n = Instant::now();
        let Some(o) = &self.offen else { return };
        if (n - self.geprueft).as_millis() > 400 {
            self.geprueft = n;
            // Im Testlauf liegt das Fenster neben dem Bildschirm, minimiert zaehlt aber auch dort
            let s = if self.ruhig { !unsafe { IsIconic(o.hwnd).as_bool() } } else { zu_sehen(o.hwnd) };
            if s != self.sichtbar {
                self.sichtbar = s;
                self.regung = n;
                self.app.sichtbar_setzen(s);
            }
            self.schonen = self.app.fall_tempo() > 0.0 && (vom_akku() || self.app.spiel_vorne());
        }
        if !self.sichtbar {
            el.set_control_flow(ControlFlow::WaitUntil(n + Duration::from_millis(450)));
            return;
        }
        // Voller Takt, solange jemand bedient; 60 Bilder, wenn nur Werte einschwingen; sonst 30 fuer den Hintergrund
        let pause = match (self.app.schnell_an, self.nah()) {
            _ if self.dran => Duration::ZERO,
            (true, true) => Duration::ZERO,
            (true, false) => Duration::from_micros(16_000),
            // Ohne Bewegung gibt es zwischendurch nichts zu zeichnen. Ein laufender Clip meldet jedes Bild selbst
            _ if self.app.ruht() => Duration::from_millis(500),
            _ => Duration::from_micros(33_000),
        };
        let mut naechstes = self.zuletzt + pause;
        if n >= naechstes {
            o.fenster.request_redraw();
            // Minimiert kommt die Aufforderung zum Zeichnen nie an: trotzdem bald wieder nachsehen
            el.set_control_flow(ControlFlow::WaitUntil(n + Duration::from_millis(450)));
            return;
        }
        // Dazwischen hoechstens 20-mal je Sekunde nur das, was faellt
        if self.fall_tempo() > 0.0 && o.gezeigt && o.grafik.faellt(o.werte.width, o.werte.height) {
            const TAKT: Duration = Duration::from_millis(50);
            if n >= self.fall.1 + TAKT {
                self.fall_bild(n);
            }
            naechstes = naechstes.min(self.fall.1 + TAKT);
        }
        el.set_control_flow(ControlFlow::WaitUntil(naechstes));
    }
}

fn vom_akku() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    let _ = unsafe { GetSystemPowerStatus(&mut s) };
    s.ACLineStatus == 0
}
/// Ist wenigstens ein Stueck des Fensters zu sehen?
fn zu_sehen(h: HWND) -> bool {
    unsafe {
        if IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() {
            return false;
        }
        let mut weg = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut weg as *mut _ as *mut _, 4);
        if weg != 0 {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return true;
        }
        for i in 0..36 {
            let (x, y) = (i % 6, i / 6);
            let p = POINT { x: r.left + 12 + (r.right - r.left - 24) * x / 5, y: r.top + 12 + (r.bottom - r.top - 24) * y / 5 };
            if GetAncestor(WindowFromPoint(p), GA_ROOT) == h {
                return true;
            }
        }
        false
    }
}

// ---------- eigene Kopfzeile ----------
thread_local! {
    static ZIEHEN: RefCell<Vec<Rect>> = const { RefCell::new(Vec::new()) };
    static PPP: Cell<f32> = const { Cell::new(1.0) };
    static VORHER: Cell<isize> = const { Cell::new(0) };
    static TEST: Cell<bool> = const { Cell::new(false) };
}

/// Wo der Zeiger ueber dem Fenster steht. Ueber der Titelzeile meldet Windows ihn der App als weg,
/// das Mauslicht ginge dort an jeder Luecke zwischen zwei Knoepfen aus.
fn zeiger_im_kopf(h: HWND) -> Option<Pos2> {
    if TEST.get() {
        return None;
    }
    let mut p = POINT::default();
    unsafe {
        GetCursorPos(&mut p).ok()?;
        if WindowFromPoint(p) != h || !ScreenToClient(h, &mut p).as_bool() {
            return None;
        }
    }
    let k = PPP.get();
    Some(pos2(p.x as f32 / k, p.y as f32 / k))
}

/// Im Vollbild gibt es keinen Rahmen, der abzuziehen waere
fn rahmenlos(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0 }
}
fn rahmenbreite(h: HWND) -> (i32, i32) {
    unsafe {
        let dpi = GetDpiForWindow(h);
        let pad = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
        (GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + pad, GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + pad)
    }
}

/// Innengroesse, wie sie gemerkt wird: unabhaengig von der Vergroesserung in Windows
fn logisch(f: &Window) -> (f32, f32) {
    let g = f.inner_size().to_logical::<f32>(f.scale_factor());
    (g.width.round(), g.height.round())
}

/// Platz auf dem Bildschirm, auf dem das Fenster steht, ohne Taskleiste
fn freier_platz(h: HWND) -> Option<RECT> {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) }.as_bool().then_some(m.rcWork)
}
/// Das Fenster so verschoben und notfalls verkleinert, dass es ganz auf den freien Platz passt
fn passend(w: RECT, frei: RECT) -> RECT {
    let (b, h) = ((w.right - w.left).min(frei.right - frei.left), (w.bottom - w.top).min(frei.bottom - frei.top));
    let (x, y) = (w.left.clamp(frei.left, frei.right - b), w.top.clamp(frei.top, frei.bottom - h));
    RECT { left: x, top: y, right: x + b, bottom: y + h }
}
fn einpassen(h: HWND) {
    let mut w = RECT::default();
    let (Ok(()), Some(frei)) = (unsafe { GetWindowRect(h, &mut w) }, freier_platz(h)) else { return };
    let r = passend(w, frei);
    if r != w {
        let _ = unsafe { SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
    }
}

/// Die Titelzeile wird zur Flaeche der App, der Rahmen von Windows bleibt.
fn kopf_einrichten(h: HWND) {
    unsafe {
        let an = 1i32;
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &an as *const _ as *const _, 4);
        let mut vorher = RECT::default();
        let _ = GetClientRect(h, &mut vorher);
        VORHER.set(SetWindowLongPtrW(h, GWLP_WNDPROC, verfahren as *const () as isize));
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        let (mut nachher, mut ganz) = (RECT::default(), RECT::default());
        let _ = GetClientRect(h, &mut nachher);
        let _ = GetWindowRect(h, &mut ganz);
        let mehr = nachher.bottom - vorher.bottom;
        if mehr > 0 {
            let _ = SetWindowPos(h, None, 0, 0, ganz.right - ganz.left, ganz.bottom - ganz.top - mehr, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

unsafe extern "system" fn verfahren(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let weiter = || {
            let v: WNDPROC = std::mem::transmute::<isize, WNDPROC>(VORHER.get());
            CallWindowProcW(v, h, m, wp, lp)
        };
        match m {
            // Die kleinste Groesse gilt nur, soweit der Bildschirm sie hergibt
            WM_GETMINMAXINFO => {
                let r = weiter();
                if let Some(frei) = freier_platz(h) {
                    let k = &mut (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize;
                    (k.x, k.y) = (k.x.min(frei.right - frei.left), k.y.min(frei.bottom - frei.top));
                }
                r
            }
            WM_NCCALCSIZE if wp.0 != 0 && rahmenlos(h) => LRESULT(0),
            WM_NCHITTEST if rahmenlos(h) => LRESULT(HTCLIENT as isize),
            WM_NCCALCSIZE if wp.0 != 0 => {
                let (fx, fy) = rahmenbreite(h);
                let r = &mut (*(lp.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                r.left += fx;
                r.right -= fx;
                r.bottom -= fy;
                // Maximiert ragt das Fenster rundum um den Rahmen ueber den Bildschirm hinaus
                if IsZoomed(h).as_bool() {
                    r.top += fy;
                }
                LRESULT(0)
            }
            // Im Testlauf liegt der echte Zeiger woanders: Windows wuerde ihn sofort wieder abmelden
            0x02A3 if TEST.get() => LRESULT(0),
            WM_NCHITTEST => {
                let r = DefWindowProcW(h, m, wp, lp);
                if r.0 as u32 != HTCLIENT {
                    return r;
                }
                let (x, y) = ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32);
                if !IsZoomed(h).as_bool() {
                    let (fx, fy) = rahmenbreite(h);
                    let mut w = RECT::default();
                    let _ = GetWindowRect(h, &mut w);
                    if y < w.top + fy {
                        return LRESULT(if x < w.left + 2 * fx { HTTOPLEFT } else if x >= w.right - 2 * fx { HTTOPRIGHT } else { HTTOP } as isize);
                    }
                }
                let mut p = POINT { x, y };
                let _ = ScreenToClient(h, &mut p);
                let k = PPP.get();
                let p = pos2(p.x as f32 / k, p.y as f32 / k);
                let frei = p.y < KOPF_H && ZIEHEN.with(|z| z.try_borrow().map(|z| z.iter().any(|r| r.contains(p))).unwrap_or(false));
                LRESULT(if frei { HTCAPTION } else { HTCLIENT } as isize)
            }
            _ => weiter(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }
    #[test]
    fn das_fenster_passt_immer_auf_den_bildschirm() {
        // 1024x768 mit Taskleiste: Der Schliessen-Knopf lag rechts draussen
        assert_eq!(passend(r(-48, 25, 1088, 733), r(0, 0, 1024, 720)), r(0, 12, 1024, 720));
        // 1920x1080 bei 150 %, Nebenbildschirm links, Taskleiste oben
        assert_eq!(passend(r(-1810, 10, -106, 1072), r(-1920, 72, 0, 1080)), r(-1810, 72, -106, 1080));
        // Was passt, bleibt, wo es ist
        assert_eq!(passend(r(160, 54, 1776, 1012), r(0, 0, 1920, 1032)), r(160, 54, 1776, 1012));
    }
}
