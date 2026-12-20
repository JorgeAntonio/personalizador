//! Interfaz del Personalizador (egui).

use crate::acciones::{self as acc, FuenteCursor};
use crate::catalogo::{self, GrupoApp, Lugar, ROLES, SISTEMA};
use crate::donar;
use crate::historial::{self as hist, Historial};
use crate::pixel::{self, OpcionesPixel, Paleta};
use crate::win;
use eframe::egui::{self, Color32, RichText, TextureHandle, TextureOptions};
use egui::load::SizedTexture;
use image::RgbaImage;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

const ACENTO: Color32 = Color32::from_rgb(27, 197, 160);
const ROJO: Color32 = Color32::from_rgb(255, 120, 100);
const IMAGENES: &[&str] = &["png", "jpg", "jpeg", "bmp", "ico", "gif", "webp"];

// ---------------------------------------------------------------- miniaturas en segundo plano

enum Pedido {
    Shell(String),
    Cursor(String, String),
}

struct Miniaturas {
    tx: Sender<(String, Pedido)>,
    rx: Receiver<(String, Option<RgbaImage>)>,
    tex: HashMap<String, TextureHandle>,
    pendientes: HashSet<String>,
}

impl Miniaturas {
    fn new(ctx: &egui::Context) -> Self {
        let (tx, rx_pedidos) = channel::<(String, Pedido)>();
        let (tx_res, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            win::iniciar_com();
            while let Ok((clave, p)) = rx_pedidos.recv() {
                let img = match p {
                    Pedido::Shell(n) => win::icono_shell(&n, 48),
                    Pedido::Cursor(f, rol) => win::imagen_cursor(&f, &rol, 32).map(|x| x.0),
                };
                if tx_res.send((clave, img)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            tx,
            rx,
            tex: HashMap::new(),
            pendientes: HashSet::new(),
        }
    }

    fn recibir(&mut self, ctx: &egui::Context) {
        while let Ok((clave, img)) = self.rx.try_recv() {
            self.pendientes.remove(&clave);
            let img = img.unwrap_or_else(|| RgbaImage::new(1, 1));
            self.tex
                .insert(clave.clone(), textura(ctx, &clave, &img, false));
        }
    }

    fn ver(&mut self, clave: &str, pedido: impl FnOnce() -> Pedido) -> Option<TextureHandle> {
        if let Some(t) = self.tex.get(clave) {
            return Some(t.clone());
        }
        if self.pendientes.insert(clave.to_string()) {
            let _ = self.tx.send((clave.to_string(), pedido()));
        }
        None
    }

    fn olvidar(&mut self, clave: &str) {
        self.tex.remove(clave);
    }

    fn olvidar_prefijo(&mut self, prefijo: &str) {
        self.tex.retain(|k, _| !k.starts_with(prefijo));
    }
}

fn textura(ctx: &egui::Context, nombre: &str, img: &RgbaImage, nitida: bool) -> TextureHandle {
    let ci = egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    );
    ctx.load_texture(
        nombre,
        ci,
        if nitida {
            TextureOptions::NEAREST
        } else {
            TextureOptions::LINEAR
        },
    )
}

fn imagen(ui: &mut egui::Ui, t: &TextureHandle, lado: f32) {
    ui.add(egui::Image::from_texture(SizedTexture::new(
        t.id(),
        [lado, lado],
    )));
}

fn miniatura(ui: &mut egui::Ui, t: Option<TextureHandle>, lado: f32) {
    match t {
        Some(t) => imagen(ui, &t, lado),
        None => {
            ui.add_space(lado + ui.spacing().item_spacing.x);
        }
    }
}

// ---------------------------------------------------------------- editor de iconos compartido

#[derive(Clone, Copy, PartialEq)]
enum Fuente {
    Original,
    Imagen,
}

struct Editor {
    clave: String,
    fuente: Fuente,
    op: OpcionesPixel,
    pixelar_propia: bool,
    propia: Option<(PathBuf, RgbaImage)>,
    /// Para cursores: un .cur/.ani que se aplica tal cual.
    archivo_cursor: Option<PathBuf>,
    original: Option<RgbaImage>,
    resultado: Option<RgbaImage>,
    tex_o: Option<TextureHandle>,
    tex_r: Option<TextureHandle>,
    sucio: bool,
    /// Los cursores no se recortan: moveríamos su punto activo.
    es_cursor: bool,
}

impl Editor {
    fn new() -> Self {
        Self {
            clave: String::new(),
            fuente: Fuente::Original,
            op: OpcionesPixel::default(),
            pixelar_propia: false,
            propia: None,
            archivo_cursor: None,
            original: None,
            resultado: None,
            tex_o: None,
            tex_r: None,
            sucio: true,
            es_cursor: false,
        }
    }

    fn para_cursor() -> Self {
        Self {
            es_cursor: true,
            ..Self::new()
        }
    }

    /// Cambia de elemento: carga su imagen original si es otro.
    fn preparar(&mut self, clave: &str, cargar: impl FnOnce() -> Option<RgbaImage>) {
        if self.clave != clave {
            self.clave = clave.to_string();
            self.original = cargar().map(|o| {
                if self.es_cursor {
                    o
                } else {
                    pixel::recortar(&o)
                }
            });
            self.propia = None;
            self.archivo_cursor = None;
            self.fuente = Fuente::Original;
            self.sucio = true;
        }
    }

    fn recargar(&mut self) {
        self.clave.clear();
    }

    fn nitido(&self) -> bool {
        self.fuente == Fuente::Original || self.pixelar_propia
    }

    fn recalcular(&mut self, ctx: &egui::Context, pals: &[Paleta]) {
        if !self.sucio {
            return;
        }
        self.sucio = false;
        self.resultado = match self.fuente {
            Fuente::Original => self
                .original
                .as_ref()
                .map(|o| pixel::pixelar(o, &self.op, pals)),
            Fuente::Imagen => self.propia.as_ref().map(|(_, i)| {
                if self.pixelar_propia {
                    pixel::pixelar(i, &self.op, pals)
                } else {
                    pixel::ajustar_cuadrado(i, 256)
                }
            }),
        };
        if self.archivo_cursor.is_some() {
            self.resultado = None;
        }
        self.tex_o = self
            .original
            .as_ref()
            .map(|o| textura(ctx, "original", &pixel::ajustar_cuadrado(o, 128), false));
        self.tex_r = self.resultado.as_ref().map(|r| {
            let nit = self.nitido();
            let grande = if nit {
                pixel::escalar_nitido(r, 256)
            } else {
                r.clone()
            };
            textura(ctx, "resultado", &grande, nit)
        });
    }

    fn vistas(&self, ui: &mut egui::Ui, etiqueta_original: &str, extra: Option<&TextureHandle>) {
        ui.horizontal(|ui| {
            for (titulo, t) in [
                (etiqueta_original, self.tex_o.as_ref()),
                ("Nuevo", self.tex_r.as_ref().or(extra)),
            ] {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    // Tamaño fijo: si no, el primer recuadro ocupa todo el ancho y esconde el segundo.
                    ui.set_width(180.0);
                    ui.set_height(190.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.label(RichText::new(titulo).strong());
                        match t {
                            Some(t) => imagen(ui, t, 150.0),
                            None => {
                                ui.add_space(60.0);
                                ui.label(RichText::new("—").weak());
                            }
                        }
                    });
                });
            }
        });
    }

    /// Controles de origen y estilo. `cursor` permite elegir .cur/.ani.
    fn controles(&mut self, ui: &mut egui::Ui, pals: &[Paleta], cursor: bool) {
        let antes = (self.fuente, self.op, self.pixelar_propia);
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.fuente, Fuente::Original, "Pixel art del original");
            ui.radio_value(
                &mut self.fuente,
                Fuente::Imagen,
                if cursor {
                    "Mi imagen o cursor"
                } else {
                    "Mi imagen"
                },
            );
        });
        if self.fuente == Fuente::Imagen {
            ui.horizontal(|ui| {
                if ui.button("Elegir archivo…").clicked() {
                    let mut d = rfd::FileDialog::new().add_filter("Imágenes", IMAGENES);
                    if cursor {
                        d = rfd::FileDialog::new().add_filter(
                            "Imágenes y cursores",
                            &[
                                "png", "jpg", "jpeg", "bmp", "ico", "gif", "webp", "cur", "ani",
                            ],
                        );
                    }
                    if let Some(p) = d.pick_file() {
                        let ext = p
                            .extension()
                            .map(|e| e.to_string_lossy().to_lowercase())
                            .unwrap_or_default();
                        if cursor && (ext == "cur" || ext == "ani") {
                            self.archivo_cursor = Some(p);
                            self.propia = None;
                        } else {
                            match pixel::abrir_imagen(&p) {
                                Ok(i) => {
                                    self.propia = Some((p, i));
                                    self.archivo_cursor = None;
                                }
                                Err(e) => {
                                    ui.ctx().data_mut(|d| {
                                        d.insert_temp(egui::Id::new("aviso_editor"), e)
                                    });
                                }
                            }
                        }
                        self.sucio = true;
                    }
                }
                let nombre = self
                    .archivo_cursor
                    .as_ref()
                    .or(self.propia.as_ref().map(|p| &p.0))
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Ningún archivo".into());
                ui.label(RichText::new(nombre).weak());
            });
            if self.archivo_cursor.is_none() {
                ui.checkbox(&mut self.pixelar_propia, "Convertirla también a pixel art");
            }
        }
        if self.fuente == Fuente::Original || (self.pixelar_propia && self.archivo_cursor.is_none())
        {
            ui.horizontal(|ui| {
                ui.label("Paleta");
                egui::ComboBox::from_id_salt(("paleta", cursor))
                    .selected_text(pals.get(self.op.paleta).map(|p| p.nombre).unwrap_or(""))
                    .show_ui(ui, |ui| {
                        for (i, p) in pals.iter().enumerate() {
                            ui.selectable_value(&mut self.op.paleta, i, p.nombre);
                        }
                    });
                ui.label("Píxeles");
                for g in [16u32, 24, 32, 48] {
                    ui.selectable_value(&mut self.op.cuadricula, g, g.to_string());
                }
                ui.checkbox(&mut self.op.contorno, "Contorno");
            });
            if let Some(p) = pals.get(self.op.paleta) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for c in &p.colores {
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(r, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
                    }
                });
            }
        }
        if antes != (self.fuente, self.op, self.pixelar_propia) {
            self.sucio = true;
        }
    }
}

// ---------------------------------------------------------------- aplicación

pub struct Capturas {
    pub carpeta: PathBuf,
    paso: usize,
    espera: u32,
    pedida: bool,
}

impl Capturas {
    pub fn new(carpeta: PathBuf) -> Self {
        Self {
            carpeta,
            paso: 0,
            espera: 0,
            pedida: false,
        }
    }
}

const ESCENAS: &[(&str, ())] = &[
    ("apps-bosque", ()),
    ("apps-neon", ()),
    ("apps-atardecer", ()),
    ("cursores", ()),
    ("carpetas", ()),
    ("tipos", ()),
];

#[derive(Clone, Copy, PartialEq)]
enum Pagina {
    Apps,
    Cursores,
    Carpetas,
    Tipos,
    Cambios,
}

#[derive(Clone, Copy, PartialEq)]
enum SelCarpeta {
    Usuario(usize),
    Sistema(usize),
}

pub struct App {
    pagina: Pagina,
    h: Historial,
    pals: Vec<Paleta>,
    admin: bool,
    aviso: Option<(String, bool)>,
    mini: Miniaturas,

    apps: Vec<GrupoApp>,
    filtro: String,
    app_sel: Option<usize>,
    ed_app: Editor,

    cur_sel: usize,
    ed_cur: Editor,
    cur_punto_original: (f32, f32),
    cur_punto: usize,
    tex_cur_archivo: Option<(PathBuf, TextureHandle)>,

    carpetas: Vec<(String, PathBuf)>,
    carp_sel: SelCarpeta,
    ed_carp: Editor,

    tipos: Vec<String>,
    tipo_sel: usize,
    tipo_nuevo: String,
    ed_tipo: Editor,

    confirmar_todo: bool,
    tienda_escritorio: bool,
    tienda_inicio: bool,
    tex_donar: Option<[TextureHandle; 2]>,
    lote_solo_escritorio: bool,
    /// Modo `--capturas <carpeta>`: recorre las páginas y guarda una imagen de cada una.
    pub capturas: Option<Capturas>,
    tex_moneda: Option<TextureHandle>,
}

const PUNTOS: &[(&str, (f32, f32))] = &[
    ("Arriba a la izquierda", (0.0, 0.0)),
    ("Arriba al centro", (0.5, 0.0)),
    ("Centro", (0.5, 0.5)),
];

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        let ctx = &cc.egui_ctx;
        let mut v = egui::Visuals::dark();
        v.selection.bg_fill = Color32::from_rgb(15, 157, 138);
        v.hyperlink_color = ACENTO;
        v.panel_fill = Color32::from_rgb(14, 22, 30);
        v.window_fill = Color32::from_rgb(14, 22, 30);
        v.extreme_bg_color = Color32::from_rgb(9, 15, 22);
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
        });
        let mut tipos: Vec<String> = catalogo::TIPOS.iter().map(|s| s.to_string()).collect();
        let h = Historial::cargar();
        for c in &h.cambios {
            if let Some(ext) = c.id.strip_prefix("tipo|") {
                if !tipos.iter().any(|t| t == ext) {
                    tipos.push(ext.to_string());
                }
            }
        }
        let mut carpetas = catalogo::carpetas_usuario();
        for c in &h.cambios {
            if let Some(p) = c.id.strip_prefix("carpeta|") {
                if !carpetas
                    .iter()
                    .any(|(_, r)| r.to_string_lossy().to_lowercase() == p)
                {
                    carpetas.push((c.titulo.clone(), PathBuf::from(p)));
                }
            }
        }
        Self {
            pagina: Pagina::Apps,
            h,
            pals: pixel::paletas(),
            admin: win::es_administrador(),
            aviso: None,
            mini: Miniaturas::new(ctx),
            apps: catalogo::buscar_apps(),
            filtro: String::new(),
            app_sel: None,
            ed_app: Editor::new(),
            cur_sel: 0,
            ed_cur: Editor::para_cursor(),
            cur_punto_original: (0.0, 0.0),
            cur_punto: 0,
            tex_cur_archivo: None,
            carpetas,
            carp_sel: SelCarpeta::Usuario(0),
            ed_carp: Editor::new(),
            tipos,
            tipo_sel: 0,
            tipo_nuevo: String::new(),
            ed_tipo: Editor::new(),
            confirmar_todo: false,
            tienda_escritorio: true,
            tienda_inicio: true,
            tex_donar: None,
            lote_solo_escritorio: true,
            capturas: None,
            tex_moneda: None,
        }
    }

    fn ok(&mut self, m: impl Into<String>) {
        self.aviso = Some((m.into(), false));
    }
    fn error(&mut self, m: impl Into<String>) {
        self.aviso = Some((m.into(), true));
    }
    fn resultado(&mut self, r: Result<(), String>, bien: &str) {
        match r {
            Ok(()) => self.ok(bien),
            Err(e) => self.error(e),
        }
    }

    /// Prepara cada escena, espera a que carguen las miniaturas y guarda la ventana como PNG.
    fn paso_capturas(&mut self, ctx: &egui::Context) {
        let Some(mut c) = self.capturas.take() else {
            return;
        };
        ctx.request_repaint();
        // ¿llegó la imagen pedida?
        let llegada = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(img) = llegada {
            let [w, h] = img.size;
            let bytes: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
            if let Some(rgba) = RgbaImage::from_raw(w as u32, h as u32, bytes) {
                let nombre = ESCENAS.get(c.paso).map(|e| e.0).unwrap_or("captura");
                let _ = rgba.save(c.carpeta.join(format!("{nombre}.png")));
            }
            c.paso += 1;
            c.espera = 0;
            c.pedida = false;
        }
        if c.paso >= ESCENAS.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if c.espera == 0 {
            self.escena(ESCENAS[c.paso].0);
        }
        c.espera += 1;
        if c.espera > 90 && !c.pedida {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            c.pedida = true;
        }
        self.capturas = Some(c);
    }

    /// En las capturas para publicar no se muestran rutas del equipo, solo el nombre.
    fn ruta_visible(&self, p: &std::path::Path) -> String {
        if self.capturas.is_some() {
            p.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        } else {
            p.display().to_string()
        }
    }

    fn escena(&mut self, nombre: &str) {
        let buscar = |apps: &[GrupoApp], n: &str| {
            apps.iter()
                .position(|g| g.nombre.eq_ignore_ascii_case(n) && !g.accesos.is_empty())
        };
        match nombre {
            "apps-bosque" | "apps-neon" | "apps-atardecer" => {
                self.pagina = Pagina::Apps;
                self.app_sel = [
                    "Visual Studio Code",
                    "Google Chrome",
                    "Blender 5.3.1.0",
                    "Krita (x64)",
                ]
                .iter()
                .find_map(|n| buscar(&self.apps, n))
                .or(Some(0));
                self.ed_app.recargar();
                self.ed_app.op.paleta = match nombre {
                    "apps-neon" => 4,
                    "apps-atardecer" => 3,
                    _ => 0,
                };
                self.ed_app.sucio = true;
            }
            "cursores" => {
                self.pagina = Pagina::Cursores;
                self.cur_sel = 0;
                self.ed_cur.op.paleta = 1;
                self.ed_cur.sucio = true;
            }
            "carpetas" => {
                self.pagina = Pagina::Carpetas;
                self.carp_sel = SelCarpeta::Usuario(1);
                self.ed_carp.op.paleta = 3;
                self.ed_carp.sucio = true;
            }
            "tipos" => {
                self.pagina = Pagina::Tipos;
                self.tipo_sel = 0;
                self.ed_tipo.op.paleta = 2;
                self.ed_tipo.sucio = true;
            }
            _ => {}
        }
    }

    /// Botón «Donar» en pixel art (se ilumina al pasar el ratón).
    fn boton_donar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let [normal, encima] = self
            .tex_donar
            .get_or_insert_with(|| {
                [
                    textura(&ctx, "donar", &donar::sprite(false), true),
                    textura(&ctx, "donar2", &donar::sprite(true), true),
                ]
            })
            .clone();
        let tam = egui::vec2(46.0 * 3.0, 15.0 * 3.0);
        let (rect, resp) = ui.allocate_exact_size(tam, egui::Sense::click());
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Donar con PayPal");
        let (t, dy) = if resp.is_pointer_button_down_on() {
            (&encima, 3.0)
        } else if resp.hovered() {
            (&encima, -1.0)
        } else {
            (&normal, 0.0)
        };
        egui::Image::new(t).paint_at(ui, rect.translate(egui::vec2(0.0, dy)));
        if resp.clicked() {
            match donar::abrir() {
                Ok(()) => self.ok("Gracias por tu apoyo ♥"),
                Err(e) => self.error(e),
            }
        }
    }

    fn boton_admin(&mut self, ui: &mut egui::Ui) {
        if !self.admin && ui.button("Abrir como administrador").clicked() {
            if win::abrir_como_administrador() {
                std::process::exit(0);
            } else {
                self.error("No se pudo abrir como administrador.");
            }
        }
    }

    // ------------------------------------------------------------ Apps

    fn pagina_apps(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::left("lista_apps")
            .resizable(true)
            .default_width(320.0)
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.filtro)
                            .hint_text("Buscar app…")
                            .desired_width(200.0),
                    );
                    if ui.button("Actualizar").clicked() {
                        self.apps = catalogo::buscar_apps();
                        self.mini.olvidar_prefijo("app|");
                        self.app_sel = None;
                    }
                });
                ui.label(
                    RichText::new(format!("{} apps encontradas", self.apps.len()))
                        .small()
                        .weak(),
                );
                ui.separator();
                let f = self.filtro.to_lowercase();
                let filas: Vec<(usize, String, String, String, bool)> = self
                    .apps
                    .iter()
                    .enumerate()
                    .filter(|(_, g)| f.is_empty() || g.nombre.to_lowercase().contains(&f))
                    .map(|(i, g)| {
                        let mut lugares: Vec<&str> =
                            g.accesos.iter().map(|a| a.lugar.nombre()).collect();
                        lugares.dedup();
                        if g.tienda.is_some() {
                            lugares.push("Microsoft Store");
                        }
                        (
                            i,
                            g.nombre.clone(),
                            lugares.join(" · "),
                            g.nombre_shell(),
                            acc::app_cambiada(&self.h, g),
                        )
                    })
                    .collect();
                egui::ScrollArea::vertical()
                    .id_salt("scroll_apps")
                    .show_rows(ui, 40.0, filas.len(), |ui, rango| {
                        for (i, nombre, lugares, ruta, cambiada) in &filas[rango] {
                            ui.horizontal(|ui| {
                                let t = self
                                    .mini
                                    .ver(&format!("app|{i}"), || Pedido::Shell(ruta.clone()));
                                miniatura(ui, t, 30.0);
                                let sel = self.app_sel == Some(*i);
                                let mut txt = RichText::new(nombre);
                                if *cambiada {
                                    txt = txt.color(ACENTO);
                                }
                                ui.vertical(|ui| {
                                    if ui.selectable_label(sel, txt).clicked() {
                                        self.app_sel = Some(*i);
                                    }
                                    ui.label(RichText::new(lugares).small().weak());
                                });
                            });
                        }
                    });
            });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let Some(i) = self.app_sel.filter(|i| *i < self.apps.len()) else {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.heading("Elige una app de la lista");
                    ui.label("Su icono cambiará en el escritorio, el menú Inicio y la barra de tareas a la vez.");
                });
                self.lote_apps(ui);
                return;
            };
            let g = self.apps[i].clone();
            let h = &self.h;
            self.ed_app.preparar(&g.clave, || acc::imagen_original_grupo(h, &g, 256));
            self.ed_app.recalcular(ui.ctx(), &self.pals);

            ui.heading(&g.nombre);
            if g.tienda.is_some() {
                ui.label(RichText::new("App de Microsoft Store").small().color(ACENTO));
            }
            for a in &g.accesos {
                let mut t = RichText::new(format!("{}  —  {}", a.lugar.nombre(), self.ruta_visible(&a.ruta))).small().weak();
                if self.h.tiene(&acc::id_acceso(&a.ruta)) {
                    t = t.color(ACENTO);
                }
                ui.label(t);
            }
            if g.accesos.iter().any(|a| a.lugar.compartido()) && !self.admin {
                ui.horizontal(|ui| {
                    ui.colored_label(ROJO, "Algunos accesos son de todos los usuarios y necesitan administrador.");
                    self.boton_admin(ui);
                });
            }
            ui.add_space(6.0);
            self.ed_app.vistas(ui, "Original", None);
            ui.add_space(4.0);
            self.ed_app.controles(ui, &self.pals, false);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let listo = self.ed_app.resultado.is_some();
                if ui.add_enabled(listo && !g.accesos.is_empty(), egui::Button::new(RichText::new("Aplicar en todos sus accesos").strong())).clicked() {
                    let img = self.ed_app.resultado.clone().unwrap();
                    let r = acc::aplicar_icono_app(&mut self.h, &g, &img, self.ed_app.nitido());
                    let fallos: Vec<String> = r.iter().filter_map(|(l, r)| r.as_ref().err().map(|e| format!("{l}: {e}"))).collect();
                    if fallos.is_empty() {
                        self.ok(format!("Icono aplicado en {} accesos de {}.", r.len(), g.nombre));
                    } else {
                        self.error(format!("Aplicado con avisos:\n{}", fallos.join("\n")));
                    }
                    self.mini.olvidar(&format!("app|{i}"));
                }
                let cambiada = acc::app_cambiada(&self.h, &g);
                if ui.add_enabled(cambiada, egui::Button::new("Restaurar original")).clicked() {
                    let e = acc::restaurar_app(&mut self.h, &g);
                    if e.is_empty() {
                        self.ok(format!("{} vuelve a tener su icono original.", g.nombre));
                    } else {
                        self.error(e.join("\n"));
                    }
                    self.mini.olvidar(&format!("app|{i}"));
                    self.ed_app.recargar();
                }
                if ui.add_enabled(listo, egui::Button::new("Guardar .ico…")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Icono", &["ico"]).set_file_name(format!("{}.ico", g.nombre)).save_file() {
                        let r = pixel::escribir_ico(&p, self.ed_app.resultado.as_ref().unwrap(), self.ed_app.nitido()).map_err(|e| e.to_string());
                        self.resultado(r, "Icono guardado.");
                    }
                }
            });
            if g.tienda.is_some() {
                ui.add_space(8.0);
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.label(RichText::new("Acceso propio para esta app de la Store").strong());
                    ui.label(
                        RichText::new(
                            "Windows no deja cambiar el icono de una app de la Store, pero sí crear un acceso suyo con tu icono. \
                             Fíjalo en Inicio o en la barra desde ahí. Con la app abierta, la barra mostrará su icono original.",
                        )
                        .small()
                        .weak(),
                    );
                    let falta_esc = !g.tiene_lugar(catalogo::Lugar::Escritorio);
                    let falta_ini = !g.tiene_lugar(catalogo::Lugar::Inicio);
                    ui.horizontal(|ui| {
                        ui.add_enabled(falta_esc, egui::Checkbox::new(&mut self.tienda_escritorio, "En el escritorio"));
                        ui.add_enabled(falta_ini, egui::Checkbox::new(&mut self.tienda_inicio, "En Inicio (carpeta Personalizador)"));
                    });
                    let puede = self.ed_app.resultado.is_some()
                        && ((falta_esc && self.tienda_escritorio) || (falta_ini && self.tienda_inicio));
                    if ui.add_enabled(puede, egui::Button::new(RichText::new("Crear acceso con este icono").strong())).clicked() {
                        let img = self.ed_app.resultado.clone().unwrap();
                        let r = acc::crear_accesos_tienda(&mut self.h, &g, &img, self.ed_app.nitido(), self.tienda_escritorio, self.tienda_inicio);
                        let fallos: Vec<String> = r.iter().filter_map(|(l, r)| r.as_ref().err().map(|e| format!("{l}: {e}"))).collect();
                        let hechos: Vec<&str> = r.iter().filter(|(_, r)| r.is_ok()).map(|(l, _)| l.as_str()).collect();
                        self.apps = catalogo::buscar_apps();
                        self.mini.olvidar_prefijo("app|");
                        self.app_sel = self.apps.iter().position(|x| x.nombre.eq_ignore_ascii_case(&g.nombre));
                        self.ed_app.recargar();
                        if fallos.is_empty() {
                            self.ok(format!("Acceso de {} creado en: {}.", g.nombre, hechos.join(" y ")));
                        } else {
                            self.error(fallos.join("\n"));
                        }
                    }
                });
            }
            ui.add_space(10.0);
            ui.label(
                RichText::new(
                    "Si la barra de tareas sigue mostrando el icono anterior, ve a Cambios › Reiniciar Explorador. \
                     Las ventanas de programas que no están anclados usan el icono del propio programa.",
                )
                .small()
                .weak(),
            );
            ui.separator();
            self.lote_apps(ui);
        });
    }

    /// Accesos del grupo que entran en el lote según dónde se quiere aplicar.
    fn accesos_lote(&self, g: &GrupoApp) -> GrupoApp {
        let mut g = g.clone();
        if self.lote_solo_escritorio {
            let admin = self.admin;
            g.accesos.retain(|a| {
                a.lugar == Lugar::Escritorio || (admin && a.lugar == Lugar::EscritorioPublico)
            });
        }
        g
    }

    fn lote_apps(&mut self, ui: &mut egui::Ui) {
        ui.collapsing("Aplicar pixel art a varias apps a la vez", |ui| {
            ui.label("Usa la paleta y el tamaño elegidos arriba. Cada app se puede restaurar después, una a una o todas desde Cambios.");
            ui.horizontal(|ui| {
                ui.label("Dónde:");
                ui.radio_value(&mut self.lote_solo_escritorio, true, "Solo el escritorio");
                ui.radio_value(&mut self.lote_solo_escritorio, false, "Todo (escritorio, Inicio y barra)");
            });
            if self.lote_solo_escritorio && !self.admin {
                ui.label(RichText::new("Los accesos del escritorio compartido (de todos los usuarios) necesitan administrador y se saltan.").small().weak());
            }
            let grupos: Vec<GrupoApp> = self.apps.iter().map(|g| self.accesos_lote(g)).filter(|g| !g.accesos.is_empty()).collect();
            let n_accesos: usize = grupos.iter().map(|g| g.accesos.len()).sum();
            let texto = if self.lote_solo_escritorio {
                format!("Convertir los {n_accesos} accesos del escritorio")
            } else {
                format!("Convertir las {} apps ({n_accesos} accesos)", grupos.len())
            };
            ui.horizontal(|ui| {
                if ui.add_enabled(n_accesos > 0, egui::Button::new(RichText::new(texto).strong())).clicked() {
                    let mut hechas = 0;
                    let mut fallos = vec![];
                    for g in &grupos {
                        let Some(orig) = acc::imagen_original_acceso(&self.h, &g.accesos[0].ruta, 256) else { continue };
                        let img = pixel::pixelar(&pixel::recortar(&orig), &self.ed_app.op, &self.pals);
                        for (l, r) in acc::aplicar_icono_app(&mut self.h, g, &img, true) {
                            match r {
                                Ok(()) => hechas += 1,
                                Err(e) => fallos.push(format!("{} ({l}): {e}", g.nombre)),
                            }
                        }
                    }
                    self.mini.olvidar_prefijo("app|");
                    self.ed_app.recargar();
                    if fallos.is_empty() {
                        self.ok(format!("Listo: {hechas} accesos convertidos."));
                    } else {
                        self.error(format!("{hechas} accesos convertidos. No se pudieron {}:\n{}", fallos.len(), fallos.into_iter().take(8).collect::<Vec<_>>().join("\n")));
                    }
                }
                let cambiados: Vec<GrupoApp> = grupos.iter().filter(|g| acc::app_cambiada(&self.h, g)).cloned().collect();
                let txt = if self.lote_solo_escritorio { "Restaurar los del escritorio" } else { "Restaurar todas" };
                if ui.add_enabled(!cambiados.is_empty(), egui::Button::new(txt)).clicked() {
                    let mut errores = vec![];
                    for g in &cambiados {
                        errores.extend(acc::restaurar_app(&mut self.h, g).into_iter().map(|e| format!("{}: {e}", g.nombre)));
                    }
                    self.mini.olvidar_prefijo("app|");
                    self.ed_app.recargar();
                    if errores.is_empty() {
                        self.ok(format!("{} apps vuelven a su icono original.", cambiados.len()));
                    } else {
                        self.error(errores.into_iter().take(8).collect::<Vec<_>>().join("\n"));
                    }
                }
            });
        });
    }

    // ------------------------------------------------------------ Cursores

    fn pagina_cursores(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::left("lista_cursores")
            .resizable(false)
            .exact_width(290.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("scroll_cur")
                    .show(ui, |ui| {
                        for (i, r) in ROLES.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let archivo = catalogo::cursor_actual(r.id);
                                let t = self.mini.ver(&format!("cur|{}", r.id), || {
                                    Pedido::Cursor(archivo, r.id.to_string())
                                });
                                miniatura(ui, t, 32.0);
                                let mut txt = RichText::new(r.nombre);
                                if self.h.tiene(&acc::id_cursor(r.id)) {
                                    txt = txt.color(ACENTO);
                                }
                                if ui.selectable_label(self.cur_sel == i, txt).clicked() {
                                    self.cur_sel = i;
                                }
                            });
                        }
                    });
            });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            let rol = &ROLES[self.cur_sel];
            let original = acc::cursor_original(&self.h, rol.id);
            let clave = format!("cur|{}", rol.id);
            let nuevo = self.ed_cur.clave != clave;
            let mut punto = (0.0, 0.0);
            self.ed_cur.preparar(&clave, || {
                win::imagen_cursor(&original, rol.id, 64).map(|(i, p)| {
                    punto = p;
                    i
                })
            });
            if nuevo {
                self.cur_punto_original = punto;
                self.cur_punto = PUNTOS
                    .iter()
                    .position(|(_, p)| *p == rol.punto)
                    .unwrap_or(0);
            }
            self.ed_cur.recalcular(ui.ctx(), &self.pals);

            ui.heading(rol.nombre);
            ui.label(
                RichText::new(if original.is_empty() {
                    "Original: cursor integrado de Windows".to_string()
                } else {
                    format!(
                        "Original: {}",
                        self.ruta_visible(std::path::Path::new(&original))
                    )
                })
                .small()
                .weak(),
            );
            let extra = match &self.ed_cur.archivo_cursor {
                Some(p) => {
                    if self
                        .tex_cur_archivo
                        .as_ref()
                        .map(|(q, _)| q != p)
                        .unwrap_or(true)
                    {
                        self.tex_cur_archivo = win::imagen_cursor(&p.to_string_lossy(), rol.id, 64)
                            .map(|(i, _)| (p.clone(), textura(ui.ctx(), "cur_archivo", &i, true)));
                    }
                    self.tex_cur_archivo.as_ref().map(|(_, t)| t.clone())
                }
                None => None,
            };
            self.ed_cur.vistas(ui, "Original", extra.as_ref());
            self.ed_cur.controles(ui, &self.pals, true);
            if self.ed_cur.fuente == Fuente::Imagen && self.ed_cur.archivo_cursor.is_none() {
                ui.horizontal(|ui| {
                    ui.label("Punto que hace clic");
                    egui::ComboBox::from_id_salt("punto")
                        .selected_text(PUNTOS[self.cur_punto].0)
                        .show_ui(ui, |ui| {
                            for (i, (n, _)) in PUNTOS.iter().enumerate() {
                                ui.selectable_value(&mut self.cur_punto, i, *n);
                            }
                        });
                });
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let listo = self.ed_cur.resultado.is_some() || self.ed_cur.archivo_cursor.is_some();
                if ui
                    .add_enabled(
                        listo,
                        egui::Button::new(RichText::new("Aplicar cursor").strong()),
                    )
                    .clicked()
                {
                    let r = if let Some(f) = self.ed_cur.archivo_cursor.clone() {
                        acc::aplicar_cursor(
                            &mut self.h,
                            rol.id,
                            rol.nombre,
                            FuenteCursor::Archivo(&f),
                        )
                    } else {
                        let img = self.ed_cur.resultado.clone().unwrap();
                        let p = if self.ed_cur.fuente == Fuente::Original {
                            self.cur_punto_original
                        } else {
                            PUNTOS[self.cur_punto].1
                        };
                        acc::aplicar_cursor(
                            &mut self.h,
                            rol.id,
                            rol.nombre,
                            FuenteCursor::Imagen {
                                img: &img,
                                punto: p,
                                nitido: self.ed_cur.nitido(),
                            },
                        )
                    };
                    self.resultado(
                        r,
                        "Cursor aplicado. Ya lo deberías ver al pasar por encima.",
                    );
                    self.mini.olvidar(&format!("cur|{}", rol.id));
                }
                let cambiado = self.h.tiene(&acc::id_cursor(rol.id));
                if ui
                    .add_enabled(cambiado, egui::Button::new("Restaurar original"))
                    .clicked()
                {
                    let r = acc::restaurar_cursor(&mut self.h, rol.id);
                    self.resultado(r, "Cursor original restaurado.");
                    self.mini.olvidar(&format!("cur|{}", rol.id));
                    self.ed_cur.recargar();
                }
            });
            ui.separator();
            ui.collapsing("Pixel art en todos los cursores", |ui| {
                ui.label("Convierte los 17 cursores con la paleta y el tamaño de arriba.");
                if ui.button("Convertir todos los cursores").clicked() {
                    let mut fallos = vec![];
                    for r in ROLES {
                        let orig = acc::cursor_original(&self.h, r.id);
                        let Some((img, p)) = win::imagen_cursor(&orig, r.id, 64) else {
                            continue;
                        };
                        let px = pixel::pixelar(&img, &self.ed_cur.op, &self.pals);
                        if let Err(e) = acc::aplicar_cursor(
                            &mut self.h,
                            r.id,
                            r.nombre,
                            FuenteCursor::Imagen {
                                img: &px,
                                punto: p,
                                nitido: true,
                            },
                        ) {
                            fallos.push(format!("{}: {e}", r.nombre));
                        }
                    }
                    self.mini.olvidar_prefijo("cur|");
                    if fallos.is_empty() {
                        self.ok("Los 17 cursores ahora son pixel art.");
                    } else {
                        self.error(fallos.join("\n"));
                    }
                }
            });
        });
    }

    // ------------------------------------------------------------ Carpetas y sistema

    fn pagina_carpetas(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::left("lista_carpetas")
            .resizable(false)
            .exact_width(290.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("scroll_carp")
                    .show(ui, |ui| {
                        ui.label(RichText::new("Carpetas").strong());
                        for (i, (n, p)) in self.carpetas.clone().iter().enumerate() {
                            ui.horizontal(|ui| {
                                let ruta = p.to_string_lossy().to_string();
                                let t = self
                                    .mini
                                    .ver(&format!("carp|{ruta}"), || Pedido::Shell(ruta.clone()));
                                miniatura(ui, t, 28.0);
                                let mut txt = RichText::new(n);
                                if self.h.tiene(&acc::id_carpeta(p)) {
                                    txt = txt.color(ACENTO);
                                }
                                if ui
                                    .selectable_label(self.carp_sel == SelCarpeta::Usuario(i), txt)
                                    .clicked()
                                {
                                    self.carp_sel = SelCarpeta::Usuario(i);
                                }
                            });
                        }
                        if ui.button("Agregar otra carpeta…").clicked() {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                let n = p
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| p.display().to_string());
                                self.carpetas.push((n, p));
                                self.carp_sel = SelCarpeta::Usuario(self.carpetas.len() - 1);
                            }
                        }
                        ui.add_space(8.0);
                        ui.label(RichText::new("Iconos del sistema").strong());
                        for (i, s) in SISTEMA.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let t = self.mini.ver(&format!("sis|{i}"), || {
                                    Pedido::Shell(format!("::{}", s.clsid))
                                });
                                miniatura(ui, t, 28.0);
                                let mut txt = RichText::new(s.nombre);
                                if self.h.tiene(&acc::id_sistema(s.clsid, s.valor)) {
                                    txt = txt.color(ACENTO);
                                }
                                if ui
                                    .selectable_label(self.carp_sel == SelCarpeta::Sistema(i), txt)
                                    .clicked()
                                {
                                    self.carp_sel = SelCarpeta::Sistema(i);
                                }
                            });
                        }
                    });
            });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            let (clave, titulo, nombre_shell, id, mini) = match self.carp_sel {
                SelCarpeta::Usuario(i) => {
                    let Some((n, p)) = self.carpetas.get(i).cloned() else { return };
                    let r = p.to_string_lossy().to_string();
                    (format!("carp|{r}"), n, r.clone(), acc::id_carpeta(&p), format!("carp|{r}"))
                }
                SelCarpeta::Sistema(i) => {
                    let s = &SISTEMA[i];
                    (format!("sis|{i}"), s.nombre.to_string(), format!("::{}", s.clsid), acc::id_sistema(s.clsid, s.valor), format!("sis|{i}"))
                }
            };
            let h = &self.h;
            self.ed_carp.preparar(&clave, || acc::imagen_original(h, &id, || win::icono_shell(&nombre_shell, 256)));
            self.ed_carp.recalcular(ui.ctx(), &self.pals);
            let cambiado = self.h.tiene(&id);
            ui.heading(&titulo);
            if let SelCarpeta::Usuario(_) = self.carp_sel {
                ui.label(RichText::new(self.ruta_visible(std::path::Path::new(&nombre_shell))).small().weak());
            }
            self.ed_carp.vistas(ui, "Original", None);
            self.ed_carp.controles(ui, &self.pals, false);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let listo = self.ed_carp.resultado.is_some();
                if ui.add_enabled(listo, egui::Button::new(RichText::new("Aplicar icono").strong())).clicked() {
                    let img = self.ed_carp.resultado.clone().unwrap();
                    let nit = self.ed_carp.nitido();
                    let r = match self.carp_sel {
                        SelCarpeta::Usuario(i) => {
                            let (n, p) = self.carpetas[i].clone();
                            acc::aplicar_carpeta(&mut self.h, &n, &p, &img, nit)
                        }
                        SelCarpeta::Sistema(i) => acc::aplicar_sistema(&mut self.h, &SISTEMA[i], &img, nit),
                    };
                    self.resultado(r, "Icono aplicado.");
                    self.mini.olvidar(&mini);
                }
                if ui.add_enabled(cambiado, egui::Button::new("Restaurar original")).clicked() {
                    let r = self.h.restaurar(&id);
                    acc::refrescar_tras(&id);
                    self.resultado(r, "Icono original restaurado.");
                    self.mini.olvidar(&mini);
                    self.ed_carp.recargar();
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Para ver Este equipo, Red o la Papelera en el escritorio: Configuración › Personalización › Temas › Configuración de iconos de escritorio.").small().weak());
        });
    }

    // ------------------------------------------------------------ Tipos de archivo

    fn pagina_tipos(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::left("lista_tipos")
            .resizable(false)
            .exact_width(250.0)
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.tipo_nuevo)
                            .hint_text(".ext")
                            .desired_width(110.0),
                    );
                    if ui.button("Agregar").clicked() {
                        let mut e = self.tipo_nuevo.trim().to_lowercase();
                        if !e.is_empty() {
                            if !e.starts_with('.') {
                                e.insert(0, '.');
                            }
                            if !self.tipos.contains(&e) {
                                self.tipos.push(e.clone());
                            }
                            self.tipo_sel = self.tipos.iter().position(|t| *t == e).unwrap_or(0);
                            self.tipo_nuevo.clear();
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("scroll_tipos")
                    .show(ui, |ui| {
                        for (i, ext) in self.tipos.clone().iter().enumerate() {
                            ui.horizontal(|ui| {
                                let m = acc::muestra(ext).to_string_lossy().to_string();
                                let t = self.mini.ver(&format!("tipo|{ext}"), || Pedido::Shell(m));
                                miniatura(ui, t, 26.0);
                                let mut txt = RichText::new(ext);
                                if self.h.tiene(&acc::id_tipo(ext)) {
                                    txt = txt.color(ACENTO);
                                }
                                if ui.selectable_label(self.tipo_sel == i, txt).clicked() {
                                    self.tipo_sel = i;
                                }
                            });
                        }
                    });
            });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            let Some(ext) = self.tipos.get(self.tipo_sel).cloned() else { return };
            let m = acc::muestra(&ext).to_string_lossy().to_string();
            let id = acc::id_tipo(&ext);
            let h = &self.h;
            self.ed_tipo.preparar(&format!("tipo|{ext}"), || acc::imagen_original(h, &id, || win::icono_shell(&m, 256)));
            self.ed_tipo.recalcular(ui.ctx(), &self.pals);
            let cambiado = self.h.tiene(&id);
            ui.heading(format!("Archivos {ext}"));
            ui.label(RichText::new(format!("Tipo registrado: {}", catalogo::progid(&ext))).small().weak());
            self.ed_tipo.vistas(ui, "Original", None);
            self.ed_tipo.controles(ui, &self.pals, false);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let listo = self.ed_tipo.resultado.is_some();
                if ui.add_enabled(listo, egui::Button::new(RichText::new("Aplicar icono").strong())).clicked() {
                    let img = self.ed_tipo.resultado.clone().unwrap();
                    let r = acc::aplicar_tipo(&mut self.h, &ext, &img, self.ed_tipo.nitido());
                    self.resultado(r, format!("Los archivos {ext} tienen icono nuevo.").as_str());
                    self.mini.olvidar(&format!("tipo|{ext}"));
                }
                if ui.add_enabled(cambiado, egui::Button::new("Restaurar original")).clicked() {
                    let r = self.h.restaurar(&id);
                    acc::refrescar_tras(&id);
                    self.resultado(r, "Icono original restaurado.");
                    self.mini.olvidar(&format!("tipo|{ext}"));
                    self.ed_tipo.recargar();
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Las imágenes y los vídeos muestran una miniatura en el Explorador; el icono se ve en las vistas de lista y detalles. Si cambias la app que abre este tipo, el icono vuelve a ser el de esa app.").small().weak());
        });
    }

    // ------------------------------------------------------------ Cambios

    fn pagina_cambios(&mut self, ui: &mut egui::Ui) {
        ui.heading("Cambios hechos");
        ui.label(RichText::new("Todo lo que cambia el Personalizador queda aquí con su original guardado. Restaurar lo deja exactamente como estaba.").weak());
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let n = self.h.cambios.len();
            if !self.confirmar_todo {
                if ui
                    .add_enabled(
                        n > 0,
                        egui::Button::new(RichText::new(format!("Restaurar todo ({n})")).strong()),
                    )
                    .clicked()
                {
                    self.confirmar_todo = true;
                }
            } else {
                ui.colored_label(ROJO, format!("¿Restaurar los {n} cambios?"));
                if ui
                    .button(RichText::new("Sí, restaurar todo").strong())
                    .clicked()
                {
                    let e = self.h.restaurar_todo();
                    win::refrescar_iconos();
                    win::recargar_cursores();
                    self.mini.tex.clear();
                    self.ed_app.recargar();
                    self.ed_cur.recargar();
                    self.ed_carp.recargar();
                    self.ed_tipo.recargar();
                    self.confirmar_todo = false;
                    if e.is_empty() {
                        self.ok("Todo restaurado.");
                    } else {
                        self.error(e.join("\n"));
                    }
                }
                if ui.button("Cancelar").clicked() {
                    self.confirmar_todo = false;
                }
            }
            if ui.button("Refrescar iconos").clicked() {
                win::refrescar_iconos();
                self.mini.tex.clear();
                self.ok("Iconos refrescados.");
            }
            if ui.button("Reiniciar Explorador").clicked() {
                win::reiniciar_explorador();
                self.ok("Explorador reiniciado.");
            }
            if ui.button("Abrir carpeta de datos").clicked() {
                let d = hist::carpeta_datos();
                let _ = std::fs::create_dir_all(&d);
                win::abrir_en_explorador(&d);
            }
        });
        ui.separator();
        if self.h.cambios.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Todavía no hay cambios. Tu Windows está como lo dejaste.")
                        .weak(),
                )
            });
            return;
        }
        let mut restaurar: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("scroll_cambios")
            .show(ui, |ui| {
                let mut grupos: Vec<&str> =
                    self.h.cambios.iter().map(|c| c.grupo.as_str()).collect();
                grupos.sort();
                grupos.dedup();
                for g in grupos {
                    ui.label(RichText::new(g).strong().color(ACENTO));
                    for c in self.h.cambios.iter().filter(|c| c.grupo == g) {
                        ui.horizontal(|ui| {
                            if ui.small_button("Restaurar").clicked() {
                                restaurar = Some(c.id.clone());
                            }
                            ui.label(&c.titulo);
                        });
                    }
                    ui.add_space(6.0);
                }
            });
        if let Some(id) = restaurar {
            let r = self.h.restaurar(&id);
            acc::refrescar_tras(&id);
            self.mini.tex.clear();
            self.ed_app.recargar();
            self.ed_cur.recargar();
            self.ed_carp.recargar();
            self.ed_tipo.recargar();
            self.resultado(r, "Restaurado.");
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.mini.recibir(ctx);
        self.paso_capturas(ctx);
        if let Some(e) = ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::new("aviso_editor"))) {
            self.error(e);
        }

        egui::TopBottomPanel::top("arriba").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("PERSONALIZADOR")
                        .strong()
                        .size(18.0)
                        .color(ACENTO),
                );
                ui.label(RichText::new("iconos · cursores · carpetas · tipos de archivo").weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.admin {
                        ui.label(RichText::new("Administrador").color(ACENTO));
                    } else {
                        self.boton_admin(ui);
                    }
                    ui.label(
                        RichText::new(format!("{} cambios guardados", self.h.cambios.len())).weak(),
                    );
                });
            });
            ui.add_space(4.0);
        });

        if let Some((m, es_error)) = self.aviso.clone() {
            egui::TopBottomPanel::bottom("aviso").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(if es_error { ROJO } else { ACENTO }, m);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Cerrar").clicked() {
                            self.aviso = None;
                        }
                    });
                });
            });
        }

        egui::SidePanel::left("menu")
            .resizable(false)
            .exact_width(180.0)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                for (p, n) in [
                    (Pagina::Apps, "Apps"),
                    (Pagina::Cursores, "Cursores"),
                    (Pagina::Carpetas, "Carpetas y sistema"),
                    (Pagina::Tipos, "Tipos de archivo"),
                    (Pagina::Cambios, "Cambios"),
                ] {
                    let sel = self.pagina == p;
                    let txt = if sel {
                        RichText::new(n).strong().size(15.0)
                    } else {
                        RichText::new(n).size(15.0)
                    };
                    if ui
                        .add_sized([164.0, 30.0], egui::SelectableLabel::new(sel, txt))
                        .clicked()
                    {
                        self.pagina = p;
                        self.confirmar_todo = false;
                        self.h.recargar();
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    ui.add_space(12.0);
                    self.boton_donar(ui);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(14.0);
                        let m = self
                            .tex_moneda
                            .get_or_insert_with(|| {
                                textura(ui.ctx(), "moneda", &donar::moneda(), true)
                            })
                            .clone();
                        ui.add(egui::Image::new(&m).fit_to_exact_size(egui::vec2(16.0, 16.0)));
                        ui.label(
                            RichText::new("¿Te sirve? Apóyame")
                                .small()
                                .color(Color32::from_rgb(255, 204, 117)),
                        );
                    });
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| match self.pagina {
            Pagina::Apps => self.pagina_apps(ui),
            Pagina::Cursores => self.pagina_cursores(ui),
            Pagina::Carpetas => self.pagina_carpetas(ui),
            Pagina::Tipos => self.pagina_tipos(ui),
            Pagina::Cambios => self.pagina_cambios(ui),
        });
    }
}
