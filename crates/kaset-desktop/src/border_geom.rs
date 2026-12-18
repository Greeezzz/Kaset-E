//! Geometri murni (tanpa GPUI) untuk melukis Profile Border: transformasi grup,
//! titik busur, dan potongan dash. Dipisah dari `border_draw.rs` supaya bisa
//! diuji tanpa jendela.

use crate::border_spec::Pose;

/// Transformasi satu grup: skala di sekitar pivot, putar di sekitar pivot, lalu geser.
#[derive(Clone, Copy, Debug)]
pub struct Xf {
    px: f32,
    py: f32,
    sin: f32,
    cos: f32,
    scale: f32,
    dx: f32,
    dy: f32,
    deg: f32,
}

impl Xf {
    pub fn dari(px: f32, py: f32, pose: &Pose) -> Self {
        let rad = pose.angle.to_radians();
        Self {
            px,
            py,
            sin: rad.sin(),
            cos: rad.cos(),
            scale: pose.scale,
            dx: pose.dx,
            dy: pose.dy,
            deg: pose.angle,
        }
    }

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        let vx = (x - self.px) * self.scale;
        let vy = (y - self.py) * self.scale;
        (
            self.px + vx * self.cos - vy * self.sin + self.dx,
            self.py + vx * self.sin + vy * self.cos + self.dy,
        )
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn deg(&self) -> f32 {
        self.deg
    }
}

/// Titik di sepanjang busur (sudut SVG: 0° = jam 3, naik searah jarum jam).
pub fn titik_busur(cx: f32, cy: f32, r: f32, mulai_deg: f32, sapu_deg: f32) -> Vec<(f32, f32)> {
    let langkah = (sapu_deg.abs() / 4.0).ceil().max(2.0) as usize;
    (0..=langkah)
        .map(|i| {
            let a = (mulai_deg + sapu_deg * i as f32 / langkah as f32).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

/// Potongan dash sepanjang busur berjari-jari `r` (satuan desain). Hasil:
/// pasangan (sudut awal relatif, sapuan) dalam derajat. Dibatasi 400 potongan.
pub fn potongan_dash(r: f32, sapu_deg: f32, on: f32, off: f32) -> Vec<(f32, f32)> {
    if r <= 0.0 || on <= 0.0 {
        return Vec::new();
    }
    let deg_per_unit = 360.0 / (std::f32::consts::TAU * r);
    let total = sapu_deg.abs() / deg_per_unit;
    let mut out = Vec::new();
    let mut s = 0.0_f32;
    while s < total && out.len() < 400 {
        let akhir = (s + on).min(total);
        // serpihan < 0.3 satuan (di bawah satu piksel) dibuang
        if akhir - s >= 0.3 {
            out.push((s * deg_per_unit, (akhir - s) * deg_per_unit));
        }
        s += on + off.max(0.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(angle: f32, scale: f32, dx: f32, dy: f32) -> Pose {
        Pose {
            angle,
            scale,
            dx,
            dy,
            alpha: 1.0,
        }
    }

    #[test]
    fn transformasi_identitas_tidak_menggeser() {
        let xf = Xf::dari(60.0, 60.0, &pose(0.0, 1.0, 0.0, 0.0));
        let (x, y) = xf.apply(98.9, 21.1);
        assert!((x - 98.9).abs() < 1e-4 && (y - 21.1).abs() < 1e-4);
    }

    #[test]
    fn putar_90_derajat_di_pusat() {
        let xf = Xf::dari(60.0, 60.0, &pose(90.0, 1.0, 0.0, 0.0));
        let (x, y) = xf.apply(110.0, 60.0);
        assert!((x - 60.0).abs() < 1e-3 && (y - 110.0).abs() < 1e-3);
    }

    #[test]
    fn skala_dan_geser_di_sekitar_pivot() {
        let xf = Xf::dari(10.0, 10.0, &pose(0.0, 2.0, 3.0, -1.0));
        let (x, y) = xf.apply(12.0, 10.0);
        assert!((x - 17.0).abs() < 1e-4 && (y - 9.0).abs() < 1e-4);
    }

    #[test]
    fn busur_mulai_dan_berakhir_tepat() {
        let p = titik_busur(60.0, 60.0, 50.0, 0.0, 90.0);
        let a = p.first().unwrap();
        let b = p.last().unwrap();
        assert!((a.0 - 110.0).abs() < 1e-3 && (a.1 - 60.0).abs() < 1e-3);
        assert!((b.0 - 60.0).abs() < 1e-3 && (b.1 - 110.0).abs() < 1e-3);
        assert!(p.len() >= 3);
    }

    #[test]
    fn dash_cincin_penuh_sesuai_keliling() {
        // r=46, dash 1 / jeda 3.2 -> ~68 potongan di keliling 289
        let d = potongan_dash(46.0, 360.0, 1.0, 3.2);
        assert!((66..=70).contains(&d.len()), "{}", d.len());
        // fall: 4 busur 74 / jeda 6.1 di r=51 (keliling 320.4)
        let f = potongan_dash(51.0, 360.0, 74.0, 6.1);
        assert_eq!(f.len(), 4);
        assert!((f[0].1 - 83.1).abs() < 0.2);
        assert!(potongan_dash(10.0, 360.0, 0.0, 1.0).is_empty());
    }
}
