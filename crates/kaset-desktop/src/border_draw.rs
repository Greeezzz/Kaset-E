//! Pelukis Profile Border di GPUI. Membaca [`crate::border_spec`] (satu sumber
//! dengan Android) dan melukisnya langsung ke `canvas`, tanpa gambar/aset.
//!
//! Hemat: cincin penuh dan titik = quad bersudut bulat (batched GPU), potongan
//! dash satu cincin digabung jadi satu path, dan elemen di bawah ~0,6px dilewati.

use gpui::{
    canvas, point, px, quad, rgb, size, transparent_black, BorderStyle, Bounds, Hsla, IntoElement,
    PathBuilder, Pixels, Point, Styled, Window,
};

use crate::border_geom::{potongan_dash, titik_busur, Xf};
use crate::border_spec::{pose, tint_locked, BorderSpec, Op, PADLOCK};

/// Sisi kanvas (satuan desain) = 120 + margin 10 di tiap sisi untuk dekorasi
/// yang keluar dari lingkaran avatar.
pub const SISI_KANVAS: f32 = 140.0;
pub const MARGIN: f32 = 10.0;

/// Kanvas border yang mengisi induknya (induk berukuran `SISI_KANVAS` unit).
/// `t` detik jam animasi; `animated == false` memberi pose diam (reduced motion).
pub fn border_canvas(
    spec: &'static BorderSpec,
    t: f32,
    animated: bool,
    locked: bool,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |batas, _, window, _cx| {
            let k = f32::from(batas.size.width).min(f32::from(batas.size.height)) / SISI_KANVAS;
            let ox = f32::from(batas.origin.x) + MARGIN * k;
            let oy = f32::from(batas.origin.y) + MARGIN * k;
            lukis_spek(window, ox, oy, k, spec, t, animated, locked);
            if locked {
                lukis_spek(window, ox, oy, k, &PADLOCK, t, false, false);
            }
        },
    )
    .size_full()
}

fn warna(hex: u32, alpha: f32) -> Hsla {
    let mut c: Hsla = rgb(hex).into();
    c.a *= alpha.clamp(0.0, 1.0);
    c
}

struct Kuas {
    ox: f32,
    oy: f32,
    k: f32,
}

impl Kuas {
    fn p(&self, x: f32, y: f32) -> Point<Pixels> {
        point(px(self.ox + x * self.k), px(self.oy + y * self.k))
    }
}

/// Lukis satu spek. `(ox, oy)` = sudut kiri-atas ruang 120×120, `k` = piksel per unit.
#[allow(clippy::too_many_arguments)]
pub fn lukis_spek(
    window: &mut Window,
    ox: f32,
    oy: f32,
    k: f32,
    spec: &BorderSpec,
    t: f32,
    animated: bool,
    locked: bool,
) {
    let kuas = Kuas { ox, oy, k };
    let tint = |c: u32| if locked { tint_locked(c) } else { c };
    for g in spec.groups {
        let po = pose(&g.motion, t, animated);
        if po.alpha <= 0.01 {
            continue;
        }
        let xf = Xf::dari(g.motion.px, g.motion.py, &po);
        let sc = xf.scale();
        for op in g.ops {
            match *op {
                Op::Ring {
                    r,
                    w,
                    color,
                    alpha,
                    start,
                    sweep,
                    dash_on,
                    dash_off,
                } => {
                    let (cx, cy) = xf.apply(60.0, 60.0);
                    ring(
                        window,
                        &kuas,
                        (cx, cy),
                        r * sc,
                        w * sc,
                        warna(tint(color), alpha * po.alpha),
                        start + xf.deg(),
                        sweep,
                        dash_on * sc,
                        dash_off * sc,
                    );
                }
                Op::Poly {
                    pts,
                    fill,
                    fill_a,
                    stroke,
                    stroke_w,
                    stroke_a,
                    closed,
                } => {
                    let titik: Vec<Point<Pixels>> = pts
                        .iter()
                        .map(|&(x, y)| {
                            let (x, y) = xf.apply(x, y);
                            kuas.p(x, y)
                        })
                        .collect();
                    if fill_a > 0.0 && closed {
                        let mut pb = PathBuilder::fill();
                        pb.add_polygon(&titik, true);
                        if let Ok(j) = pb.build() {
                            window.paint_path(j, warna(tint(fill), fill_a * po.alpha));
                        }
                    }
                    if stroke_w > 0.0 {
                        let mut pb = PathBuilder::stroke(px((stroke_w * sc * k).max(0.5)));
                        pb.add_polygon(&titik, closed);
                        if let Ok(j) = pb.build() {
                            window.paint_path(j, warna(tint(stroke), stroke_a * po.alpha));
                        }
                    }
                }
                Op::Dot {
                    x,
                    y,
                    r,
                    color,
                    alpha,
                    stroke,
                    stroke_w,
                    stroke_a,
                } => {
                    let (x, y) = xf.apply(x, y);
                    let rr = r * sc;
                    let isi = if alpha > 0.0 {
                        warna(tint(color), alpha * po.alpha)
                    } else {
                        transparent_black()
                    };
                    let tepi = if stroke_w > 0.0 {
                        warna(tint(stroke), stroke_a * po.alpha)
                    } else {
                        transparent_black()
                    };
                    bulat(window, &kuas, x, y, rr, isi, stroke_w * sc, tepi);
                }
                Op::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    w,
                    color,
                    alpha,
                } => {
                    let (ax, ay) = xf.apply(x1, y1);
                    let (bx, by) = xf.apply(x2, y2);
                    let mut pb = PathBuilder::stroke(px((w * sc * k).max(0.5)));
                    pb.move_to(kuas.p(ax, ay));
                    pb.line_to(kuas.p(bx, by));
                    if let Ok(j) = pb.build() {
                        window.paint_path(j, warna(tint(color), alpha * po.alpha));
                    }
                }
            }
        }
    }
}

/// Lingkaran isi dengan tepi sebesar `tebal` yang berpusat di garis tepi
/// (seperti `stroke` SVG): quad dengan jari-jari luar `r + tebal/2`.
#[allow(clippy::too_many_arguments)]
fn bulat(
    window: &mut Window,
    kuas: &Kuas,
    x: f32,
    y: f32,
    r: f32,
    isi: Hsla,
    tebal: f32,
    tepi: Hsla,
) {
    let luar = (r + tebal / 2.0) * kuas.k;
    if luar < 0.3 {
        return;
    }
    let pusat = kuas.p(x, y);
    let batas = Bounds::new(
        point(pusat.x - px(luar), pusat.y - px(luar)),
        size(px(luar * 2.0), px(luar * 2.0)),
    );
    window.paint_quad(quad(
        batas,
        px(luar),
        isi,
        px(tebal * kuas.k),
        tepi,
        BorderStyle::default(),
    ));
}

/// Cincin: penuh tanpa dash → quad; selain itu → path (dash digabung satu path).
#[allow(clippy::too_many_arguments)]
fn ring(
    window: &mut Window,
    kuas: &Kuas,
    pusat: (f32, f32),
    r: f32,
    w: f32,
    warna: Hsla,
    mulai: f32,
    sapu: f32,
    dash_on: f32,
    dash_off: f32,
) {
    if warna.a <= 0.004 {
        return;
    }
    let (cx, cy) = pusat;
    if dash_on <= 0.0 && sapu >= 359.9 {
        bulat(window, kuas, cx, cy, r, transparent_black(), w, warna);
        return;
    }
    if dash_on <= 0.0 {
        garis_busur(window, kuas, &[(mulai, sapu)], cx, cy, r, w, warna);
        return;
    }
    let potong = potongan_dash(r, sapu, dash_on, dash_off);
    // dash sekecil titik (≤1,5 unit di kedua sumbu) → quad bulat, jauh lebih murah dari path
    if dash_on <= 1.5 && w <= 1.5 {
        let diameter = dash_on.max(w);
        for (rel, sw) in potong {
            let a = (mulai + rel + sw / 2.0).to_radians();
            bulat(
                window,
                kuas,
                cx + r * a.cos(),
                cy + r * a.sin(),
                diameter / 2.0,
                warna,
                0.0,
                transparent_black(),
            );
        }
        return;
    }
    let busur: Vec<(f32, f32)> = potong
        .into_iter()
        .map(|(rel, sw)| (mulai + rel, sw))
        .collect();
    garis_busur(window, kuas, &busur, cx, cy, r, w, warna);
}

/// Beberapa busur dalam satu path stroke (ujung rata, seperti `stroke-linecap: butt`).
#[allow(clippy::too_many_arguments)]
fn garis_busur(
    window: &mut Window,
    kuas: &Kuas,
    busur: &[(f32, f32)],
    cx: f32,
    cy: f32,
    r: f32,
    w: f32,
    warna: Hsla,
) {
    if (w * kuas.k) < 0.3 || busur.is_empty() {
        return;
    }
    let mut pb = PathBuilder::stroke(px(w * kuas.k));
    for &(mulai, sapu) in busur {
        let titik = titik_busur(cx, cy, r, mulai, sapu);
        let mut awal = true;
        for (x, y) in titik {
            if awal {
                pb.move_to(kuas.p(x, y));
                awal = false;
            } else {
                pb.line_to(kuas.p(x, y));
            }
        }
    }
    if let Ok(j) = pb.build() {
        window.paint_path(j, warna);
    }
}
