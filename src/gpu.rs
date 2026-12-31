//! Grafik auf der Karte: Hintergrund, Glas, Schirmbild, Schein. Kein Browserteil.
//!
//! Ein Bild entsteht so: Rauch (klein, 30 je Sekunde) → Grund mit Plasma → Weichzeichner-Stufen →
//! Szene 1 (Glasscheiben, Regler, Schrift) → Kopie davon, wieder in Stufen → Szene 2 (Glasgriffe und
//! Aufgelegtes, das den Inhalt darunter bricht) → Schein → fertiges Bild.

use egui::epaint::{textures::TexturesDelta, ClippedPrimitive};
use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
use crate::looks::Stoffe;
use wgpu::*;

pub const HDR: TextureFormat = TextureFormat::Rgba16Float;
/// Stufen des Weichzeichners (Stufe 0 = halbe Aufloesung)
const STUFEN: u32 = 5;
const SCHEIN_STUFEN: u32 = 6;

/// Eine Form der Oberflaeche. Aufbau wie in form.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Form {
    pub mitte: [f32; 4],
    pub art: [f32; 4],
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub p: [f32; 4],
    pub clip: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GrundWerte {
    res: [f32; 2],
    zeit: f32,
    deckel: f32,
    staerke: f32,
    plasma: f32,
    licht: [f32; 2],
    licht_an: f32,
    punkte: f32,
    hell: f32,
    farbton: f32,
    faden: f32,
    wechsel: f32,
    bunt: f32,
    bunt_alt: f32,
    ton: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BildWerte {
    groesse: [f32; 2],
    ppp: f32,
    zeit: f32,
    zeiger: [f32; 2],
    zeiger_an: f32,
    phase: f32,
    roehre: [f32; 4],
    modus: [f32; 4],
    relief: [f32; 4],
    ton: [f32; 4],
    st: Stoffe,
}

/// Aufbau wie in looks_grund.wgsl
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LookWerte {
    grund: crate::looks::Grund,
    punkte: [f32; 2],
    zeit: f32,
    weich: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct EndeWerte {
    schein: f32,
    zeit: f32,
    deckkraft: f32,
    frei: f32,
}

/// Mehr Kacheln hat keine Seite
const KACHELN: usize = 48;
/// Aufbau wie in jahreszeit.wgsl
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ZeitWerte {
    groesse: [f32; 2],
    ppp: f32,
    zeit: f32,
    art: f32,
    hell: f32,
    hinter: f32,
    zahl: f32,
    kacheln: [[f32; 4]; KACHELN],
    schrift: [[f32; 4]; 2],
}

/// Was gerade faellt
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Jahreszeit {
    Winter = 1,
    Fruehling,
    Sommer,
    Herbst,
}
impl Jahreszeit {
    /// Teile auf einer Flaeche von 1600 x 900 Punkten
    fn zahl(self) -> f32 {
        match self {
            Self::Winter => 95.0,
            Self::Fruehling => 24.0,
            Self::Sommer => 22.0,
            Self::Herbst => 17.0,
        }
    }
}
/// Einer der Looks aus looks.rs
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub farben: &'a crate::looks::Farben,
    /// Welcher Hintergrund: 1 bis 6 wie in `looks::NEUE`, 0 der alte
    pub art: usize,
    /// Wie viel von ihm zu sehen ist, 0 bis 1. Den Rest zeigt noch einer der vier alten
    pub kraft: f32,
    /// Geht mit jeder Aenderung weiter
    pub nr: u64,
}
/// Der ruhige Look „Polarlicht“: eigener, stehender Grund und davor die Jahreszeit
#[derive(Clone, Copy)]
pub struct Polar<'a> {
    /// Was faellt, seine eigene Uhr, und wie stark es durch die Kacheln scheint
    pub zeit: Option<(Jahreszeit, f32)>,
    pub hinter: f32,
    /// Wie viel von Lunox, Morgenrot und Nachtblau darauf liegt
    pub ton: [f32; 3],
    pub look: Option<Look<'a>>,
    /// Schrift, die ohne Kachel auf dem Grund steht: Mitte und halbe Groesse in Punkten
    pub schrift: [[f32; 4]; 2],
}

/// Welcher Hintergrund, und wie er sich mit dem Plasma-Licht vertraegt
#[derive(Clone, Copy)]
pub struct Hintergrund<'a> {
    /// Kennung aus `HINTERGRUENDE`, oder die eines eigenen Bildes
    pub id: &'a str,
    pub foto: Option<&'a image::RgbaImage>,
    /// Anteil von weichem Licht und leuchtenden Faeden
    pub licht: f32,
    pub faden: f32,
    /// In seinen eigenen Farben statt im Farbton des Looks
    pub bunt: bool,
}

/// Alles, was ein Bild ausmacht. Drei Lagen Schrift: Szene 1, Szene 2, Schirmbild.
pub struct Auftrag<'a> {
    pub ppp: f32,
    pub zeit: f64,
    pub zeiger: [f32; 2],
    pub zeiger_an: f32,
    pub roehre: [f32; 4],
    /// Richtung zum Licht und Glanz der Knoepfe
    pub relief: [f32; 4],
    pub schirm: [f32; 2],
    pub formen: [&'a [Form]; 3],
    pub lagen: [&'a [ClippedPrimitive]; 4],
    pub delta: &'a TexturesDelta,
    pub hg_zeit: f32,
    pub hg_staerke: f32,
    /// Hoechste Helligkeit des Rauchs: Startseite kraeftig, andere Seiten ruhig
    pub hg_deckel: f32,
    pub plasma: f32,
    pub deckkraft: f32,
    pub hintergrund: Hintergrund<'a>,
    pub hell: f32,
    /// Farbton des Looks, 0 bis 1
    pub farbton: f32,
    pub schein: f32,
    pub roehre_kraft: f32,
    pub polar: Option<Polar<'a>>,
    /// Ohne Bewegung: Nichts flackert, und ein neuer Hintergrund ist sofort da
    pub still: bool,
    /// „Bewegung: Aus“, dann springt auch der Grund von „Polarlicht“ sofort um
    pub still_ganz: bool,
}

struct Tex {
    tex: Texture,
    sicht: TextureView,
    stufen: Vec<TextureView>,
    w: u32,
    h: u32,
}

struct Ziel {
    w: u32,
    h: u32,
    rauch: Tex,
    /// Der vorige Hintergrund, solange er ausblendet
    alt: Tex,
    grund: Tex,
    /// Der Grund des vorigen Looks und sein weiches Bild, nur solange er ausblendet
    grund_alt: Option<[Tex; 2]>,
    weich: Tex,
    szene: Tex,
    kopie: Tex,
    weich2: Tex,
    schein: Tex,
}

pub struct Grafik {
    /// Der Treiber hat die Grafikkarte weggenommen (Update, Absturz): Ab dann zeichnet hier nichts mehr. Darin steht, warum
    pub weg: std::sync::Arc<std::sync::OnceLock<String>>,
    pub adapter: Adapter,
    pub dev: Device,
    pub queue: Queue,
    bgl_grund: BindGroupLayout,
    bgl_form: BindGroupLayout,
    bgl_ende: BindGroupLayout,
    bgl_zeit: BindGroupLayout,
    m_bilder: ShaderModule,
    /// Je Hintergrund ein Programm, gebaut beim ersten Zeigen
    hintergruende: std::collections::HashMap<String, RenderPipeline>,
    p_grund: RenderPipeline,
    p_klein: RenderPipeline,
    p_hell: RenderPipeline,
    p_gross: RenderPipeline,
    p_form: RenderPipeline,
    p_kopie: RenderPipeline,
    p_ende: RenderPipeline,
    p_polar: RenderPipeline,
    m_grund: ShaderModule,
    /// Erst laden, wenn einer dieser Looks zu sehen ist: Ohne Grafikkarte zaehlt beim Start jeder Shader
    m_looks: Option<ShaderModule>,
    /// Je Look aus looks.rs ein Hintergrund, gebaut beim ersten Zeigen
    p_looks: [Option<RenderPipeline>; 6],
    /// Blendet den vorigen Grund aus
    p_darueber: Option<RenderPipeline>,
    p_zeit: RenderPipeline,
    pub format: TextureFormat,
    abtaster: Sampler,
    u_grund: Buffer,
    /// Scharf und fuer hinter das Glas
    u_look: [Buffer; 2],
    u_form: [Buffer; 3],
    u_ende: Buffer,
    u_zeit: Buffer,
    /// Was beim letzten ganzen Bild fiel und wie viele Teile, fuer `nur_zeit`
    faellt: Option<(ZeitWerte, u32)>,
    formen: [Buffer; 3],
    egui: [Renderer; 4],
    leer: Tex,
    schirm: Tex,
    ziel: Option<Ziel>,
    /// Welcher Takt mit welchen Einstellungen zuletzt gerechnet wurde
    rauch_bild: (i64, u64),
    /// Wann der Hintergrund gewechselt hat, und ob der alte und der jetzige eigene Farben haben
    wechsel: (f64, f32, f32),
    /// Das eigene Bild, das gerade auf der Grafikkarte liegt
    /// Kennung, ob in eigenen Farben, und das Bild
    foto: Option<(String, bool, Tex)>,
    /// Womit der stehende Grund zuletzt gezeichnet wurde. Steht dasselbe an, bleibt er
    grund_fuer: Option<GrundFuer>,
    /// Welcher Hintergrund zuletzt dran war und seit wann
    grund_art: (usize, f64),
}
/// Look, Nummer seiner letzten Aenderung, Schritt der Wolken, hell, alte Looks
type GrundFuer = (usize, u64, i64, f32, [f32; 3]);
/// So lange blendet ein Hintergrund in den naechsten
const WECHSEL: f64 = 0.6;
/// Der alte Grund liegt mit `set_blend_constant` darueber
const DARUEBER: BlendState = BlendState {
    color: BlendComponent { src_factor: BlendFactor::Constant, dst_factor: BlendFactor::OneMinusConstant, operation: BlendOperation::Add },
    alpha: BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
};

fn neu_tex(dev: &Device, name: &str, w: u32, h: u32, stufen: u32, fmt: TextureFormat) -> Tex {
    let (w, h) = (w.max(1), h.max(1));
    let tex = dev.create_texture(&TextureDescriptor {
        label: Some(name),
        size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: stufen,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: fmt,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let sicht = tex.create_view(&TextureViewDescriptor::default());
    let st = (0..stufen)
        .map(|i| tex.create_view(&TextureViewDescriptor { base_mip_level: i, mip_level_count: Some(1), ..Default::default() }))
        .collect();
    Tex { tex, sicht, stufen: st, w, h }
}

/// Im Entwicklungsbau kommen die Shader aus KZ_SHADER (Ordner), sonst immer aus der exe.
fn quelle(name: &str) -> String {
    #[cfg(debug_assertions)]
    if let Ok(d) = std::env::var("KZ_SHADER") {
        if let Ok(t) = std::fs::read_to_string(std::path::Path::new(&d).join(name)) {
            return match name {
                "ton.wgsl" => crate::palette::ton_wgsl() + &t,
                "polar.wgsl" => crate::looks::stoffe_wgsl() + &t,
                _ => t,
            };
        }
    }
    match name {
        "kopf.wgsl" => include_str!("../shader/kopf.wgsl"),
        "bilder.wgsl" => include_str!("../shader/bilder.wgsl"),
        "grund.wgsl" => include_str!("../shader/grund.wgsl"),
        "form.wgsl" => include_str!("../shader/form.wgsl"),
        "polar.wgsl" => return crate::looks::stoffe_wgsl() + include_str!("../shader/polar.wgsl"),
        "looks_grund.wgsl" => include_str!("../shader/looks_grund.wgsl"),
        "ton.wgsl" => return crate::palette::ton_wgsl() + include_str!("../shader/ton.wgsl"),
        "laub.wgsl" => include_str!("../shader/laub.wgsl"),
        "jahreszeit.wgsl" => include_str!("../shader/jahreszeit.wgsl"),
        _ => include_str!("../shader/ende.wgsl"),
    }
    .to_string()
}

const ADDIEREN: BlendState = BlendState {
    color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
    alpha: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
};

thread_local! {
    /// Hier zeichnet gerade die Grafik: Ein Abbruch wird aufgefangen und braucht keine Meldung
    pub static GESCHUETZT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// egui-wgpu bricht ab, wenn die Karte mitten im Bild wegfaellt
pub fn geschuetzt<T>(tun: impl FnOnce() -> T) -> Result<T, String> {
    GESCHUETZT.set(true);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(tun));
    GESCHUETZT.set(false);
    r.map_err(|e| e.downcast::<String>().map_or_else(|_| "Abbruch beim Zeichnen".into(), |t| *t))
}

impl Grafik {
    /// `fenster`: Ziel fuer die Anzeige; ohne Fenster wird nur in Bilder gezeichnet.
    pub fn neu<'w>(fenster: Option<SurfaceTarget<'w>>) -> Result<(Self, Option<Surface<'w>>), String> {
        let mut wunsch = InstanceDescriptor::new_without_display_handle();
        wunsch.backends = Backends::DX12 | Backends::VULKAN;
        let inst = Instance::new(wunsch);
        let flaeche = match fenster {
            Some(f) => Some(inst.create_surface(f).map_err(|e| format!("Anzeige: {e}"))?),
            None => None,
        };
        let adapter = pollster::block_on(inst.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: flaeche.as_ref(),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| format!("Keine passende Grafikkarte: {e}"))?;
        let (dev, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            label: Some("lunox"),
            required_limits: Limits::default().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| format!("Grafikkarte: {e}"))?;

        let weg = std::sync::Arc::new(std::sync::OnceLock::new());
        let (w, karte) = (weg.clone(), adapter.get_info().name);
        dev.set_device_lost_callback(move |_, warum| _ = w.set(format!("{karte}: {warum}")));
        // Im Fenster kommen nach einer verlorenen Karte noch Fehler hinterher, und wgpu beendet dabei sonst das Programm, bevor es neu starten kann
        if flaeche.is_some() {
            let w = weg.clone();
            dev.on_uncaptured_error(std::sync::Arc::new(move |e: wgpu::Error| {
                eprintln!("Grafik: {e}");
                let _ = w.set(e.to_string());
            }));
        }

        let format = match &flaeche {
            Some(f) => {
                let c = f.get_capabilities(&adapter);
                [TextureFormat::Bgra8Unorm, TextureFormat::Rgba8Unorm]
                    .into_iter()
                    .find(|x| c.formats.contains(x))
                    .or(c.formats.first().copied())
                    .unwrap_or(TextureFormat::Bgra8Unorm)
            }
            None => TextureFormat::Rgba8Unorm,
        };

        let uni = |b: u32| BindGroupLayoutEntry {
            binding: b,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let bild = |b: u32| BindGroupLayoutEntry {
            binding: b,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let abt = |b: u32| BindGroupLayoutEntry {
            binding: b,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(SamplerBindingType::Filtering),
            count: None,
        };
        let bgl_grund = dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("grund"), entries: &[uni(0), bild(1), abt(2), bild(3)] });
        let bgl_form = dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("form"), entries: &[uni(0), bild(1), bild(2), abt(3), bild(4)] });
        let bgl_ende = dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("ende"), entries: &[uni(0), bild(1), abt(2), bild(3)] });
        let bgl_zeit = dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("zeit"), entries: &[uni(0), bild(1)] });

        let modul = |n: &str, vor: &[&str]| modul(&dev, n, vor);
        let (m_grund, m_bilder, m_form, m_ende) = (modul("grund.wgsl", &["ton.wgsl", "kopf.wgsl"]), modul("bilder.wgsl", &["kopf.wgsl"]), modul("form.wgsl", &["ton.wgsl", "laub.wgsl", "polar.wgsl"]), modul("ende.wgsl", &[]));
        let m_zeit = modul("jahreszeit.wgsl", &["laub.wgsl"]);

        let bau = |name: &str, m: &ShaderModule, bgl: &BindGroupLayout, fs: &str, fmt: TextureFormat, blend: Option<BlendState>, formen: bool| bauen(&dev, name, m, bgl, fs, fmt, blend, if formen { Punkte::Formen } else { Punkte::Vollbild });
        let p_grund = bau("grund", &m_grund, &bgl_grund, "fs_grund", HDR, None, false);
        let p_klein = bau("klein", &m_grund, &bgl_grund, "fs_klein", HDR, None, false);
        let p_hell = bau("hell", &m_grund, &bgl_grund, "fs_hell", HDR, None, false);
        let p_gross = bau("gross", &m_grund, &bgl_grund, "fs_gross", HDR, Some(ADDIEREN), false);
        let p_kopie = bau("kopie", &m_grund, &bgl_grund, "fs_kopie", HDR, None, false);
        let p_form = bau("form", &m_form, &bgl_form, "fs", HDR, Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), true);
        let p_ende = bau("ende", &m_ende, &bgl_ende, "fs", format, None, false);
        let p_polar = bau("polar", &m_grund, &bgl_grund, "fs_polar", HDR, None, false);
        let p_zeit = bauen(&dev, "zeit", &m_zeit, &bgl_zeit, "fs", format, Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), Punkte::Ecken);

        let abtaster = dev.create_sampler(&SamplerDescriptor {
            label: Some("linear"),
            address_mode_u: AddressMode::MirrorRepeat,
            address_mode_v: AddressMode::MirrorRepeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..Default::default()
        });
        let puffer = |n: &str, g: usize, nutz: BufferUsages| dev.create_buffer(&BufferDescriptor { label: Some(n), size: g as u64, usage: nutz | BufferUsages::COPY_DST, mapped_at_creation: false });
        let u_grund = puffer("u_grund", std::mem::size_of::<GrundWerte>(), BufferUsages::UNIFORM);
        let u_look = [0, 1].map(|_| puffer("u_look", std::mem::size_of::<LookWerte>(), BufferUsages::UNIFORM));
        let u_form = [0, 1, 2].map(|_| puffer("u_form", std::mem::size_of::<BildWerte>(), BufferUsages::UNIFORM));
        let u_ende = puffer("u_ende", std::mem::size_of::<EndeWerte>(), BufferUsages::UNIFORM);
        let u_zeit = puffer("u_zeit", std::mem::size_of::<ZeitWerte>(), BufferUsages::UNIFORM);
        let formen = [0, 1, 2].map(|_| puffer("formen", 256 * std::mem::size_of::<Form>(), BufferUsages::VERTEX));
        let egui = [0, 1, 2, 3].map(|_| Renderer::new(&dev, HDR, RendererOptions { dithering: false, ..Default::default() }));
        let leer = neu_tex(&dev, "leer", 1, 1, 1, HDR);
        let schirm = neu_tex(&dev, "schirm", 8, 8, 1, HDR);
        Ok((
            Self {
                weg,
                adapter, dev, queue, bgl_grund, bgl_form, bgl_ende, bgl_zeit, m_bilder, hintergruende: Default::default(), p_grund, p_klein, p_hell, p_gross, p_form, p_kopie, p_ende, p_polar, m_grund, m_looks: None, p_looks: Default::default(), p_darueber: None, p_zeit, format, abtaster,
                u_grund, u_look, u_form, u_ende, u_zeit, faellt: None, formen, egui, leer, schirm, ziel: None, rauch_bild: (-1, 0), wechsel: (-9.0, 0.0, 0.0), foto: None, grund_fuer: None, grund_art: (0, -9.0),
            },
            flaeche,
        ))
    }

    fn ziel_bereit(&mut self, w: u32, h: u32) {
        if self.ziel.as_ref().is_some_and(|z| z.w == w && z.h == h) {
            return;
        }
        let d = &self.dev;
        let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
        self.ziel = Some(Ziel {
            w,
            h,
            rauch: neu_tex(d, "rauch", 1, 1, 1, HDR),
            alt: neu_tex(d, "rauch", 1, 1, 1, HDR),
            grund: neu_tex(d, "grund", w, h, 1, HDR),
            grund_alt: None,
            weich: neu_tex(d, "weich", hw, hh, STUFEN, HDR),
            szene: neu_tex(d, "szene", w, h, 1, HDR),
            kopie: neu_tex(d, "kopie", w, h, 1, HDR),
            weich2: neu_tex(d, "weich2", hw, hh, STUFEN, HDR),
            schein: neu_tex(d, "schein", hw, hh, SCHEIN_STUFEN, HDR),
        });
        self.rauch_bild = (-1, 0);
        self.grund_fuer = None;
        self.wechsel.0 = -9.0;
    }

    fn bg_grund(&self, t: &TextureView, t2: &TextureView) -> BindGroup {
        self.bg_grund_mit(&self.u_grund, t, t2)
    }
    fn bg_grund_mit(&self, u: &Buffer, t: &TextureView, t2: &TextureView) -> BindGroup {
        self.dev.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.bgl_grund,
            entries: &[
                BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                BindGroupEntry { binding: 1, resource: BindingResource::TextureView(t) },
                BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&self.abtaster) },
                BindGroupEntry { binding: 3, resource: BindingResource::TextureView(t2) },
            ],
        })
    }

    fn vollbild(&self, enc: &mut CommandEncoder, name: &str, p: &RenderPipeline, von: &TextureView, nach: &TextureView, laden: bool) {
        self.vollbild2(enc, name, p, [von, &self.leer.sicht], nach, laden);
    }
    fn vollbild2(&self, enc: &mut CommandEncoder, name: &str, p: &RenderPipeline, von: [&TextureView; 2], nach: &TextureView, laden: bool) {
        let bg = self.bg_grund(von[0], von[1]);
        let mut rp = beginne(enc, name, nach, laden);
        rp.set_pipeline(p);
        rp.set_bind_group(0, &bg, &[]);
        rp.draw(0..3, 0..1);
    }

    /// Der stehende Grund und sein weiches Bild. Ein Look, der sich nicht aendert, kostet hier nichts
    fn grund_polar(&mut self, enc: &mut CommandEncoder, a: &Auftrag, p: &Polar) {
        let look = p.look.filter(|l| l.kraft > 0.5);
        let art = look.map_or(0, |l| l.art);
        // Wolken und Nordlicht ziehen in Schritten, die kleiner sind als ein Punkt. Ohne Grafikkarte stehen sie
        let takt = if self.adapter.get_info().device_type == DeviceType::Cpu { 1e6 } else { [0.0, 2.0, 0.0, 0.0, 1.0, 0.0, 0.0][art] };
        let schritt = if takt > 0.0 { (a.hg_zeit / takt) as i64 } else { 0 };
        let z = self.ziel.as_mut().unwrap();
        // Ein anderer Hintergrund: Der bisherige bleibt liegen und blendet aus
        if art != self.grund_art.0 {
            let da = self.grund_fuer.is_some() && !a.still_ganz;
            if da {
                let grund = neu_tex(&self.dev, "grund", z.w, z.h, 1, HDR);
                let weich = neu_tex(&self.dev, "weich", z.weich.w, z.weich.h, STUFEN, HDR);
                z.grund_alt = Some([std::mem::replace(&mut z.grund, grund), std::mem::replace(&mut z.weich, weich)]);
            }
            self.grund_art = (art, if da { a.zeit } else { -9.0 });
        }
        let rest = 1.0 - ((a.zeit - self.grund_art.1) / WECHSEL).clamp(0.0, 1.0);
        let rest = rest * rest * (3.0 - 2.0 * rest);
        let fuer = (art, look.map_or(0, |l| l.nr), schritt, if art == 0 { a.hell } else { 0.0 }, if art == 0 { p.ton } else { [0.0; 3] });
        if self.grund_fuer == Some(fuer) {
            return;
        }
        // Solange noch etwas ausblendet, gilt das Bild nur einmal
        self.grund_fuer = (rest <= 0.0).then_some(fuer);
        if rest <= 0.0 {
            z.grund_alt = None;
        }
        if let Some(l) = look {
            let p = &mut self.p_looks[art - 1];
            if p.is_none() {
                let name = crate::looks::NEUE[art - 1];
                let m = self.m_looks.get_or_insert_with(|| modul(&self.dev, "looks_grund.wgsl", &["kopf.wgsl"]));
                *p = Some(bauen(&self.dev, name, m, &self.bgl_grund, &format!("fs_{name}"), HDR, None, Punkte::Vollbild));
            }
            for (i, u) in self.u_look.iter().enumerate() {
                let w = LookWerte { grund: l.farben.grund, punkte: [z.w as f32 / a.ppp, z.h as f32 / a.ppp], zeit: schritt as f32 * takt, weich: i as f32 };
                self.queue.write_buffer(u, 0, bytemuck::bytes_of(&w));
            }
        }
        let z = self.ziel.as_ref().unwrap();
        if z.grund_alt.is_some() {
            self.p_darueber.get_or_insert_with(|| bauen(&self.dev, "darueber", &self.m_grund, &self.bgl_grund, "fs_kopie", HDR, Some(DARUEBER), Punkte::Vollbild));
        }
        let ziele = [&z.grund.sicht, &z.weich.stufen[0]];
        for (i, nach) in ziele.into_iter().enumerate() {
            match self.p_looks.get(art.wrapping_sub(1)).and_then(|p| p.as_ref()) {
                None if i == 0 => self.vollbild(enc, "polar", &self.p_polar, &self.leer.sicht, nach, false),
                None => self.vollbild(enc, "weich", &self.p_klein, &z.grund.sicht, nach, false),
                Some(p) => {
                    let bg = self.bg_grund_mit(&self.u_look[i], &self.leer.sicht, &self.leer.sicht);
                    let mut rp = beginne(enc, "look", nach, false);
                    rp.set_pipeline(p);
                    rp.set_bind_group(0, &bg, &[]);
                    rp.draw(0..3, 0..1);
                }
            }
        }
        // Erst jetzt, sonst kaeme der scharfe alte Grund mit ins weiche Bild. Hinter dem Glas sind Himmel und Nordlicht dunkler
        if let (Some(alt), Some(p)) = (&z.grund_alt, &self.p_darueber) {
            for (alt, nach) in alt.iter().zip(ziele) {
                let bg = self.bg_grund(&alt.stufen[0], &self.leer.sicht);
                let mut rp = beginne(enc, "look", nach, true);
                rp.set_pipeline(p);
                rp.set_bind_group(0, &bg, &[]);
                rp.set_blend_constant(Color { r: rest, g: rest, b: rest, a: rest });
                rp.draw(0..3, 0..1);
            }
        }
        self.weich_stufen(enc, &z.weich, 1);
    }
    /// Jede Stufe halb so gross wie die vorige
    fn weich_stufen(&self, enc: &mut CommandEncoder, t: &Tex, ab: usize) {
        for i in ab..STUFEN as usize {
            self.vollbild(enc, "weich", &self.p_klein, &t.stufen[i - 1], &t.stufen[i], false);
        }
    }

    /// Zeichnet ein Bild nach `nach` (Groesse w×h, Format `self.format`).
    pub fn zeichne(&mut self, nach: &TextureView, w: u32, h: u32, a: &Auftrag) {
        self.ziel_bereit(w, h);
        for r in &mut self.egui {
            for (id, teile) in &a.delta.set {
                for d in teile {
                    r.update_texture(&self.dev, &self.queue, *id, d);
                }
            }
        }
        // Schirmbild in der Groesse der Roehre
        let (sw, sh) = ((a.schirm[0] * a.ppp).round().max(8.0) as u32, (a.schirm[1] * a.ppp).round().max(8.0) as u32);
        if self.schirm.w != sw || self.schirm.h != sh {
            let st = 6.min(32 - sw.min(sh).leading_zeros()).max(1);
            self.schirm = neu_tex(&self.dev, "schirm", sw, sh, st, HDR);
        }
        let hg = a.hintergrund;
        let programm = if hg.foto.is_some() { "eigen" } else { hg.id };
        if a.polar.is_none() && !self.hintergruende.contains_key(programm) {
            let p = bauen(&self.dev, programm, &self.m_bilder, &self.bgl_grund, &format!("fs_{programm}"), HDR, None, Punkte::Vollbild);
            self.hintergruende.insert(programm.to_string(), p);
        }
        if let Some(f) = hg.foto.filter(|_| self.foto.as_ref().is_none_or(|f| f.0 != hg.id || f.1 != hg.bunt)) {
            let t = neu_tex(&self.dev, "foto", f.width(), f.height(), 1, TextureFormat::Rgba8UnormSrgb);
            let (breite, hoehe) = f.dimensions();
            let mut roh = std::borrow::Cow::Borrowed(f.as_raw());
            if !hg.bunt {
                for p in roh.to_mut().chunks_exact_mut(4) {
                    let c = crate::palette::einfaerben([p[0], p[1], p[2], 255].map(|x| x as f32 / 255.0));
                    p.iter_mut().zip(c).take(3).for_each(|(p, c)| *p = (c * 255.0 + 0.5) as u8);
                }
            }
            self.queue.write_texture(t.tex.as_image_copy(), &roh, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(breite * 4), rows_per_image: Some(hoehe) }, Extent3d { width: breite, height: hoehe, depth_or_array_layers: 1 });
            self.foto = Some((hg.id.to_string(), hg.bunt, t));
        }
        // Ein neuer Hintergrund blendet ueber: das letzte Bild des alten bleibt dafuer stehen
        let art = hg.id.bytes().fold(7u64 + hg.bunt as u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
        if a.polar.is_none() && self.rauch_bild.1 != art {
            let z = self.ziel.as_mut().unwrap();
            if self.rauch_bild.0 >= 0 {
                std::mem::swap(&mut z.rauch, &mut z.alt);
                self.wechsel = (a.zeit, self.wechsel.2, 0.0);
            }
            self.wechsel.2 = if hg.bunt { 1.0 } else { 0.0 };
            // Gerechnete Bilder sind weich genug fuer weniger Pixel, ein Foto nicht
            let (gw, gh) = if hg.foto.is_some() { (1920.0, 1200.0) } else { (1280.0, 720.0) };
            let k = (gw / w as f32).min(gh / h as f32).min(1.0);
            let (rw, rh) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
            if (z.rauch.w, z.rauch.h) != (rw, rh) {
                z.rauch = neu_tex(&self.dev, "rauch", rw, rh, 1, HDR);
            }
        }
        let neu = if a.still { 1.0 } else { (((a.zeit - self.wechsel.0) / WECHSEL) as f32).clamp(0.0, 1.0) };
        let uhr = if a.still { 0.0 } else { a.zeit as f32 };
        let punkte = w as f32 / a.ppp;
        let rauch_res = {
            let z = self.ziel.as_ref().unwrap();
            [z.rauch.w as f32, z.rauch.h as f32]
        };
        let ton = a.polar.map_or([0.0; 4], |p| [p.ton[0], p.ton[1], p.ton[2], 0.0]);
        let gw = GrundWerte {
            res: rauch_res,
            zeit: a.hg_zeit,
            deckel: a.hg_deckel,
            staerke: a.hg_staerke,
            plasma: a.plasma * hg.licht,
            licht: [a.zeiger[0] * a.ppp / w as f32, a.zeiger[1] * a.ppp / h as f32],
            licht_an: a.zeiger_an,
            punkte,
            hell: a.hell,
            farbton: a.farbton,
            faden: hg.faden,
            wechsel: neu * neu * (3.0 - 2.0 * neu),
            bunt: self.wechsel.2,
            bunt_alt: self.wechsel.1,
            ton,
        };
        self.queue.write_buffer(&self.u_grund, 0, bytemuck::bytes_of(&gw));
        // Die alten Looks und die aus looks.rs gehen hier ineinander ueber
        let mut st = Stoffe::alt(a.hell, a.farbton);
        if let Some(l) = a.polar.and_then(|p| p.look).filter(|l| l.kraft > 0.0) {
            // Farbtoene gehen auf dem kurzen Weg ineinander ueber
            for (a, b) in st.dreh.iter_mut().zip(l.farben.stoffe.dreh) {
                *a += (b - *a).round();
            }
            st = st.gemischt(&l.farben.stoffe, l.kraft);
            // Der Grund wechselt erst auf halbem Weg. Bis der helle Himmel ganz weg ist, bleibt hinter dem Glas das weiche, dunklere Bild
            st.glas_decke[3] = l.farben.stoffe.glas_decke[3] * (l.kraft * 20.0).min(1.0);
        }
        for (i, u) in self.u_form.iter().enumerate() {
            let bw = BildWerte { groesse: [w as f32, h as f32], ppp: a.ppp, zeit: uhr, zeiger: a.zeiger, zeiger_an: a.zeiger_an, phase: i as f32, roehre: a.roehre, modus: [a.hell, a.farbton, a.roehre_kraft, crate::palette::warnt_gelb(a.farbton * 360.0) as u8 as f32], relief: [a.relief[0], a.relief[1], a.relief[2], a.polar.is_some() as u8 as f32], ton, st };
            self.queue.write_buffer(u, 0, bytemuck::bytes_of(&bw));
        }
        self.queue.write_buffer(&self.u_ende, 0, bytemuck::bytes_of(&EndeWerte { schein: 0.62 * a.schein, zeit: uhr, deckkraft: a.deckkraft, frei: 0.0 }));
        for i in 0..3 {
            let b: &[u8] = bytemuck::cast_slice(a.formen[i]);
            if self.formen[i].size() < b.len() as u64 {
                self.formen[i] = self.dev.create_buffer(&BufferDescriptor {
                    label: Some("formen"),
                    size: (b.len() as u64).next_power_of_two(),
                    usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            if !b.is_empty() {
                self.queue.write_buffer(&self.formen[i], 0, b);
            }
        }

        let mut enc = self.dev.create_command_encoder(&CommandEncoderDescriptor { label: Some("bild") });
        let sd = ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: a.ppp };
        let sd_schirm = ScreenDescriptor { size_in_pixels: [sw, sh], pixels_per_point: a.ppp };
        let mut vorher = Vec::new();
        for i in 0..4 {
            let s = if i == 2 { &sd_schirm } else { &sd };
            vorher.extend(self.egui[i].update_buffers(&self.dev, &self.queue, &mut enc, a.lagen[i], s));
        }
        if let Some(p) = &a.polar {
            self.grund_polar(&mut enc, a, p);
        } else {
            self.grund_fuer = None;
        }
        let z = self.ziel.as_ref().unwrap();

        // Rauch nur 30-mal je Sekunde neu rechnen
        let takt = if a.polar.is_some() { self.rauch_bild } else { ((a.zeit * 30.0).floor() as i64, art) };
        if takt != self.rauch_bild {
            let foto = self.foto.as_ref().filter(|_| hg.foto.is_some()).map_or(&self.leer.sicht, |f| &f.2.sicht);
            self.vollbild(&mut enc, "rauch", &self.hintergruende[programm], foto, &z.rauch.sicht, false);
        }
        if a.polar.is_none() {
            self.vollbild2(&mut enc, "grund", &self.p_grund, [&z.rauch.sicht, &z.alt.sicht], &z.grund.sicht, false);
            self.vollbild(&mut enc, "weich", &self.p_klein, &z.grund.sicht, &z.weich.stufen[0], false);
            self.weich_stufen(&mut enc, &z.weich, 1);
        }

        // Schirmbild
        {
            let mut rp = beginne(&mut enc, "schirm", &self.schirm.stufen[0], false).forget_lifetime();
            self.egui[2].render(&mut rp, a.lagen[2], &sd_schirm);
        }
        for i in 1..self.schirm.stufen.len() {
            self.vollbild(&mut enc, "schirm", &self.p_klein, &self.schirm.stufen[i - 1], &self.schirm.stufen[i], false);
        }

        // Szene 1
        self.vollbild(&mut enc, "szene", &self.p_kopie, &z.grund.sicht, &z.szene.sicht, false);
        self.formen_malen(&mut enc, 0, &z.szene.sicht, &z.grund.sicht, &z.weich.sicht, a.formen[0].len());
        self.schrift_malen(&mut enc, 0, &z.szene.sicht, a.lagen[0], &sd);

        // Jede weitere Szene bricht, was darunter steht: erst Griffe, dann Suche und Menues
        for (fo, la) in [(1, 1), (2, 3)] {
            if a.formen[fo].is_empty() && a.lagen[la].is_empty() {
                continue;
            }
            enc.copy_texture_to_texture(z.szene.tex.as_image_copy(), z.kopie.tex.as_image_copy(), Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            self.vollbild(&mut enc, "weich2", &self.p_klein, &z.kopie.sicht, &z.weich2.stufen[0], false);
            for i in 1..STUFEN as usize {
                self.vollbild(&mut enc, "weich2", &self.p_klein, &z.weich2.stufen[i - 1], &z.weich2.stufen[i], false);
            }
            self.formen_malen(&mut enc, fo, &z.szene.sicht, &z.kopie.sicht, &z.weich2.sicht, a.formen[fo].len());
            self.schrift_malen(&mut enc, la, &z.szene.sicht, a.lagen[la], &sd);
        }

        // Schein aus allem, was heller als Weiss ist
        self.vollbild(&mut enc, "hell", &self.p_hell, &z.szene.sicht, &z.schein.stufen[0], false);
        for i in 1..SCHEIN_STUFEN as usize {
            self.vollbild(&mut enc, "schein", &self.p_klein, &z.schein.stufen[i - 1], &z.schein.stufen[i], false);
        }
        for i in (0..SCHEIN_STUFEN as usize - 1).rev() {
            self.vollbild(&mut enc, "schein", &self.p_gross, &z.schein.stufen[i + 1], &z.schein.stufen[i], true);
        }

        self.faellt = a.polar.and_then(|p| Some((p.zeit?, p))).map(|((j, zeit), Polar { hinter, schrift, .. })| {
            let mut kacheln = [[0.0; 4]; KACHELN];
            // Glas und Bildroehre, die beim Anordnen nur halb zu sehen ist
            let da = a.formen[0].iter().filter(|f| matches!(f.art[1] as u32, 1 | 6) && f.p[3] > 0.4).take(KACHELN);
            let zahl = da.zip(&mut kacheln).map(|(f, k)| *k = f.mitte).count();
            let flaeche = (w * h) as f32 / (a.ppp * a.ppp) / (1600.0 * 900.0);
            (ZeitWerte { groesse: [w as f32, h as f32], ppp: a.ppp, zeit, art: j as u32 as f32, hell: a.hell, hinter, zahl: zahl as f32, kacheln, schrift }, (j.zahl() * flaeche.clamp(0.4, 2.5)) as u32)
        });
        self.ende(&mut enc, nach);
        self.rauch_bild = takt;
        vorher.push(enc.finish());
        self.queue.submit(vorher);
        for r in &mut self.egui {
            for id in &a.delta.free {
                r.free_texture(id);
            }
        }
    }

    /// Letzter Schritt: die fertige Szene mit ihrem Schein, davor, was gerade faellt
    fn ende(&self, enc: &mut CommandEncoder, nach: &TextureView) {
        let Some(z) = &self.ziel else { return };
        let bg = self.dev.create_bind_group(&BindGroupDescriptor {
            label: Some("ende"),
            layout: &self.bgl_ende,
            entries: &[
                BindGroupEntry { binding: 0, resource: self.u_ende.as_entire_binding() },
                BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&z.szene.sicht) },
                BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&self.abtaster) },
                BindGroupEntry { binding: 3, resource: BindingResource::TextureView(&z.schein.stufen[0]) },
            ],
        });
        let mut rp = beginne(enc, "ende", nach, false);
        rp.set_pipeline(&self.p_ende);
        rp.set_bind_group(0, &bg, &[]);
        rp.draw(0..3, 0..1);
        if let Some((werte, zahl)) = &self.faellt {
            self.queue.write_buffer(&self.u_zeit, 0, bytemuck::bytes_of(werte));
            let bg = self.dev.create_bind_group(&BindGroupDescriptor {
                label: Some("zeit"),
                layout: &self.bgl_zeit,
                entries: &[BindGroupEntry { binding: 0, resource: self.u_zeit.as_entire_binding() }, BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&z.szene.sicht) }],
            });
            rp.set_pipeline(&self.p_zeit);
            rp.set_bind_group(0, &bg, &[]);
            rp.draw(0..4, 0..*zahl);
        }
    }
    /// Nur was faellt, ist weiter: Alles andere bleibt, wie es zuletzt gezeichnet wurde
    pub fn nur_zeit(&mut self, nach: &TextureView, zeit: f32) {
        let Some((werte, _)) = &mut self.faellt else { return };
        werte.zeit = zeit;
        let mut enc = self.dev.create_command_encoder(&CommandEncoderDescriptor { label: Some("zeit") });
        self.ende(&mut enc, nach);
        self.queue.submit([enc.finish()]);
    }
    /// Faellt gerade etwas, und passt das letzte Bild noch zu dieser Groesse?
    pub fn faellt(&self, w: u32, h: u32) -> bool {
        self.faellt.is_some() && self.ziel.as_ref().is_some_and(|z| (z.w, z.h) == (w, h))
    }

    /// Nur neue Schriftzeichen uebernehmen, wenn gerade nichts angezeigt werden kann.
    pub fn nur_schrift(&mut self, delta: &egui::TexturesDelta) {
        for r in &mut self.egui {
            for (id, teile) in &delta.set {
                for d in teile {
                    r.update_texture(&self.dev, &self.queue, *id, d);
                }
            }
            for id in &delta.free {
                r.free_texture(id);
            }
        }
    }

    fn formen_malen(&self, enc: &mut CommandEncoder, i: usize, nach: &TextureView, scharf: &TextureView, weich: &TextureView, anzahl: usize) {
        if anzahl == 0 {
            return;
        }
        let bg = self.dev.create_bind_group(&BindGroupDescriptor {
            label: Some("form"),
            layout: &self.bgl_form,
            entries: &[
                BindGroupEntry { binding: 0, resource: self.u_form[i].as_entire_binding() },
                BindGroupEntry { binding: 1, resource: BindingResource::TextureView(scharf) },
                BindGroupEntry { binding: 2, resource: BindingResource::TextureView(weich) },
                BindGroupEntry { binding: 3, resource: BindingResource::Sampler(&self.abtaster) },
                BindGroupEntry { binding: 4, resource: BindingResource::TextureView(&self.schirm.sicht) },
            ],
        });
        let mut rp = beginne(enc, "formen", nach, true);
        rp.set_pipeline(&self.p_form);
        rp.set_bind_group(0, &bg, &[]);
        rp.set_vertex_buffer(0, self.formen[i].slice(..));
        rp.draw(0..4, 0..anzahl as u32);
    }

    fn schrift_malen(&self, enc: &mut CommandEncoder, i: usize, nach: &TextureView, jobs: &[ClippedPrimitive], sd: &ScreenDescriptor) {
        if jobs.is_empty() {
            return;
        }
        let mut rp = beginne(enc, "schrift", nach, true).forget_lifetime();
        self.egui[i].render(&mut rp, jobs, sd);
    }

    /// Zeichnet in ein Bild im Speicher und liest es zurueck (RGBA).
    pub fn als_bild(&mut self, w: u32, h: u32, a: &Auftrag) -> Vec<u8> {
        let t = neu_tex(&self.dev, "bildziel", w, h, 1, self.format);
        self.zeichne(&t.sicht, w, h, a);
        let zeile = (w * 4).div_ceil(256) * 256;
        let buf = self.dev.create_buffer(&BufferDescriptor { label: Some("lesen"), size: (zeile * h) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = self.dev.create_command_encoder(&CommandEncoderDescriptor { label: Some("lesen") });
        enc.copy_texture_to_buffer(
            t.tex.as_image_copy(),
            TexelCopyBufferInfo { buffer: &buf, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(zeile), rows_per_image: None } },
            Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        buf.slice(..).map_async(MapMode::Read, |_| {});
        let _ = self.dev.poll(PollType::wait_indefinitely());
        let mut aus = Vec::with_capacity((w * h * 4) as usize);
        if let Ok(b) = buf.slice(..).get_mapped_range() {
            for y in 0..h as usize {
                let s = y * zeile as usize;
                aus.extend_from_slice(&b[s..s + w as usize * 4]);
            }
        }
        if self.format == TextureFormat::Bgra8Unorm {
            for p in aus.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
        }
        aus
    }
}

/// Beginnt einen Durchgang auf eine Flaeche; `laden` behaelt, was schon darauf ist.
fn beginne<'e>(enc: &'e mut CommandEncoder, name: &str, nach: &TextureView, laden: bool) -> RenderPass<'e> {
    enc.begin_render_pass(&RenderPassDescriptor {
        label: Some(name),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: nach,
            depth_slice: None,
            resolve_target: None,
            ops: Operations { load: if laden { LoadOp::Load } else { LoadOp::Clear(Color::TRANSPARENT) }, store: StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Punkte {
    /// Ein Dreieck ueber das ganze Bild
    Vollbild,
    /// Je `Form` ein Rechteck
    Formen,
    /// Rechtecke, die der Shader selbst ausrechnet
    Ecken,
}
fn modul(dev: &Device, n: &str, vor: &[&str]) -> ShaderModule {
    dev.create_shader_module(ShaderModuleDescriptor { label: Some(n), source: ShaderSource::Wgsl((vor.iter().map(|v| quelle(v)).collect::<String>() + &quelle(n)).into()) })
}
#[allow(clippy::too_many_arguments)]
fn bauen(dev: &Device, name: &str, m: &ShaderModule, bgl: &BindGroupLayout, fs: &str, fmt: TextureFormat, blend: Option<BlendState>, punkte: Punkte) -> RenderPipeline {
    let lay = dev.create_pipeline_layout(&PipelineLayoutDescriptor { label: Some(name), bind_group_layouts: &[Some(bgl)], immediate_size: 0 });
    let attrs = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];
    let puffer = [Some(VertexBufferLayout { array_stride: std::mem::size_of::<Form>() as u64, step_mode: VertexStepMode::Instance, attributes: &attrs })];
    dev.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(name),
        layout: Some(&lay),
        vertex: VertexState { module: m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: if punkte == Punkte::Formen { &puffer } else { &[] } },
        primitive: PrimitiveState { topology: if punkte == Punkte::Vollbild { PrimitiveTopology::TriangleList } else { PrimitiveTopology::TriangleStrip }, ..Default::default() },
        depth_stencil: None,
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            module: m,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState { format: fmt, blend, write_mask: ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn verlorene_karte_wird_bemerkt() {
        // Der Baurechner hat vielleicht keine
        let Ok((g, _)) = super::Grafik::neu(None) else { return };
        assert!(g.weg.get().is_none());
        g.dev.destroy();
        let _ = g.dev.poll(wgpu::PollType::wait_indefinitely());
        assert!(g.weg.get().is_some());
    }
    #[test]
    fn ausfall_mitten_im_bild_wird_aufgefangen() {
        let Ok((mut g, _)) = super::Grafik::neu(None) else { return };
        g.dev.on_uncaptured_error(std::sync::Arc::new(|_| {}));
        g.dev.destroy();
        let mesh = egui::Mesh { indices: vec![0, 1, 2], vertices: vec![egui::epaint::Vertex::default(); 3], ..Default::default() };
        let lage = [egui::ClippedPrimitive { clip_rect: egui::Rect::EVERYTHING, primitive: egui::epaint::Primitive::Mesh(mesh) }];
        let mut enc = g.dev.create_command_encoder(&Default::default());
        let sd = super::ScreenDescriptor { size_in_pixels: [8, 8], pixels_per_point: 1.0 };
        assert!(super::geschuetzt(|| g.egui[0].update_buffers(&g.dev, &g.queue, &mut enc, &lage, &sd)).is_err());
        assert!(!super::GESCHUETZT.get());
    }
}
