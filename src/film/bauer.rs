//! Setzt ein Bild zusammen, alles auf der Grafikkarte: verdecken, zuschneiden, Hochformat.

use super::{Plan, DECKEN_MAX};
use crate::aufnahme::bild::Karte;
use crate::aufnahme::{Erg, Wo};
use windows::core::{s, PCSTR};
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCompile, D3DCOMPILE_OPTIMIZATION_LEVEL3};
use windows::Win32::Graphics::Direct3D::{ID3DBlob, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;

/// Eine Flaeche auf der Karte, in die gemalt und aus der gelesen wird
pub struct Flaeche {
    pub t: ID3D11Texture2D,
    ziel: ID3D11RenderTargetView,
    lesen: ID3D11ShaderResourceView,
    pub groesse: (u32, u32),
}
impl Flaeche {
    pub fn neu(dev: &ID3D11Device, g: (u32, u32), stufen: bool) -> Erg<Self> {
        unsafe {
            let d = D3D11_TEXTURE2D_DESC {
                Width: g.0,
                Height: g.1,
                MipLevels: if stufen { 0 } else { 1 },
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                CPUAccessFlags: 0,
                MiscFlags: if stufen { D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32 } else { 0 },
            };
            let (mut t, mut z, mut l) = (None, None, None);
            dev.CreateTexture2D(&d, None, Some(&mut t)).wo("Bildfläche")?;
            let t = t.ok_or("Bildfläche")?;
            dev.CreateRenderTargetView(&t, None, Some(&mut z)).wo("Bildfläche")?;
            dev.CreateShaderResourceView(&t, None, Some(&mut l)).wo("Bildfläche")?;
            Ok(Self { t, ziel: z.ok_or("Bildfläche")?, lesen: l.ok_or("Bildfläche")?, groesse: g })
        }
    }
    /// Passt sie nicht mehr, entsteht sie neu
    pub fn passend<'a>(f: &'a mut Option<Self>, dev: &ID3D11Device, g: (u32, u32), stufen: bool) -> Erg<&'a Self> {
        if f.as_ref().is_none_or(|f| f.groesse != g) {
            *f = Some(Self::neu(dev, g, stufen)?);
        }
        f.as_ref().ok_or("Bildfläche".into())
    }
}

#[repr(C)]
#[derive(Default)]
struct Werte {
    blick: [f32; 4],
    art: [f32; 4],
    zahl: [f32; 4],
    decke: [[f32; 4]; DECKEN_MAX],
}
pub struct Bauer {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    ecken: ID3D11VertexShader,
    verdecken: ID3D11PixelShader,
    formen: ID3D11PixelShader,
    weich: ID3D11SamplerState,
    werte: ID3D11Buffer,
    rein: Option<Flaeche>,
    ziel: Option<Flaeche>,
    zurueck: Option<(ID3D11Texture2D, (u32, u32))>,
}
fn uebersetzen(einstieg: PCSTR, art: PCSTR) -> Erg<Vec<u8>> {
    let q = include_str!("bauer.hlsl");
    let (mut b, mut f): (Option<ID3DBlob>, Option<ID3DBlob>) = (None, None);
    let text = |b: &ID3DBlob| unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec() };
    unsafe {
        let r = D3DCompile(q.as_ptr() as _, q.len(), s!("bauer"), None, None, einstieg, art, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut b, Some(&mut f));
        if let Err(e) = r {
            return Err(f.map_or(e.message(), |f| String::from_utf8_lossy(&text(&f)).into_owned()));
        }
        Ok(text(&b.ok_or("Shader")?))
    }
}
impl Bauer {
    pub fn neu(k: &Karte) -> Erg<Self> {
        unsafe {
            let (mut ecken, mut verdecken, mut formen, mut weich, mut werte) = (None, None, None, None, None);
            let d = &k.dev;
            d.CreateVertexShader(&uebersetzen(s!("ecken"), s!("vs_5_0"))?, None, Some(&mut ecken)).wo("Shader")?;
            d.CreatePixelShader(&uebersetzen(s!("verdecken"), s!("ps_5_0"))?, None, Some(&mut verdecken)).wo("Shader")?;
            d.CreatePixelShader(&uebersetzen(s!("formen"), s!("ps_5_0"))?, None, Some(&mut formen)).wo("Shader")?;
            let rand = D3D11_TEXTURE_ADDRESS_CLAMP;
            d.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: rand, AddressV: rand, AddressW: rand, MaxLOD: f32::MAX, ComparisonFunc: D3D11_COMPARISON_NEVER, ..Default::default() }, Some(&mut weich)).wo("Shader")?;
            let b = D3D11_BUFFER_DESC { ByteWidth: size_of::<Werte>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            d.CreateBuffer(&b, None, Some(&mut werte)).wo("Shader")?;
            let was = "Shader";
            Ok(Self { dev: k.dev.clone(), ctx: k.ctx.clone(), ecken: ecken.ok_or(was)?, verdecken: verdecken.ok_or(was)?, formen: formen.ok_or(was)?, weich: weich.ok_or(was)?, werte: werte.ok_or(was)?, rein: None, ziel: None, zurueck: None })
        }
    }
    fn malen(&self, ps: &ID3D11PixelShader, von: &ID3D11ShaderResourceView, nach: &Flaeche) {
        unsafe {
            let c = &self.ctx;
            let v = D3D11_VIEWPORT { Width: nach.groesse.0 as f32, Height: nach.groesse.1 as f32, MaxDepth: 1.0, ..Default::default() };
            c.PSSetShaderResources(0, Some(&[None]));
            c.OMSetRenderTargets(Some(&[Some(nach.ziel.clone())]), None);
            c.RSSetViewports(Some(&[v]));
            c.IASetInputLayout(None);
            c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&self.ecken, None);
            c.PSSetShader(ps, None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.werte.clone())]));
            c.PSSetSamplers(0, Some(&[Some(self.weich.clone())]));
            c.PSSetShaderResources(0, Some(&[Some(von.clone())]));
            c.Draw(3, 0);
            c.PSSetShaderResources(0, Some(&[None]));
            c.OMSetRenderTargets(None, None);
        }
    }
    /// `zeit`: Stelle im Clip in Sekunden, danach richtet sich, was verdeckt ist
    pub fn bauen(&mut self, von: &Flaeche, plan: &Plan, zeit: f64, ziel: (u32, u32)) -> Erg<&ID3D11Texture2D> {
        let g = von.groesse;
        let (qb, qh, zb, zh) = (g.0 as f32, g.1 as f32, ziel.0 as f32, ziel.1 as f32);
        // Der unscharfe Grund fuellt das Bild ganz aus
        let k = (qb / qh) / (zb / zh);
        let mut w = Werte { blick: plan.blick(g), art: [(1.0 / k).min(1.0), k.min(1.0), (qb.max(qh) / 60.0).log2().max(0.0), qb / qh], ..Default::default() };
        // Ein Bild zu frueh oder zu spaet verdeckt schadet nicht, ein offenes schon
        let da = plan.decken.iter().filter(|d| zeit >= d.von - 0.05 && zeit <= d.bis + 0.05).take(DECKEN_MAX);
        for (i, d) in da.enumerate() {
            w.decke[i] = d.r;
            w.zahl[0] += 1.0;
        }
        unsafe { self.ctx.UpdateSubresource(&self.werte, 0, None, &w as *const _ as *const _, 0, 0) };
        let mut rein = self.rein.take();
        Flaeche::passend(&mut rein, &self.dev, g, true)?;
        self.rein = rein;
        let mut z = self.ziel.take();
        Flaeche::passend(&mut z, &self.dev, ziel, false)?;
        self.ziel = z;
        let (Some(rein), Some(z)) = (&self.rein, &self.ziel) else { return Err("Bildfläche".into()) };
        self.malen(&self.verdecken, &von.lesen, rein);
        unsafe { self.ctx.GenerateMips(&rein.lesen) };
        self.malen(&self.formen, &rein.lesen, z);
        Ok(&z.t)
    }
    /// Das zuletzt gebaute Bild in den Arbeitsspeicher, als RGBA
    pub fn holen(&mut self) -> Erg<Vec<u8>> {
        let z = self.ziel.as_ref().ok_or("Noch kein Bild")?;
        let g = z.groesse;
        unsafe {
            if self.zurueck.as_ref().is_none_or(|r| r.1 != g) {
                let mut d = D3D11_TEXTURE2D_DESC::default();
                z.t.GetDesc(&mut d);
                (d.Usage, d.BindFlags, d.CPUAccessFlags, d.MiscFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0);
                let mut t = None;
                self.dev.CreateTexture2D(&d, None, Some(&mut t)).wo("Bild lesen")?;
                self.zurueck = Some((t.ok_or("Bild lesen")?, g));
            }
            let Some((t, _)) = &self.zurueck else { return Err("Bild lesen".into()) };
            self.ctx.CopyResource(t, &z.t);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(t, 0, D3D11_MAP_READ, 0, Some(&mut m)).wo("Bild lesen")?;
            let (b, h) = (g.0 as usize * 4, g.1 as usize);
            let mut v = vec![0u8; b * h];
            for (y, zeile) in v.chunks_exact_mut(b).enumerate() {
                let q = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), b);
                for (n, a) in zeile.chunks_exact_mut(4).zip(q.chunks_exact(4)) {
                    n.copy_from_slice(&[a[2], a[1], a[0], 255]);
                }
            }
            self.ctx.Unmap(t, 0);
            Ok(v)
        }
    }
}
