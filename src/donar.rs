//! Botón «Donar» dibujado en pixel art, que abre el enlace de PayPal.

use image::{Rgba, RgbaImage};

/// Enlace de donación (PayPal).
pub const ENLACE: &str = "https://www.paypal.me/jartdraw";

const CORAZON: [&str; 6] = [
    ".XX.XX.", "XHXXXXX", "XXXXXXX", ".XXXXX.", "..XXX..", "...X...",
];

/// Letras de 4×5 píxeles.
fn letra(c: char) -> [&'static str; 5] {
    match c {
        'D' => ["XXX.", "X..X", "X..X", "X..X", "XXX."],
        'O' => [".XX.", "X..X", "X..X", "X..X", ".XX."],
        'N' => ["X..X", "XX.X", "X.XX", "X..X", "X..X"],
        'A' => [".XX.", "X..X", "XXXX", "X..X", "X..X"],
        'R' => ["XXX.", "X..X", "XXX.", "X.X.", "X..X"],
        'T' => ["XXXX", ".XX.", ".XX.", ".XX.", ".XX."],
        'E' => ["XXXX", "X...", "XXX.", "X...", "XXXX"],
        _ => ["....", "....", "....", "....", "...."],
    }
}

fn c(hex: u32) -> Rgba<u8> {
    Rgba([(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255])
}

/// Texto del botón en el idioma de la interfaz.
pub fn texto() -> &'static str {
    crate::idioma::t("DONAR", "DONATE")
}

/// El botón a tamaño real (se muestra ampliado sin suavizar). `encima`: con el ratón encima.
pub fn sprite(encima: bool) -> RgbaImage {
    sprite_con(encima, texto())
}

/// El botón con el texto indicado (letras disponibles: D O N A R T E).
pub fn sprite_con(encima: bool, texto: &str) -> RgbaImage {
    let (w, h) = (17 + 5 * texto.chars().count() as u32 + 4, 15u32);
    let mut img = RgbaImage::new(w, h);
    let borde = c(0x0B252B);
    let (claro, medio, oscuro) = if encima {
        (0xFFE7AE, 0xFFC76A, 0xE0913A)
    } else {
        (0xFFDA8D, 0xFFB347, 0xD9822B)
    };
    let alto = h - 1; // la última fila es la sombra
    for y in 0..alto {
        for x in 0..w {
            let esquina = (x == 0 || x == w - 1) && (y == 0 || y == alto - 1);
            if esquina {
                continue;
            }
            let es_borde = x == 0 || y == 0 || x == w - 1 || y == alto - 1;
            let col = if es_borde {
                borde
            } else if y <= 2 {
                c(claro)
            } else if y >= alto - 3 {
                c(oscuro)
            } else {
                c(medio)
            };
            img.put_pixel(x, y, col);
        }
    }
    // sombra de 1 píxel debajo
    for x in 2..w - 1 {
        img.put_pixel(x, h - 1, Rgba([4, 20, 24, 170]));
    }
    // brillo en la esquina
    img.put_pixel(2, 2, Rgba([255, 255, 255, 220]));
    img.put_pixel(3, 2, Rgba([255, 255, 255, 140]));
    img.put_pixel(2, 3, Rgba([255, 255, 255, 140]));

    // corazón
    let (cx, cy) = (6u32, 4u32);
    for (j, fila) in CORAZON.iter().enumerate() {
        for (i, ch) in fila.chars().enumerate() {
            let p = match ch {
                'X' => Some(c(0xE8455B)),
                'H' => Some(c(0xFF9AAA)),
                _ => None,
            };
            if let Some(p) = p {
                img.put_pixel(cx + i as u32, cy + j as u32, p);
            }
        }
    }
    // contorno oscuro del corazón (solo donde toca el fondo)
    for (j, fila) in CORAZON.iter().enumerate() {
        for (i, ch) in fila.chars().enumerate() {
            if ch == '.' {
                continue;
            }
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, 1), (0, -1)] {
                let (x, y) = (cx as i32 + i as i32 + dx, cy as i32 + j as i32 + dy);
                let dentro = |x: i32, y: i32| {
                    let (fi, fj) = (x - cx as i32, y - cy as i32);
                    fj >= 0
                        && fj < 6
                        && fi >= 0
                        && fi < 7
                        && CORAZON[fj as usize].as_bytes()[fi as usize] != b'.'
                };
                if !dentro(x, y) && x > 0 && y > 0 && (x as u32) < w - 1 && (y as u32) < alto - 1 {
                    img.put_pixel(x as u32, y as u32, c(0x7A1E2C));
                }
            }
        }
    }

    // texto con sombra
    let (tx, ty) = (17u32, 5u32);
    for (k, ch) in texto.chars().enumerate() {
        let l = letra(ch);
        for (j, fila) in l.iter().enumerate() {
            for (i, b) in fila.chars().enumerate() {
                if b == 'X' {
                    let x = tx + k as u32 * 5 + i as u32;
                    let y = ty + j as u32;
                    img.put_pixel(x + 1, y + 1, c(oscuro));
                    img.put_pixel(x, y, c(0x3A1F0B));
                }
            }
        }
    }
    img
}

/// Moneda pequeña para adornar el texto de apoyo.
pub fn moneda() -> RgbaImage {
    let filas = [
        "..XXXX..", ".XHHYYX.", "XHYYYYOX", "XHYOOYOX", "XHYOOYOX", "XYYYYOOX", ".XYOOOX.",
        "..XXXX..",
    ];
    let mut img = RgbaImage::new(8, 8);
    for (j, f) in filas.iter().enumerate() {
        for (i, ch) in f.chars().enumerate() {
            let p = match ch {
                'X' => c(0x7A4A12),
                'H' => c(0xFFF1C4),
                'Y' => c(0xFFCC4D),
                'O' => c(0xE0912F),
                _ => continue,
            };
            img.put_pixel(i as u32, j as u32, p);
        }
    }
    img
}

pub fn abrir() -> Result<(), String> {
    if ENLACE.is_empty() {
        return Err(crate::idioma::t(
            "Todavía no hay enlace de donación.",
            "There's no donation link yet.",
        )
        .into());
    }
    crate::win::abrir_enlace(ENLACE)
}
