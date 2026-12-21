//! Conversión a pixel art, paletas y escritura de archivos .ico / .cur.

use image::{imageops, imageops::FilterType, Rgba, RgbaImage};
use std::io;
use std::path::Path;

pub struct Paleta {
    pub nombre: &'static str,
    /// Vacía = conservar los colores originales (solo pixelar).
    pub colores: Vec<[u8; 3]>,
}

fn hex(lista: &str) -> Vec<[u8; 3]> {
    lista
        .split_whitespace()
        .filter_map(|h| {
            let v = u32::from_str_radix(h, 16).ok()?;
            Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
        })
        .collect()
}

impl Paleta {
    /// Nombre en el idioma de la interfaz.
    pub fn titulo(&self) -> &'static str {
        let en = match self.nombre {
            "Bosque" => "Forest",
            "Lago" => "Lake",
            "Mazmorra" => "Dungeon",
            "Atardecer" => "Sunset",
            "Neón" => "Neon",
            "Grises" => "Grayscale",
            "Colores originales" => "Original colors",
            otro => otro,
        };
        crate::idioma::t(self.nombre, en)
    }
}

pub fn paletas() -> Vec<Paleta> {
    vec![
        Paleta { nombre: "Bosque", colores: hex("091626 173846 0b5e63 0f9d8a 1bc5a0 93efbf 2f6b3a 4e9a48 8cc152 ddf59a 593447 8a5a3b ff6b3d ffb347 fff4c8 4b3a78 9285c6 6bbcdb eefaff") },
        Paleta { nombre: "Lago", colores: hex("081724 0b3545 0b5e63 0f9d8a 1bc5a0 65eac9 d3fff5 3e6b73 3982ae 95dbff 153753 ffb347 fff8cd") },
        Paleta { nombre: "Mazmorra", colores: hex("100f26 2a2347 4b3a78 7955a2 ac8fd5 edc2f8 3e6b73 71d3c7 862f48 ff6b3d ffb347 fff4c8") },
        Paleta { nombre: "Atardecer", colores: hex("1a1033 3d1f4f 6b2d5c a83f5f e0605a ff9b54 ffd07b fff2d6 2b4a6b 4f86a6 9fd3e0") },
        Paleta { nombre: "Neón", colores: hex("0d0221 261447 2e2157 541388 d90368 ff2a6d f9c80e 05d9e8 01ffc3 d1f7ff ffffff") },
        Paleta { nombre: "Grises", colores: hex("0a0a0a 2b2b2b 4d4d4d 707070 949494 b8b8b8 dcdcdc ffffff") },
        Paleta { nombre: "Colores originales", colores: vec![] },
    ]
}

#[derive(Clone, Copy, PartialEq)]
pub struct OpcionesPixel {
    pub paleta: usize,
    pub cuadricula: u32,
    pub contorno: bool,
}

impl Default for OpcionesPixel {
    fn default() -> Self {
        Self {
            paleta: 0,
            cuadricula: 32,
            contorno: true,
        }
    }
}

/// Distancia de color "redmean": barata y bastante fiel a la percepción.
fn distancia(a: [u8; 3], b: [u8; 3]) -> i32 {
    let rm = (a[0] as i32 + b[0] as i32) / 2;
    let dr = a[0] as i32 - b[0] as i32;
    let dg = a[1] as i32 - b[1] as i32;
    let db = a[2] as i32 - b[2] as i32;
    (((512 + rm) * dr * dr) >> 8) + 4 * dg * dg + (((767 - rm) * db * db) >> 8)
}

fn mas_cercano(c: [u8; 3], pal: &[[u8; 3]]) -> [u8; 3] {
    *pal.iter().min_by_key(|p| distancia(c, **p)).unwrap_or(&c)
}

fn mas_oscuro(pal: &[[u8; 3]]) -> [u8; 3] {
    *pal.iter()
        .min_by_key(|p| p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114)
        .unwrap_or(&[16, 16, 24])
}

/// Devuelve una imagen de `cuadricula` × `cuadricula` píxeles en estilo pixel art.
pub fn pixelar(src: &RgbaImage, op: &OpcionesPixel, paletas: &[Paleta]) -> RgbaImage {
    let g = op.cuadricula.max(8);
    let margen = if op.contorno { 1 } else { 0 };
    let interior = g - 2 * margen;
    let base = ajustar_cuadrado(src, interior.max(4) * 8);
    let (bw, bh) = base.dimensions();
    let celda = (bw / interior) as usize;
    let pal = paletas
        .get(op.paleta)
        .map(|p| p.colores.as_slice())
        .unwrap_or(&[]);

    let mut out = RgbaImage::new(g, g);
    for cy in 0..interior {
        for cx in 0..interior {
            // Promedio premultiplicado de la celda.
            let (mut r, mut gg, mut b, mut a) = (0u64, 0u64, 0u64, 0u64);
            for y in 0..celda {
                for x in 0..celda {
                    let px = (cx as usize * celda + x) as u32;
                    let py = (cy as usize * celda + y) as u32;
                    if px >= bw || py >= bh {
                        continue;
                    }
                    let p = base.get_pixel(px, py).0;
                    let al = p[3] as u64;
                    r += p[0] as u64 * al;
                    gg += p[1] as u64 * al;
                    b += p[2] as u64 * al;
                    a += al;
                }
            }
            let n = (celda * celda) as u64;
            if a == 0 || a / n < 110 {
                continue; // transparente
            }
            let c = [(r / a) as u8, (gg / a) as u8, (b / a) as u8];
            let c = if pal.is_empty() {
                // Posterizar un poco para que se lea como pixel art.
                [
                    c[0] & 0xF0 | c[0] >> 4,
                    c[1] & 0xF0 | c[1] >> 4,
                    c[2] & 0xF0 | c[2] >> 4,
                ]
            } else {
                mas_cercano(c, pal)
            };
            out.put_pixel(cx + margen, cy + margen, Rgba([c[0], c[1], c[2], 255]));
        }
    }

    if op.contorno {
        let tinta = if pal.is_empty() {
            [18, 18, 28]
        } else {
            mas_oscuro(pal)
        };
        let copia = out.clone();
        for y in 0..g {
            for x in 0..g {
                if copia.get_pixel(x, y).0[3] != 0 {
                    continue;
                }
                let vecino = [(0i32, -1i32), (0, 1), (-1, 0), (1, 0)]
                    .iter()
                    .any(|(dx, dy)| {
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        nx >= 0
                            && ny >= 0
                            && nx < g as i32
                            && ny < g as i32
                            && copia.get_pixel(nx as u32, ny as u32).0[3] != 0
                    });
                if vecino {
                    out.put_pixel(x, y, Rgba([tinta[0], tinta[1], tinta[2], 255]));
                }
            }
        }
    }
    out
}

/// Quita el margen transparente (Windows centra los iconos pequeños en un lienzo grande).
/// Devuelve un recorte cuadrado alrededor del dibujo.
pub fn recortar(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0u32, 0u32);
    for (x, y, p) in img.enumerate_pixels() {
        if p.0[3] > 100 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x1 < x0 || y1 < y0 {
        return img.clone();
    }
    let lado = ((x1 - x0 + 1).max(y1 - y0 + 1) as f32 * 1.04).ceil() as u32;
    let lado = lado.min(w.max(h));
    let cx = (x0 + x1 + 1) / 2;
    let cy = (y0 + y1 + 1) / 2;
    let mut out = RgbaImage::new(lado, lado);
    let ox = cx as i64 - lado as i64 / 2;
    let oy = cy as i64 - lado as i64 / 2;
    for y in 0..lado {
        for x in 0..lado {
            let sx = ox + x as i64;
            let sy = oy + y as i64;
            if sx >= 0 && sy >= 0 && (sx as u32) < w && (sy as u32) < h {
                out.put_pixel(x, y, *img.get_pixel(sx as u32, sy as u32));
            }
        }
    }
    out
}

/// Escala sin suavizado (para que el pixel art quede nítido).
pub fn escalar_nitido(img: &RgbaImage, lado: u32) -> RgbaImage {
    imageops::resize(img, lado, lado, FilterType::Nearest)
}

/// Encaja la imagen en un cuadrado transparente de `lado` × `lado` sin deformarla.
pub fn ajustar_cuadrado(img: &RgbaImage, lado: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return RgbaImage::new(lado, lado);
    }
    let escala = lado as f32 / w.max(h) as f32;
    let nw = ((w as f32 * escala).round() as u32).clamp(1, lado);
    let nh = ((h as f32 * escala).round() as u32).clamp(1, lado);
    let filtro = if escala >= 1.0 {
        FilterType::Nearest
    } else {
        FilterType::Lanczos3
    };
    let r = imageops::resize(img, nw, nh, filtro);
    let mut out = RgbaImage::new(lado, lado);
    imageops::overlay(
        &mut out,
        &r,
        ((lado - nw) / 2) as i64,
        ((lado - nh) / 2) as i64,
    );
    out
}

fn a_tamano(img: &RgbaImage, lado: u32, nitido: bool) -> RgbaImage {
    if img.width() == lado && img.height() == lado {
        return img.clone();
    }
    let filtro = if nitido {
        FilterType::Nearest
    } else {
        FilterType::Lanczos3
    };
    imageops::resize(img, lado, lado, filtro)
}

/// Escribe un .ico con varios tamaños para que se vea bien en el escritorio, la barra y el Explorador.
pub fn escribir_ico(ruta: &Path, img: &RgbaImage, nitido: bool) -> io::Result<()> {
    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for lado in [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        let t = a_tamano(img, lado, nitido);
        let im = ico::IconImage::from_rgba_data(lado, lado, t.into_raw());
        let entrada = if lado >= 256 {
            ico::IconDirEntry::encode_as_png(&im)?
        } else {
            ico::IconDirEntry::encode_as_bmp(&im)?
        };
        dir.add_entry(entrada);
    }
    if let Some(p) = ruta.parent() {
        std::fs::create_dir_all(p)?;
    }
    dir.write(std::fs::File::create(ruta)?)
}

/// Escribe un .cur con varios tamaños. `punto` es el punto activo en fracción del lado (0..1).
pub fn escribir_cur(
    ruta: &Path,
    img: &RgbaImage,
    punto: (f32, f32),
    nitido: bool,
) -> io::Result<()> {
    let mut dir = ico::IconDir::new(ico::ResourceType::Cursor);
    for lado in [32u32, 48, 64, 96, 128] {
        let t = a_tamano(img, lado, nitido);
        let mut im = ico::IconImage::from_rgba_data(lado, lado, t.into_raw());
        let hx = ((punto.0 * lado as f32) as u16).min(lado as u16 - 1);
        let hy = ((punto.1 * lado as f32) as u16).min(lado as u16 - 1);
        im.set_cursor_hotspot(Some((hx, hy)));
        dir.add_entry(ico::IconDirEntry::encode_as_bmp(&im)?);
    }
    if let Some(p) = ruta.parent() {
        std::fs::create_dir_all(p)?;
    }
    dir.write(std::fs::File::create(ruta)?)
}

/// Abre una imagen del disco (png, jpg, bmp, ico, gif, webp).
pub fn abrir_imagen(ruta: &Path) -> Result<RgbaImage, String> {
    image::open(ruta).map(|i| i.to_rgba8()).map_err(|e| {
        crate::tr!(
            "No se pudo abrir la imagen: {}",
            "Couldn't open the image: {}",
            e
        )
    })
}
