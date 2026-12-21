//! Lienzo para dibujar iconos píxel a píxel: lápiz, borrador, relleno, gotero y espejo.

use crate::idioma::t;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};
use image::{imageops, Rgba, RgbaImage};

#[derive(Clone, Copy, PartialEq)]
pub enum Herramienta {
    Lapiz,
    Borrador,
    Relleno,
    Gotero,
}

const MAX_DESHACER: usize = 60;
const VACIO: Rgba<u8> = Rgba([0, 0, 0, 0]);

/// Colores que se ofrecen cuando la paleta elegida no tiene colores fijos.
const BASICOS: &[[u8; 3]] = &[
    [0x09, 0x16, 0x26],
    [0xff, 0xff, 0xff],
    [0x94, 0x94, 0x94],
    [0xe8, 0x45, 0x5b],
    [0xff, 0x9b, 0x54],
    [0xff, 0xd0, 0x7b],
    [0x8c, 0xc1, 0x52],
    [0x1b, 0xc5, 0xa0],
    [0x39, 0x82, 0xae],
    [0x4b, 0x3a, 0x78],
    [0xac, 0x8f, 0xd5],
    [0x8a, 0x5a, 0x3b],
];

pub struct Lienzo {
    pub img: RgbaImage,
    pub color: [u8; 4],
    pub herramienta: Herramienta,
    /// Pinta también el lado opuesto (simetría horizontal).
    pub espejo: bool,
    deshacer: Vec<RgbaImage>,
    rehacer: Vec<RgbaImage>,
    ultimo: Option<(i32, i32)>,
    trazando: bool,
}

impl Lienzo {
    pub fn new(lado: u32) -> Self {
        Self {
            img: RgbaImage::new(lado, lado),
            color: [0x1b, 0xc5, 0xa0, 255],
            herramienta: Herramienta::Lapiz,
            espejo: false,
            deshacer: vec![],
            rehacer: vec![],
            ultimo: None,
            trazando: false,
        }
    }

    pub fn lado(&self) -> u32 {
        self.img.width()
    }

    /// ¿Hay algo dibujado?
    pub fn tiene_dibujo(&self) -> bool {
        self.img.pixels().any(|p| p[3] > 0)
    }

    fn guardar(&mut self) {
        self.deshacer.push(self.img.clone());
        if self.deshacer.len() > MAX_DESHACER {
            self.deshacer.remove(0);
        }
        self.rehacer.clear();
    }

    /// Cambia el tamaño de la cuadrícula conservando el dibujo.
    pub fn redimensionar(&mut self, lado: u32) {
        if lado != self.lado() && lado > 0 {
            self.guardar();
            self.img = imageops::resize(&self.img, lado, lado, imageops::FilterType::Nearest);
        }
    }

    /// Reemplaza el dibujo (se puede deshacer).
    pub fn cargar(&mut self, img: RgbaImage) {
        self.guardar();
        let lado = self.lado();
        self.img = if img.dimensions() == (lado, lado) {
            img
        } else {
            imageops::resize(&img, lado, lado, imageops::FilterType::Nearest)
        };
    }

    pub fn limpiar(&mut self) {
        if self.tiene_dibujo() {
            self.guardar();
            let lado = self.lado();
            self.img = RgbaImage::new(lado, lado);
        }
    }

    pub fn deshacer(&mut self) -> bool {
        match self.deshacer.pop() {
            Some(i) => {
                self.rehacer.push(std::mem::replace(&mut self.img, i));
                true
            }
            None => false,
        }
    }

    pub fn rehacer(&mut self) -> bool {
        match self.rehacer.pop() {
            Some(i) => {
                self.deshacer.push(std::mem::replace(&mut self.img, i));
                true
            }
            None => false,
        }
    }

    fn dentro(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.img.width() && (y as u32) < self.img.height()
    }

    /// Pinta una celda (y su reflejo si el espejo está activo).
    pub fn pintar(&mut self, x: i32, y: i32, c: Rgba<u8>) {
        if self.dentro(x, y) {
            self.img.put_pixel(x as u32, y as u32, c);
            if self.espejo {
                let xm = self.lado() as i32 - 1 - x;
                self.img.put_pixel(xm as u32, y as u32, c);
            }
        }
    }

    /// Línea de celdas entre dos puntos (para que un trazo rápido no deje huecos).
    pub fn linea(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), c: Rgba<u8>) {
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let (mut x, mut y, mut err) = (x0, y0, dx + dy);
        loop {
            self.pintar(x, y, c);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// Rellena el área del mismo color que toca (x, y).
    pub fn rellenar(&mut self, x: i32, y: i32, c: Rgba<u8>) {
        if !self.dentro(x, y) {
            return;
        }
        let objetivo = *self.img.get_pixel(x as u32, y as u32);
        if objetivo == c {
            return;
        }
        let mut pila = vec![(x, y)];
        while let Some((x, y)) = pila.pop() {
            if !self.dentro(x, y) || *self.img.get_pixel(x as u32, y as u32) != objetivo {
                continue;
            }
            self.img.put_pixel(x as u32, y as u32, c);
            pila.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        }
    }

    /// Barra de herramientas y colores. Devuelve `true` si cambió el dibujo.
    pub fn herramientas(&mut self, ui: &mut egui::Ui, paleta: &[[u8; 3]]) -> bool {
        let mut cambio = false;
        ui.horizontal(|ui| {
            for (h, n) in [
                (Herramienta::Lapiz, t("Lápiz", "Pencil")),
                (Herramienta::Borrador, t("Borrador", "Eraser")),
                (Herramienta::Relleno, t("Relleno", "Fill")),
                (Herramienta::Gotero, t("Gotero", "Picker")),
            ] {
                ui.selectable_value(&mut self.herramienta, h, n);
            }
            ui.separator();
            ui.checkbox(&mut self.espejo, t("Espejo", "Mirror"))
                .on_hover_text(t(
                    "Dibuja igual en el lado opuesto",
                    "Draws on the opposite side too",
                ));
        });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.deshacer.is_empty(),
                    egui::Button::new(t("Deshacer", "Undo")),
                )
                .on_hover_text("Ctrl+Z")
                .clicked()
            {
                cambio |= self.deshacer();
            }
            if ui
                .add_enabled(
                    !self.rehacer.is_empty(),
                    egui::Button::new(t("Rehacer", "Redo")),
                )
                .on_hover_text("Ctrl+Y")
                .clicked()
            {
                cambio |= self.rehacer();
            }
            if ui.button(t("Limpiar", "Clear")).clicked() {
                self.limpiar();
                cambio = true;
            }
        });
        // Atajos de teclado (solo si ningún campo de texto tiene el foco).
        if !ui.ctx().wants_keyboard_input() {
            let (z, y) = ui.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z),
                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y),
                )
            });
            if z {
                cambio |= self.deshacer();
            }
            if y {
                cambio |= self.rehacer();
            }
        }
        // Colores: los de la paleta elegida, más un selector libre.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let colores = if paleta.is_empty() { BASICOS } else { paleta };
            for c in colores {
                let actual = self.color[..3] == c[..];
                let (r, resp) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::click());
                ui.painter()
                    .rect_filled(r, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
                if actual {
                    ui.painter().rect_stroke(
                        r,
                        2.0,
                        Stroke::new(2.0f32, Color32::WHITE),
                        egui::StrokeKind::Outside,
                    );
                }
                if resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    self.color = [c[0], c[1], c[2], 255];
                    if matches!(
                        self.herramienta,
                        Herramienta::Borrador | Herramienta::Gotero
                    ) {
                        self.herramienta = Herramienta::Lapiz;
                    }
                }
            }
            ui.add_space(6.0);
            ui.label(t("Otro:", "Other:"));
            ui.color_edit_button_srgba_unmultiplied(&mut self.color);
        });
        cambio
    }

    /// Dibuja el lienzo y atiende el ratón. Clic izquierdo usa la herramienta, clic derecho borra.
    /// Devuelve `true` si cambió el dibujo.
    pub fn ui(&mut self, ui: &mut egui::Ui, tam: f32) -> bool {
        let lado = self.lado() as i32;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(tam, tam), Sense::click_and_drag());
        let celda = tam / lado as f32;
        let p = ui.painter_at(rect);

        // Fondo a cuadros (transparencia) y píxeles.
        for y in 0..lado {
            for x in 0..lado {
                let r = Rect::from_min_size(
                    Pos2::new(rect.min.x + x as f32 * celda, rect.min.y + y as f32 * celda),
                    egui::vec2(celda, celda),
                );
                let cuadro = if (x + y) % 2 == 0 {
                    Color32::from_gray(44)
                } else {
                    Color32::from_gray(34)
                };
                p.rect_filled(r, 0.0, cuadro);
                let px = self.img.get_pixel(x as u32, y as u32).0;
                if px[3] > 0 {
                    p.rect_filled(
                        r,
                        0.0,
                        Color32::from_rgba_unmultiplied(px[0], px[1], px[2], px[3]),
                    );
                }
            }
        }
        if celda >= 7.0 {
            let linea = Stroke::new(1.0f32, Color32::from_rgba_unmultiplied(255, 255, 255, 14));
            for i in 1..lado {
                let d = i as f32 * celda;
                p.line_segment(
                    [
                        Pos2::new(rect.min.x + d, rect.min.y),
                        Pos2::new(rect.min.x + d, rect.max.y),
                    ],
                    linea,
                );
                p.line_segment(
                    [
                        Pos2::new(rect.min.x, rect.min.y + d),
                        Pos2::new(rect.max.x, rect.min.y + d),
                    ],
                    linea,
                );
            }
        }
        if self.espejo {
            let cx = rect.center().x;
            p.line_segment(
                [Pos2::new(cx, rect.min.y), Pos2::new(cx, rect.max.y)],
                Stroke::new(1.0f32, Color32::from_rgba_unmultiplied(27, 197, 160, 120)),
            );
        }
        p.rect_stroke(
            rect,
            0.0,
            Stroke::new(2.0f32, Color32::from_rgb(53, 116, 108)),
            egui::StrokeKind::Outside,
        );

        let celda_de = |pos: Pos2| -> (i32, i32) {
            (
                ((pos.x - rect.min.x) / celda).floor() as i32,
                ((pos.y - rect.min.y) / celda).floor() as i32,
            )
        };
        // Celda bajo el ratón.
        if let Some(pos) = resp.hover_pos() {
            let (x, y) = celda_de(pos);
            if x >= 0 && y >= 0 && x < lado && y < lado {
                let r = Rect::from_min_size(
                    Pos2::new(rect.min.x + x as f32 * celda, rect.min.y + y as f32 * celda),
                    egui::vec2(celda, celda),
                );
                p.rect_stroke(
                    r,
                    0.0,
                    Stroke::new(1.0f32, Color32::WHITE),
                    egui::StrokeKind::Inside,
                );
            }
        }

        let mut cambio = false;
        let abajo = resp.is_pointer_button_down_on();
        let derecho = ui.input(|i| i.pointer.button_down(egui::PointerButton::Secondary));
        match (abajo, resp.interact_pointer_pos()) {
            (true, Some(pos)) => {
                let celda_act = celda_de(pos);
                let nuevo_trazo = !self.trazando;
                let herr = if derecho {
                    Herramienta::Borrador
                } else {
                    self.herramienta
                };
                match herr {
                    Herramienta::Lapiz | Herramienta::Borrador => {
                        if nuevo_trazo {
                            self.guardar();
                        }
                        let c = if herr == Herramienta::Borrador {
                            VACIO
                        } else {
                            Rgba(self.color)
                        };
                        let desde = self.ultimo.unwrap_or(celda_act);
                        self.linea(desde, celda_act, c);
                        self.ultimo = Some(celda_act);
                        cambio = true;
                    }
                    Herramienta::Relleno if nuevo_trazo => {
                        self.guardar();
                        self.rellenar(celda_act.0, celda_act.1, Rgba(self.color));
                        cambio = true;
                    }
                    Herramienta::Gotero if nuevo_trazo => {
                        if self.dentro(celda_act.0, celda_act.1) {
                            let c = self.img.get_pixel(celda_act.0 as u32, celda_act.1 as u32).0;
                            if c[3] > 0 {
                                self.color = c;
                                self.herramienta = Herramienta::Lapiz;
                            }
                        }
                    }
                    _ => {}
                }
                self.trazando = true;
            }
            _ => {
                self.trazando = false;
                self.ultimo = None;
            }
        }
        if cambio {
            ui.ctx().request_repaint();
        }
        cambio
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn relleno_y_espejo() {
        let mut l = Lienzo::new(8);
        l.espejo = true;
        l.pintar(1, 2, Rgba([255, 0, 0, 255]));
        assert_eq!(l.img.get_pixel(6, 2)[0], 255);
        l.rellenar(0, 0, Rgba([0, 255, 0, 255]));
        assert_eq!(l.img.get_pixel(7, 7)[1], 255);
        assert_eq!(l.img.get_pixel(1, 2)[0], 255);
    }

    #[test]
    fn deshacer_rehacer() {
        let mut l = Lienzo::new(4);
        l.cargar(RgbaImage::from_pixel(4, 4, Rgba([1, 2, 3, 255])));
        assert!(l.tiene_dibujo());
        assert!(l.deshacer());
        assert!(!l.tiene_dibujo());
        assert!(l.rehacer());
        assert!(l.tiene_dibujo());
        l.redimensionar(8);
        assert_eq!(l.lado(), 8);
    }

    #[test]
    fn linea_sin_huecos() {
        let mut l = Lienzo::new(16);
        l.linea((0, 0), (15, 7), Rgba([9, 9, 9, 255]));
        let pintados = l.img.pixels().filter(|p| p[3] > 0).count();
        assert_eq!(pintados, 16);
    }
}
