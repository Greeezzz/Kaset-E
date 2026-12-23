//! Bodi kaset C-60 bergaya Endfield dengan dukungan label full-bleed cover.
//!
//! Geometri ditulis dalam fraksi lebar (w) / tinggi (h) bodi dengan angka yang
//! sama persis dengan `CassetteDeck.kt` (Android), jadi kedua dek tampak satu
//! keluarga dan bodinya bisa diskalakan ke ukuran jendela berapa pun.
//!
//! Mode `LABEL: COVER` (default): artwork album lagu aktif dicetak full-bleed
//! di permukaan stiker label (`gpui::ObjectFit::Cover`) dengan scrim gelap
//! terukur supaya teks putih selalu tajam meski cover terang/putih. Bila cover
//! belum tersedia, otomatis jatuh ke gaya `LABEL: PITA` klasik.
//!
//! Animasi: sudut reel disimpan di [`MotorReel`] dan hanya dimajukan oleh tick
//! animasi selama dek terlihat; begitu reel diam, tidak ada repaint tambahan.

use std::path::PathBuf;

use gpui::{
    canvas, div, font, img, linear_color_stop, linear_gradient, point, prelude::*, px, quad,
    relative, rgb, rgba, size, transparent_black, App, Background, BorderStyle, Bounds, FontWeight,
    Hsla, IntoElement, ObjectFit, PathBuilder, Pixels, Point, SharedString, TextRun, Window,
};

use crate::theme;

const RASIO_KASET: f32 = 1.58;
/// Lebar acuan (dp Android) untuk ukuran huruf.
const LEBAR_ACUAN: f32 = 360.0;
/// Batas lebar bodi; lebih dari ini kaset terasa seperti poster.
const LEBAR_MAKS: f32 = 760.0;
const REEL_KIRI: f32 = 0.29;
const REEL_KANAN: f32 = 0.71;
const REEL_Y: f32 = 0.515;
const PITA_MIN: f32 = 0.052;
const PITA_MAKS: f32 = 0.090;
const PUTARAN_DERAJAT_DTK: f32 = 120.0;

/// Motor reel: kecepatan mengejar target, jadi mulai/berhenti terasa mekanis.
#[derive(Debug, Default, Clone, Copy)]
pub struct MotorReel {
    pub sudut: f32,
    laju: f32,
}

impl MotorReel {
    pub fn maju(&mut self, memutar: bool, dt: f32) {
        let target = if memutar { PUTARAN_DERAJAT_DTK } else { 0.0 };
        self.laju += (target - self.laju) * (dt * 6.0).min(1.0);
        if !memutar && self.laju < 3.0 {
            self.laju = 0.0;
        }
        self.sudut = (self.sudut + self.laju * dt) % 360.0;
    }

    /// Dek tidak terlihat: hentikan seketika supaya tidak menahan tick.
    pub fn rem(&mut self) {
        self.laju = 0.0;
    }

    pub fn bergerak(&self) -> bool {
        self.laju > 0.0
    }
}

/// Parse nilai pengaturan `kaset.label_cover`: hanya `"0"` yang berarti PITA.
pub fn parse_label_cover_setting(val: Option<&str>) -> bool {
    !matches!(val.map(str::trim), Some("0"))
}

/// Mode efektif: full-bleed cover hanya aktif bila preferensi ON **dan** cover ada.
pub fn efektif_pakai_cover(pref_cover: bool, ada_cover: bool) -> bool {
    pref_cover && ada_cover
}

/// Jari-jari gulungan (fraksi lebar) sebanding luas pita, seperti kaset asli.
fn jari_pita(isi: f32) -> f32 {
    (PITA_MIN * PITA_MIN + (PITA_MAKS * PITA_MAKS - PITA_MIN * PITA_MIN) * isi.clamp(0.0, 1.0))
        .sqrt()
}

/// Semua yang tercetak / bergerak di kaset.
pub struct DataDek {
    pub judul: SharedString,
    pub artis: SharedString,
    pub kode: SharedString,
    pub sisi: &'static str,
    /// Posisi di antrean, mis. `T03/12`.
    pub nomor: SharedString,
    pub durasi: SharedString,
    /// Chip status Audio Engine yang sedang menyala.
    pub indikator: Vec<SharedString>,
    pub progres: f32,
    /// Sudut reel dalam derajat.
    pub sudut: f32,
    /// Path file cover lokal untuk stiker full-bleed (bila ada).
    pub cover_path: Option<PathBuf>,
    /// Preferensi pengguna: `true` = `LABEL: COVER`, `false` = `LABEL: PITA`.
    pub pakai_cover: bool,
}

/// Warna kaset; bodi matte mengikuti tema, jendela pita selalu gelap.
/// Nilainya identik dengan token `KasetDek*` di `Theme.kt`.
struct Warna {
    shell_atas: Hsla,
    shell_bawah: Hsla,
    shell_garis: Hsla,
    shell_tinta: Hsla,
    label: Hsla,
    label_tinta: Hsla,
    label_redup: Hsla,
    label_garis: Hsla,
    pita_judul: Hsla,
    pita_judul_tinta: Hsla,
    jendela: Hsla,
    jendela_tinta: Hsla,
    penanda: Hsla,
    spool: Hsla,
    pita: Hsla,
    pita_tepi: Hsla,
    sekrup: Hsla,
    alur: Hsla,
}

fn warna() -> Warna {
    let gelap = theme::mode() == theme::Mode::Dark;
    let c = |d: u32, l: u32| -> Hsla { rgb(if gelap { d } else { l }).into() };
    let s = |v: u32| -> Hsla { rgb(v).into() };
    Warna {
        shell_atas: c(0x2A2D33, 0xE0DDD1),
        shell_bawah: c(0x1C1E23, 0xCECBBE),
        shell_garis: c(0x454A55, 0x8F8C7F),
        shell_tinta: c(0x9AA0AB, 0x45474E),
        label: c(0xE9E6DA, 0xFBFAF5),
        label_tinta: s(0x15161A),
        label_redup: s(0x4E5058),
        label_garis: rgba(0x15161A33).into(),
        pita_judul: c(0xF2C900, 0x6B5300),
        pita_judul_tinta: c(0x111214, 0xFFFFFF),
        jendela: s(0x0B0C0E),
        jendela_tinta: s(0xB9BCC4),
        penanda: s(0xF2C900),
        spool: s(0xDCD9CE),
        pita: s(0x3A2B1F),
        pita_tepi: s(0x6A503A),
        sekrup: c(0x6A707B, 0x807D71),
        alur: s(0x15161A),
    }
}

/// Tinggi jendela yang dipakai selain bodi kaset: header, judul halaman, LCD,
/// seek, player bar, toggle label, dan jaraknya.
const TINGGI_LAIN: f32 = 345.0;

/// Perkiraan lebar bodi untuk tinggi jendela tertentu, supaya LCD & seek di
/// bawahnya tidak lebih lebar daripada kasetnya.
pub fn lebar_muat(tinggi_jendela: f32) -> f32 {
    ((tinggi_jendela - TINGGI_LAIN) * RASIO_KASET).clamp(280.0, LEBAR_MAKS)
}

/// Lebar bodi terjepit ke tinggi dan lebar ruang agar tidak overflow.
pub fn lebar_muat_dalam(lebar_ruang: f32, tinggi_jendela: f32) -> f32 {
    let by_h = lebar_muat(tinggi_jendela);
    lebar_ruang.max(240.0).min(by_h).clamp(240.0, LEBAR_MAKS)
}

/// Kaset 3-lapis (shell canvas → artwork full-bleed + scrim → jendela/reel/teks canvas).
pub fn kaset(data: DataDek, lebar_bodi: f32) -> impl IntoElement {
    let w = lebar_bodi.clamp(240.0, LEBAR_MAKS);
    let h = w / RASIO_KASET;
    let tampil_cover = efektif_pakai_cover(data.pakai_cover, data.cover_path.is_some());
    let cover_path = if tampil_cover {
        data.cover_path.clone()
    } else {
        None
    };

    let data_layer3 = DataDek {
        judul: data.judul,
        artis: data.artis,
        kode: data.kode,
        sisi: data.sisi,
        nomor: data.nomor,
        durasi: data.durasi,
        indikator: data.indikator,
        progres: data.progres,
        sudut: data.sudut,
        cover_path: None,
        pakai_cover: tampil_cover,
    };

    let mut frame = div().relative().flex_none().w(px(w)).h(px(h)).child(
        canvas(
            |_, _, _| (),
            move |batas, _, window, _cx| {
                let b = Bidang::muat(batas);
                let k = warna();
                lukis_badan_bawah(b, &k, tampil_cover, window);
            },
        )
        .size_full(),
    );

    if let Some(path) = cover_path {
        // Layer 2: cover full-bleed tepat di permukaan stiker label + scrim gelap keterbacaan.
        frame = frame.child(
            div()
                .absolute()
                .left(relative(0.072))
                .top(relative(0.070))
                .w(relative(0.856))
                .h(relative(0.685))
                .overflow_hidden()
                .child(img(path).w_full().h_full().object_fit(ObjectFit::Cover))
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .bg(linear_gradient(
                            180.0,
                            linear_color_stop(rgba(0x0B0C0ED6), 0.0),
                            linear_color_stop(rgba(0x0B0C0EC4), 1.0),
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(relative(0.46))
                        .bg(linear_gradient(
                            180.0,
                            linear_color_stop(rgba(0x0B0C0EE6), 0.0),
                            linear_color_stop(rgba(0x0B0C0E22), 1.0),
                        )),
                ),
        );
    }

    frame.child(
        div().absolute().top_0().left_0().size_full().child(
            canvas(
                |_, _, _| (),
                move |batas, _, window, cx| {
                    let b = Bidang::muat(batas);
                    let k = warna();
                    lukis_atas(b, &k, &data_layer3, tampil_cover, window, cx);
                },
            )
            .size_full(),
        ),
    )
}

/// Bidang bodi kaset: konversi fraksi → piksel.
#[derive(Clone, Copy)]
struct Bidang {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Bidang {
    fn muat(batas: Bounds<Pixels>) -> Self {
        let lebar = f32::from(batas.size.width);
        let tinggi = f32::from(batas.size.height);
        let w = lebar.min(tinggi * RASIO_KASET).clamp(1.0, LEBAR_MAKS);
        let h = w / RASIO_KASET;
        Self {
            x: f32::from(batas.origin.x) + (lebar - w) / 2.0,
            y: f32::from(batas.origin.y) + (tinggi - h) / 2.0,
            w,
            h,
        }
    }

    fn titik(&self, fx: f32, fy: f32) -> Point<Pixels> {
        point(px(self.x + self.w * fx), px(self.y + self.h * fy))
    }

    fn kotak(&self, fx: f32, fy: f32, fw: f32, fh: f32) -> Bounds<Pixels> {
        Bounds::new(self.titik(fx, fy), size(px(self.w * fw), px(self.h * fh)))
    }

    fn huruf(&self, dasar: f32, maks: f32) -> f32 {
        (dasar * self.w / LEBAR_ACUAN).clamp(11.0, maks)
    }
}

fn isi_poligon(window: &mut Window, titik: &[Point<Pixels>], latar: impl Into<Background>) {
    let mut p = PathBuilder::fill();
    p.add_polygon(titik, true);
    if let Ok(jalur) = p.build() {
        window.paint_path(jalur, latar);
    }
}

fn garis_poligon(window: &mut Window, titik: &[Point<Pixels>], tebal: f32, warna: Hsla) {
    let mut p = PathBuilder::stroke(px(tebal));
    p.add_polygon(titik, true);
    if let Ok(jalur) = p.build() {
        window.paint_path(jalur, warna);
    }
}

fn garis(window: &mut Window, a: Point<Pixels>, b: Point<Pixels>, tebal: f32, warna: Hsla) {
    let mut p = PathBuilder::stroke(px(tebal));
    p.move_to(a);
    p.line_to(b);
    if let Ok(jalur) = p.build() {
        window.paint_path(jalur, warna);
    }
}

fn persegi(window: &mut Window, batas: Bounds<Pixels>, warna: Hsla) {
    window.paint_quad(gpui::fill(batas, warna));
}

fn lingkaran(window: &mut Window, pusat: Point<Pixels>, r: f32, isi: Hsla, tepi: f32, garis: Hsla) {
    let batas = Bounds::new(
        point(pusat.x - px(r), pusat.y - px(r)),
        size(px(r * 2.0), px(r * 2.0)),
    );
    window.paint_quad(quad(
        batas,
        px(r),
        isi,
        px(tepi),
        garis,
        BorderStyle::default(),
    ));
}

#[derive(Clone, Copy)]
enum Rata {
    Kiri,
    Tengah,
    Kanan,
}

#[derive(Clone, Copy)]
struct Gaya {
    keluarga: &'static str,
    tebal: FontWeight,
    ukuran: f32,
    warna: Hsla,
}

fn mono(ukuran: f32, warna: Hsla) -> Gaya {
    Gaya {
        keluarga: theme::font_mono(),
        tebal: FontWeight::NORMAL,
        ukuran,
        warna,
    }
}

fn bentuk(window: &mut Window, teks: String, g: Gaya) -> gpui::ShapedLine {
    let mut huruf = font(g.keluarga);
    huruf.weight = g.tebal;
    let run = TextRun {
        len: teks.len(),
        font: huruf,
        color: g.warna,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(SharedString::from(teks), px(g.ukuran), &[run], None)
}

fn lebar_teks(window: &mut Window, teks: &str, g: Gaya) -> f32 {
    f32::from(bentuk(window, teks.to_string(), g).width)
}

fn tulis(
    window: &mut Window,
    cx: &mut App,
    teks: &str,
    g: Gaya,
    batas: Bounds<Pixels>,
    rata: Rata,
) {
    let teks = teks.replace(['\n', '\r'], " ");
    let maks = f32::from(batas.size.width);
    let mut baris = bentuk(window, teks.clone(), g);
    if f32::from(baris.width) > maks {
        let huruf: Vec<char> = teks.chars().collect();
        let mut n =
            ((huruf.len() as f32 * maks / f32::from(baris.width)) as usize + 1).min(huruf.len());
        loop {
            let calon: String = huruf[..n].iter().collect::<String>().trim_end().to_string() + "…";
            baris = bentuk(window, calon, g);
            if f32::from(baris.width) <= maks || n == 0 {
                break;
            }
            n -= 1;
        }
    }
    let sisa = maks - f32::from(baris.width);
    let geser = match rata {
        Rata::Kiri => 0.0,
        Rata::Tengah => sisa / 2.0,
        Rata::Kanan => sisa,
    };
    let tinggi_baris = g.ukuran * 1.25;
    let asal = point(
        batas.origin.x + px(geser),
        batas.origin.y + (batas.size.height - px(tinggi_baris)) / 2.0,
    );
    let _ = baris.paint(asal, px(tinggi_baris), window, cx);
}

fn chamfer(
    b: Bidang,
    kiri: f32,
    atas: f32,
    kanan: f32,
    bawah: f32,
    potong: f32,
) -> [Point<Pixels>; 8] {
    let c = px(b.w * potong);
    let (a, d) = (b.titik(kiri, atas), b.titik(kanan, bawah));
    [
        point(a.x + c, a.y),
        point(d.x - c, a.y),
        point(d.x, a.y + c),
        point(d.x, d.y - c),
        point(d.x - c, d.y),
        point(a.x + c, d.y),
        point(a.x, d.y - c),
        point(a.x, a.y + c),
    ]
}

fn lukis_badan_bawah(b: Bidang, k: &Warna, tampil_cover: bool, window: &mut Window) {
    let badan = chamfer(b, 0.0, 0.0, 1.0, 1.0, 0.032);
    isi_poligon(
        window,
        &badan,
        linear_gradient(
            180.0,
            linear_color_stop(k.shell_atas, 0.0),
            linear_color_stop(k.shell_bawah, 1.0),
        ),
    );
    garis_poligon(window, &badan, 1.5, k.shell_garis);
    let dalam = 0.016;
    let dalam_y = dalam * RASIO_KASET;
    garis_poligon(
        window,
        &chamfer(b, dalam, dalam_y, 1.0 - dalam, 1.0 - dalam_y, 0.028),
        1.0,
        k.shell_garis.opacity(0.45),
    );
    // Tab anti-rekam di tepi atas.
    for x in [0.13, 0.82] {
        persegi(window, b.kotak(x, 0.0, 0.05, 0.024), k.alur.opacity(0.7));
    }
    // Empat sekrup mikro.
    for (x, y) in [
        (0.038, 0.060),
        (0.962, 0.060),
        (0.038, 0.940),
        (0.962, 0.940),
    ] {
        let c = b.titik(x, y);
        let r = b.w * 0.012;
        lingkaran(window, c, r, k.sekrup, 0.0, transparent_black());
        let d = px(r * 0.6);
        let tebal = (b.w * 0.003).max(1.0);
        garis(
            window,
            point(c.x - d, c.y - d),
            point(c.x + d, c.y + d),
            tebal,
            k.alur,
        );
        garis(
            window,
            point(c.x - d, c.y + d),
            point(c.x + d, c.y - d),
            tebal,
            k.alur,
        );
    }

    // Dasar stiker matte (terlihat penuh pada mode LABEL: PITA atau fallback tanpa cover).
    if !tampil_cover {
        let potong = px(b.w * 0.040);
        let (a, d) = (b.titik(0.072, 0.070), b.titik(0.928, 0.755));
        isi_poligon(
            window,
            &[
                a,
                point(d.x - potong, a.y),
                point(d.x, a.y + potong),
                d,
                point(a.x, d.y),
            ],
            k.label,
        );
    }
}

fn lukis_atas(
    b: Bidang,
    k: &Warna,
    data: &DataDek,
    tampil_cover: bool,
    window: &mut Window,
    cx: &mut App,
) {
    // Mask segitiga kanan-atas agar artwork full-bleed ikut chamfer stiker.
    let potong = px(b.w * 0.040);
    let (a, d) = (b.titik(0.072, 0.070), b.titik(0.928, 0.755));
    if tampil_cover {
        isi_poligon(
            window,
            &[
                point(d.x - potong, a.y),
                point(d.x, a.y),
                point(d.x, a.y + potong),
            ],
            k.shell_atas,
        );
        // Garis tipis bingkai stiker di atas cover agar batas tajam.
        garis_poligon(
            window,
            &[
                a,
                point(d.x - potong, a.y),
                point(d.x, a.y + potong),
                d,
                point(a.x, d.y),
            ],
            1.0,
            rgba(0xFFFFFF2E).into(),
        );
    }

    // Pita kuning judul di bagian atas stiker.
    let bawah_pita = b.titik(0.0, 0.175).y;
    isi_poligon(
        window,
        &[
            a,
            point(d.x - potong, a.y),
            point(d.x, a.y + potong),
            point(d.x, bawah_pita),
            point(a.x, bawah_pita),
        ],
        k.pita_judul,
    );
    for n in 0..if b.w < 320.0 { 0 } else { 3 } {
        let x = 0.268 + n as f32 * 0.018;
        garis(
            window,
            b.titik(x, 0.150),
            b.titik(x + 0.014, 0.095),
            (b.w * 0.006).max(1.5),
            k.pita_judul_tinta,
        );
    }

    // Garis catatan halus (putih transparan di atas scrim cover).
    let garis_catatan = if tampil_cover {
        rgba(0xFFFFFF28).into()
    } else {
        k.label_garis
    };
    for y in [0.272, 0.354] {
        persegi(
            window,
            Bounds::new(b.titik(0.094, y), size(px(b.w * 0.812), px(1.0))),
            garis_catatan,
        );
    }

    lukis_jendela(b, k, data, window, cx);
    lukis_takik(b, k, window);
    lukis_cetakan(b, k, data, tampil_cover, window, cx);
}

fn lukis_jendela(b: Bidang, k: &Warna, data: &DataDek, window: &mut Window, cx: &mut App) {
    let jendela = chamfer(b, 0.165, 0.368, 0.835, 0.662, 0.022);
    isi_poligon(window, &jendela, k.jendela);
    garis_poligon(window, &jendela, 1.0, k.shell_garis);

    let (x0, rentang) = (0.41, 0.18);
    for n in 0..9 {
        let x = x0 + rentang * n as f32 / 8.0;
        let panjang = if n % 4 == 0 { 0.036 } else { 0.018 };
        persegi(
            window,
            Bounds::new(
                b.titik(x, 0.570 - panjang),
                size(px(1.0), px(b.h * panjang)),
            ),
            k.jendela_tinta.opacity(0.7),
        );
    }
    let xm = x0 + rentang * data.progres.clamp(0.0, 1.0);
    isi_poligon(
        window,
        &[
            b.titik(xm - 0.013, 0.455),
            b.titik(xm + 0.013, 0.455),
            b.titik(xm, 0.495),
        ],
        k.penanda,
    );
    garis(window, b.titik(xm, 0.49), b.titik(xm, 0.57), 1.5, k.penanda);
    for (angka, x) in [("0", x0), ("50", 0.50), ("100", x0 + rentang)] {
        tulis(
            window,
            cx,
            angka,
            mono(b.huruf(11.0, 14.0), k.jendela_tinta),
            b.kotak(x - 0.045, 0.578, 0.09, 0.072),
            Rata::Tengah,
        );
    }

    for (x, jari) in [
        (REEL_KIRI, jari_pita(1.0 - data.progres)),
        (REEL_KANAN, jari_pita(data.progres)),
    ] {
        let c = b.titik(x, REEL_Y);
        let r = b.w * jari;
        lingkaran(window, c, r, k.pita, (b.w * 0.005).max(1.0), k.pita_tepi);
        lingkaran(
            window,
            c,
            r * 0.80,
            transparent_black(),
            1.0,
            k.pita_tepi.opacity(0.35),
        );
        lingkaran(window, c, b.w * 0.046, k.spool, 0.0, transparent_black());
        lingkaran(window, c, b.w * 0.031, k.jendela, 0.0, transparent_black());
        let arah = |derajat: f32, jari: f32| {
            let a = derajat.to_radians();
            point(
                c.x + px(a.cos() * b.w * jari),
                c.y + px(a.sin() * b.w * jari),
            )
        };
        for n in 0..6 {
            let a = data.sudut + n as f32 * 60.0;
            garis(window, arah(a, 0.033), arah(a, 0.017), b.w * 0.012, k.spool);
        }
        lingkaran(
            window,
            arah(data.sudut + 30.0, 0.0385),
            b.w * 0.0055,
            k.pita,
            0.0,
            transparent_black(),
        );
    }
}

fn lukis_takik(b: Bidang, k: &Warna, window: &mut Window) {
    let takik = [
        b.titik(0.245, 0.785),
        b.titik(0.755, 0.785),
        b.titik(0.81, 1.0),
        b.titik(0.19, 1.0),
    ];
    isi_poligon(window, &takik, k.shell_bawah);
    garis_poligon(window, &takik, 1.0, k.shell_garis);
    for x in [0.325, 0.675] {
        lingkaran(
            window,
            b.titik(x, 0.895),
            b.w * 0.022,
            k.jendela,
            1.0,
            k.sekrup,
        );
    }
    for x in [0.39, 0.578] {
        persegi(window, b.kotak(x, 0.865, 0.032, 0.052), k.jendela);
    }
    persegi(window, b.kotak(0.45, 0.915, 0.10, 0.060), k.jendela);
    persegi(window, b.kotak(0.225, 0.950, 0.55, 0.016), k.pita_tepi);
}

fn lukis_cetakan(
    b: Bidang,
    k: &Warna,
    data: &DataDek,
    tampil_cover: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let meta = b.huruf(11.0, 15.0);
    let tebal = |g: Gaya| Gaya {
        tebal: FontWeight::BOLD,
        ..g
    };
    let tinta_pita = k.pita_judul_tinta;
    tulis(
        window,
        cx,
        data.sisi,
        tebal(mono(meta, tinta_pita)),
        b.kotak(0.094, 0.070, 0.17, 0.105),
        Rata::Kiri,
    );
    tulis(
        window,
        cx,
        &data.kode,
        mono(meta, tinta_pita),
        b.kotak(0.31, 0.070, 0.38, 0.105),
        Rata::Tengah,
    );
    tulis(
        window,
        cx,
        "C-60",
        tebal(mono(meta, tinta_pita)),
        b.kotak(0.71, 0.070, 0.196, 0.105),
        Rata::Kanan,
    );

    let warna_judul: Hsla = if tampil_cover {
        rgb(0xF4F5F8).into()
    } else {
        k.label_tinta
    };
    let warna_artis: Hsla = if tampil_cover {
        rgb(0xD4D9E2).into()
    } else {
        k.label_redup
    };

    let judul = Gaya {
        keluarga: theme::font_display(),
        tebal: FontWeight::BOLD,
        ukuran: b.huruf(17.0, 32.0),
        warna: warna_judul,
    };
    tulis(
        window,
        cx,
        &data.judul,
        judul,
        b.kotak(0.094, 0.176, 0.812, 0.098),
        Rata::Kiri,
    );
    tulis(
        window,
        cx,
        &data.artis,
        mono(meta, warna_artis),
        b.kotak(0.094, 0.276, 0.812, 0.076),
        Rata::Kiri,
    );

    let slot = b.kotak(0.094, 0.674, 0.812, 0.076);
    let chip_warna = if tampil_cover {
        rgb(0xF4F5F8).into()
    } else {
        k.label_tinta
    };
    let chip = mono(meta, chip_warna);
    if data.indikator.is_empty() {
        let angka: String = data.kode.chars().filter(char::is_ascii_digit).collect();
        tulis(
            window,
            cx,
            &format!("NR {angka:0>6.6} · TYPE I"),
            mono(meta, warna_artis),
            slot,
            Rata::Tengah,
        );
    } else {
        let (dalam, jarak) = (10.0, 12.0);
        let lebar: Vec<f32> = data
            .indikator
            .iter()
            .map(|t| lebar_teks(window, t, chip) + dalam * 2.0)
            .collect();
        let total = lebar.iter().sum::<f32>() + jarak * (lebar.len() as f32 - 1.0);
        if total > f32::from(slot.size.width) {
            tulis(
                window,
                cx,
                &data.indikator.join(" · "),
                chip,
                slot,
                Rata::Tengah,
            );
        } else {
            let mut x = f32::from(slot.origin.x) + (f32::from(slot.size.width) - total) / 2.0;
            for (teks, w) in data.indikator.iter().zip(lebar) {
                let kotak = Bounds::new(point(px(x), slot.origin.y), size(px(w), slot.size.height));
                if tampil_cover {
                    persegi(window, kotak, rgba(0x0C0D10C8).into());
                }
                window.paint_quad(gpui::outline(
                    kotak,
                    if tampil_cover {
                        rgba(0xFFE600AA).into()
                    } else {
                        k.label_tinta.opacity(0.45)
                    },
                    BorderStyle::Solid,
                ));
                tulis(window, cx, teks, chip, kotak, Rata::Tengah);
                x += w + jarak;
            }
        }
    }

    let kaki = mono(meta, k.shell_tinta);
    tulis(
        window,
        cx,
        &data.nomor,
        kaki,
        b.kotak(0.066, 0.792, 0.165, 0.085),
        Rata::Kiri,
    );
    tulis(
        window,
        cx,
        &data.durasi,
        kaki,
        b.kotak(0.769, 0.792, 0.165, 0.085),
        Rata::Kanan,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gulungan_pita_menyusut_dan_membesar_sesuai_progres() {
        assert!((jari_pita(0.0) - PITA_MIN).abs() < 1e-6);
        assert!((jari_pita(1.0) - PITA_MAKS).abs() < 1e-6);
        assert!(jari_pita(0.25) < jari_pita(0.5));
        let luas = |p: f32| jari_pita(p).powi(2) + jari_pita(1.0 - p).powi(2);
        assert!((luas(0.0) - luas(0.3)).abs() < 1e-6);
    }

    #[test]
    fn motor_reel_berakselerasi_lalu_berhenti_total() {
        let mut m = MotorReel::default();
        for _ in 0..60 {
            m.maju(true, 0.033);
        }
        assert!(m.bergerak());
        let sudut = m.sudut;
        m.maju(false, 0.033);
        assert!(m.bergerak(), "berhenti pelan, bukan seketika");
        assert_ne!(m.sudut, sudut);
        for _ in 0..60 {
            m.maju(false, 0.033);
        }
        assert!(!m.bergerak());
        let diam = m.sudut;
        m.maju(false, 0.033);
        assert_eq!(m.sudut, diam);
    }

    #[test]
    fn preferensi_label_cover_dan_fallback_pita() {
        assert!(parse_label_cover_setting(None));
        assert!(parse_label_cover_setting(Some("1")));
        assert!(!parse_label_cover_setting(Some("0")));
        assert!(efektif_pakai_cover(true, true));
        assert!(!efektif_pakai_cover(true, false));
        assert!(!efektif_pakai_cover(false, true));
    }
}
