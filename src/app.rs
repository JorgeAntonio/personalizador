//! Interfaz del Personalizador (egui).

use crate::acciones::{self as acc, FuenteCursor};
use crate::catalogo::{self, GrupoApp, Lugar, ROLES, SISTEMA};
use crate::donar;
use crate::historial::{self as hist, Historial};
use crate::idioma::{self, t};
use crate::lienzo::Lienzo;
use crate::pixel::{self, OpcionesPixel, Paleta};
use crate::tr;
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
    Dibujo,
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
    /// Dibujo propio hecho con el pincel.
    lienzo: Lienzo,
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
            lienzo: Lienzo::new(32),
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
        self.fuente != Fuente::Imagen || self.pixelar_propia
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
            Fuente::Dibujo => self.lienzo.tiene_dibujo().then(|| self.lienzo.img.clone()),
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

    fn vistas(&mut self, ui: &mut egui::Ui, extra: Option<&TextureHandle>) {
        if self.fuente == Fuente::Dibujo {
            ui.horizontal_top(|ui| {
                if self.lienzo.ui(ui, 288.0) {
                    self.sucio = true;
                }
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Original").strong());
                    match &self.tex_o {
                        Some(tx) => imagen(ui, tx, 64.0),
                        None => {
                            ui.label(RichText::new("—").weak());
                        }
                    }
                    ui.add_space(10.0);
                    ui.label(RichText::new(t("Así se verá", "Preview")).strong());
                    match &self.tex_r {
                        Some(tx) => {
                            imagen(ui, tx, 64.0);
                            ui.horizontal(|ui| {
                                imagen(ui, tx, 32.0);
                                imagen(ui, tx, 16.0);
                            });
                        }
                        None => {
                            ui.label(
                                RichText::new(t(
                                    "Dibuja algo en el lienzo",
                                    "Draw something on the canvas",
                                ))
                                .small()
                                .weak(),
                            );
                        }
                    }
                });
            });
            return;
        }
        ui.horizontal(|ui| {
            for (titulo, t) in [
                ("Original", self.tex_o.as_ref()),
                (t("Nuevo", "New"), self.tex_r.as_ref().or(extra)),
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
            ui.radio_value(
                &mut self.fuente,
                Fuente::Original,
                t("Pixel art del original", "Pixel art from the original"),
            );
            ui.radio_value(&mut self.fuente, Fuente::Dibujo, t("Dibujar", "Draw"));
            ui.radio_value(
                &mut self.fuente,
                Fuente::Imagen,
                if cursor {
                    t("Mi imagen o cursor", "My image or cursor")
                } else {
                    t("Mi imagen", "My image")
                },
            );
        });
        if self.fuente == Fuente::Imagen {
            ui.horizontal(|ui| {
                if ui.button(t("Elegir archivo…", "Choose file…")).clicked() {
                    let mut d =
                        rfd::FileDialog::new().add_filter(t("Imágenes", "Images"), IMAGENES);
                    if cursor {
                        d = rfd::FileDialog::new().add_filter(
                            t("Imágenes y cursores", "Images and cursors"),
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
                    .unwrap_or_else(|| t("Ningún archivo", "No file").into());
                ui.label(RichText::new(nombre).weak());
            });
            if self.archivo_cursor.is_none() {
                ui.checkbox(
                    &mut self.pixelar_propia,
                    t(
                        "Convertirla también a pixel art",
                        "Also turn it into pixel art",
                    ),
                );
            }
        }
        if self.fuente != Fuente::Imagen || (self.pixelar_propia && self.archivo_cursor.is_none()) {
            ui.horizontal(|ui| {
                ui.label(t("Paleta", "Palette"));
                egui::ComboBox::from_id_salt(("paleta", cursor))
                    .selected_text(pals.get(self.op.paleta).map(|p| p.titulo()).unwrap_or(""))
                    .show_ui(ui, |ui| {
                        for (i, p) in pals.iter().enumerate() {
                            ui.selectable_value(&mut self.op.paleta, i, p.titulo());
                        }
                    });
                ui.label(t("Píxeles", "Pixels"));
                for g in [16u32, 24, 32, 48] {
                    ui.selectable_value(&mut self.op.cuadricula, g, g.to_string());
                }
                if self.fuente != Fuente::Dibujo {
                    ui.checkbox(&mut self.op.contorno, t("Contorno", "Outline"));
                }
            });
            if let Some(p) = pals
                .get(self.op.paleta)
                .filter(|_| self.fuente != Fuente::Dibujo)
            {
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
        if self.fuente == Fuente::Dibujo {
            self.lienzo.redimensionar(self.op.cuadricula);
            let colores = pals
                .get(self.op.paleta)
                .map(|p| p.colores.clone())
                .unwrap_or_default();
            if self.lienzo.herramientas(ui, &colores) {
                self.sucio = true;
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        self.original.is_some(),
                        egui::Button::new(t("Partir del original", "Start from the original")),
                    )
                    .on_hover_text(t(
                        "Pasa el icono actual a pixel art en el lienzo para retocarlo",
                        "Puts the current icon on the canvas as pixel art so you can touch it up",
                    ))
                    .clicked()
                {
                    if let Some(img) = self
                        .original
                        .as_ref()
                        .map(|o| pixel::pixelar(o, &self.op, pals))
                    {
                        self.lienzo.cargar(img);
                        self.sucio = true;
                    }
                }
                ui.label(
                    RichText::new(t(
                        "Clic izquierdo dibuja · clic derecho borra",
                        "Left click draws · right click erases",
                    ))
                    .small()
                    .weak(),
                );
            });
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
    ("dibujar", ()),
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

const PUNTOS: &[(&str, &str, (f32, f32))] = &[
    ("Arriba a la izquierda", "Top left", (0.0, 0.0)),
    ("Arriba al centro", "Top center", (0.5, 0.0)),
    ("Centro", "Center", (0.5, 0.5)),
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
            "dibujar" => {
                self.pagina = Pagina::Apps;
                self.ed_app.fuente = Fuente::Dibujo;
                self.ed_app.op.paleta = 0;
                self.ed_app.lienzo.redimensionar(self.ed_app.op.cuadricula);
                let lado = self.ed_app.lienzo.lado();
                let luna = image::imageops::resize(
                    &crate::luna(),
                    lado,
                    lado,
                    image::imageops::FilterType::Nearest,
                );
                self.ed_app.lienzo.cargar(luna);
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

    /// Tras cambiar de idioma: renombra las carpetas conocidas y redibuja el botón Donar.
    fn cambio_idioma(&mut self) {
        let conocidas = catalogo::carpetas_usuario();
        for (n, p) in self.carpetas.iter_mut() {
            if let Some((n2, _)) = conocidas.iter().find(|(_, q)| q == p) {
                *n = n2.clone();
            }
        }
        self.tex_donar = None;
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
        let s = normal.size();
        let tam = egui::vec2(s[0] as f32 * 3.0, s[1] as f32 * 3.0);
        let (rect, resp) = ui.allocate_exact_size(tam, egui::Sense::click());
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(t("Donar con PayPal", "Donate with PayPal"));
        let (tx, dy) = if resp.is_pointer_button_down_on() {
            (&encima, 3.0)
        } else if resp.hovered() {
            (&encima, -1.0)
        } else {
            (&normal, 0.0)
        };
        egui::Image::new(tx).paint_at(ui, rect.translate(egui::vec2(0.0, dy)));
        if resp.clicked() {
            match donar::abrir() {
                Ok(()) => self.ok(t("Gracias por tu apoyo ♥", "Thanks for your support ♥")),
                Err(e) => self.error(e),
            }
        }
    }

    fn boton_admin(&mut self, ui: &mut egui::Ui) {
        if !self.admin
            && ui
                .button(t("Abrir como administrador", "Run as administrator"))
                .clicked()
        {
            if win::abrir_como_administrador() {
                std::process::exit(0);
            } else {
                self.error(t(
                    "No se pudo abrir como administrador.",
                    "Couldn't restart as administrator.",
                ));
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
                            .hint_text(t("Buscar app…", "Search apps…"))
                            .desired_width(200.0),
                    );
                    if ui.button(t("Actualizar", "Refresh")).clicked() {
                        self.apps = catalogo::buscar_apps();
                        self.mini.olvidar_prefijo("app|");
                        self.app_sel = None;
                    }
                });
                ui.label(
                    RichText::new(tr!("{} apps encontradas", "{} apps found", self.apps.len()))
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
                    ui.heading(t("Elige una app de la lista", "Pick an app from the list"));
                    ui.label(t("Su icono cambiará en el escritorio, el menú Inicio y la barra de tareas a la vez.", "Its icon will change on the desktop, the Start menu and the taskbar at once."));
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
                ui.label(RichText::new(t("App de Microsoft Store", "Microsoft Store app")).small().color(ACENTO));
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
                    ui.colored_label(ROJO, t("Algunos accesos son de todos los usuarios y necesitan administrador.", "Some shortcuts belong to all users and need administrator rights."));
                    self.boton_admin(ui);
                });
            }
            ui.add_space(6.0);
            self.ed_app.vistas(ui, None);
            ui.add_space(4.0);
            self.ed_app.controles(ui, &self.pals, false);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let listo = self.ed_app.resultado.is_some();
                if ui.add_enabled(listo && !g.accesos.is_empty(), egui::Button::new(RichText::new(t("Aplicar en todos sus accesos", "Apply to all its shortcuts")).strong())).clicked() {
                    let img = self.ed_app.resultado.clone().unwrap();
                    let r = acc::aplicar_icono_app(&mut self.h, &g, &img, self.ed_app.nitido());
                    let fallos: Vec<String> = r.iter().filter_map(|(l, r)| r.as_ref().err().map(|e| format!("{l}: {e}"))).collect();
                    if fallos.is_empty() {
                        self.ok(tr!("Icono aplicado en {} accesos de {}.", "Icon applied to {} shortcuts of {}.", r.len(), g.nombre));
                    } else {
                        self.error(tr!("Aplicado con avisos:\n{}", "Applied with warnings:\n{}", fallos.join("\n")));
                    }
                    self.mini.olvidar(&format!("app|{i}"));
                }
                let cambiada = acc::app_cambiada(&self.h, &g);
                if ui.add_enabled(cambiada, egui::Button::new(t("Restaurar original", "Restore original"))).clicked() {
                    let e = acc::restaurar_app(&mut self.h, &g);
                    if e.is_empty() {
                        self.ok(tr!("{} vuelve a tener su icono original.", "{} has its original icon back.", g.nombre));
                    } else {
                        self.error(e.join("\n"));
                    }
                    self.mini.olvidar(&format!("app|{i}"));
                    self.ed_app.recargar();
                }
                if ui.add_enabled(listo, egui::Button::new(t("Guardar .ico…", "Save .ico…"))).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter(t("Icono", "Icon"), &["ico"]).set_file_name(format!("{}.ico", g.nombre)).save_file() {
                        let r = pixel::escribir_ico(&p, self.ed_app.resultado.as_ref().unwrap(), self.ed_app.nitido()).map_err(|e| e.to_string());
                        self.resultado(r, t("Icono guardado.", "Icon saved."));
                    }
                }
            });
            if g.tienda.is_some() {
                ui.add_space(8.0);
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.label(RichText::new(t("Acceso propio para esta app de la Store", "Your own shortcut for this Store app")).strong());
                    ui.label(
                        RichText::new(t(
                            "Windows no deja cambiar el icono de una app de la Store, pero sí crear un acceso suyo con tu icono. \
                             Fíjalo en Inicio o en la barra desde ahí. Con la app abierta, la barra mostrará su icono original.",
                            "Windows doesn't let you change a Store app's icon, but you can create a shortcut to it with your icon. \
                             Pin it to Start or the taskbar from there. While the app is open, the taskbar shows its original icon.",
                        ))
                        .small()
                        .weak(),
                    );
                    let falta_esc = !g.tiene_lugar(catalogo::Lugar::Escritorio);
                    let falta_ini = !g.tiene_lugar(catalogo::Lugar::Inicio);
                    ui.horizontal(|ui| {
                        ui.add_enabled(falta_esc, egui::Checkbox::new(&mut self.tienda_escritorio, t("En el escritorio", "On the desktop")));
                        ui.add_enabled(falta_ini, egui::Checkbox::new(&mut self.tienda_inicio, t("En Inicio (carpeta Personalizador)", "In Start (Personalizador folder)")));
                    });
                    let puede = self.ed_app.resultado.is_some()
                        && ((falta_esc && self.tienda_escritorio) || (falta_ini && self.tienda_inicio));
                    if ui.add_enabled(puede, egui::Button::new(RichText::new(t("Crear acceso con este icono", "Create shortcut with this icon")).strong())).clicked() {
                        let img = self.ed_app.resultado.clone().unwrap();
                        let r = acc::crear_accesos_tienda(&mut self.h, &g, &img, self.ed_app.nitido(), self.tienda_escritorio, self.tienda_inicio);
                        let fallos: Vec<String> = r.iter().filter_map(|(l, r)| r.as_ref().err().map(|e| format!("{l}: {e}"))).collect();
                        let hechos: Vec<&str> = r.iter().filter(|(_, r)| r.is_ok()).map(|(l, _)| l.as_str()).collect();
                        self.apps = catalogo::buscar_apps();
                        self.mini.olvidar_prefijo("app|");
                        self.app_sel = self.apps.iter().position(|x| x.nombre.eq_ignore_ascii_case(&g.nombre));
                        self.ed_app.recargar();
                        if fallos.is_empty() {
                            self.ok(tr!("Acceso de {} creado en: {}.", "Shortcut for {} created in: {}.", g.nombre, hechos.join(t(" y ", " and "))));
                        } else {
                            self.error(fallos.join("\n"));
                        }
                    }
                });
            }
            ui.add_space(10.0);
            ui.label(
                RichText::new(t(
                    "Si la barra de tareas sigue mostrando el icono anterior, ve a Cambios › Reiniciar Explorador. \
                     Las ventanas de programas que no están anclados usan el icono del propio programa.",
                    "If the taskbar still shows the old icon, go to Changes › Restart Explorer. \
                     Windows of programs that aren't pinned use the program's own icon.",
                ))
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
        ui.collapsing(t("Aplicar pixel art a varias apps a la vez", "Apply pixel art to many apps at once"), |ui| {
            ui.label(t("Usa la paleta y el tamaño elegidos arriba. Cada app se puede restaurar después, una a una o todas desde Cambios.", "Uses the palette and size chosen above. Each app can be restored later, one by one or all at once from Changes."));
            ui.horizontal(|ui| {
                ui.label(t("Dónde:", "Where:"));
                ui.radio_value(&mut self.lote_solo_escritorio, true, t("Solo el escritorio", "Desktop only"));
                ui.radio_value(&mut self.lote_solo_escritorio, false, t("Todo (escritorio, Inicio y barra)", "Everything (desktop, Start and taskbar)"));
            });
            if self.lote_solo_escritorio && !self.admin {
                ui.label(RichText::new(t("Los accesos del escritorio compartido (de todos los usuarios) necesitan administrador y se saltan.", "Shortcuts on the shared (all users) desktop need administrator rights and are skipped.")).small().weak());
            }
            let grupos: Vec<GrupoApp> = self.apps.iter().map(|g| self.accesos_lote(g)).filter(|g| !g.accesos.is_empty()).collect();
            let n_accesos: usize = grupos.iter().map(|g| g.accesos.len()).sum();
            let texto = if self.lote_solo_escritorio {
                tr!("Convertir los {} accesos del escritorio", "Convert the {} desktop shortcuts", n_accesos)
            } else {
                tr!("Convertir las {} apps ({} accesos)", "Convert the {} apps ({} shortcuts)", grupos.len(), n_accesos)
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
                        self.ok(tr!("Listo: {} accesos convertidos.", "Done: {} shortcuts converted.", hechas));
                    } else {
                        self.error(tr!("{} accesos convertidos. No se pudieron {}:\n{}", "{} shortcuts converted. {} failed:\n{}", hechas, fallos.len(), fallos.into_iter().take(8).collect::<Vec<_>>().join("\n")));
                    }
                }
                let cambiados: Vec<GrupoApp> = grupos.iter().filter(|g| acc::app_cambiada(&self.h, g)).cloned().collect();
                let txt = if self.lote_solo_escritorio { t("Restaurar los del escritorio", "Restore desktop ones") } else { t("Restaurar todas", "Restore all") };
                if ui.add_enabled(!cambiados.is_empty(), egui::Button::new(txt)).clicked() {
                    let mut errores = vec![];
                    for g in &cambiados {
                        errores.extend(acc::restaurar_app(&mut self.h, g).into_iter().map(|e| format!("{}: {e}", g.nombre)));
                    }
                    self.mini.olvidar_prefijo("app|");
                    self.ed_app.recargar();
                    if errores.is_empty() {
                        self.ok(tr!("{} apps vuelven a su icono original.", "{} apps have their original icon back.", cambiados.len()));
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
                                let mut txt = RichText::new(r.titulo());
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
                    .position(|(_, _, p)| *p == rol.punto)
                    .unwrap_or(0);
            }
            self.ed_cur.recalcular(ui.ctx(), &self.pals);

            ui.heading(rol.titulo());
            ui.label(
                RichText::new(if original.is_empty() {
                    t(
                        "Original: cursor integrado de Windows",
                        "Original: built-in Windows cursor",
                    )
                    .to_string()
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
            self.ed_cur.vistas(ui, extra.as_ref());
            self.ed_cur.controles(ui, &self.pals, true);
            if self.ed_cur.fuente != Fuente::Original && self.ed_cur.archivo_cursor.is_none() {
                ui.horizontal(|ui| {
                    ui.label(t("Punto que hace clic", "Click point"));
                    egui::ComboBox::from_id_salt("punto")
                        .selected_text(t(PUNTOS[self.cur_punto].0, PUNTOS[self.cur_punto].1))
                        .show_ui(ui, |ui| {
                            for (i, (es, en, _)) in PUNTOS.iter().enumerate() {
                                ui.selectable_value(&mut self.cur_punto, i, t(es, en));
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
                        egui::Button::new(
                            RichText::new(t("Aplicar cursor", "Apply cursor")).strong(),
                        ),
                    )
                    .clicked()
                {
                    let r = if let Some(f) = self.ed_cur.archivo_cursor.clone() {
                        acc::aplicar_cursor(
                            &mut self.h,
                            rol.id,
                            rol.titulo(),
                            FuenteCursor::Archivo(&f),
                        )
                    } else {
                        let img = self.ed_cur.resultado.clone().unwrap();
                        let p = if self.ed_cur.fuente == Fuente::Original {
                            self.cur_punto_original
                        } else {
                            PUNTOS[self.cur_punto].2
                        };
                        acc::aplicar_cursor(
                            &mut self.h,
                            rol.id,
                            rol.titulo(),
                            FuenteCursor::Imagen {
                                img: &img,
                                punto: p,
                                nitido: self.ed_cur.nitido(),
                            },
                        )
                    };
                    self.resultado(
                        r,
                        t(
                            "Cursor aplicado. Ya lo deberías ver al pasar por encima.",
                            "Cursor applied. You should see it when you hover.",
                        ),
                    );
                    self.mini.olvidar(&format!("cur|{}", rol.id));
                }
                let cambiado = self.h.tiene(&acc::id_cursor(rol.id));
                if ui
                    .add_enabled(
                        cambiado,
                        egui::Button::new(t("Restaurar original", "Restore original")),
                    )
                    .clicked()
                {
                    let r = acc::restaurar_cursor(&mut self.h, rol.id);
                    self.resultado(
                        r,
                        t("Cursor original restaurado.", "Original cursor restored."),
                    );
                    self.mini.olvidar(&format!("cur|{}", rol.id));
                    self.ed_cur.recargar();
                }
            });
            ui.separator();
            ui.collapsing(
                t(
                    "Pixel art en todos los cursores",
                    "Pixel art on every cursor",
                ),
                |ui| {
                    ui.label(t(
                        "Convierte los 17 cursores con la paleta y el tamaño de arriba.",
                        "Converts all 17 cursors with the palette and size above.",
                    ));
                    if ui
                        .button(t("Convertir todos los cursores", "Convert all cursors"))
                        .clicked()
                    {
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
                                r.titulo(),
                                FuenteCursor::Imagen {
                                    img: &px,
                                    punto: p,
                                    nitido: true,
                                },
                            ) {
                                fallos.push(format!("{}: {e}", r.titulo()));
                            }
                        }
                        self.mini.olvidar_prefijo("cur|");
                        if fallos.is_empty() {
                            self.ok(t(
                                "Los 17 cursores ahora son pixel art.",
                                "All 17 cursors are now pixel art.",
                            ));
                        } else {
                            self.error(fallos.join("\n"));
                        }
                    }
                },
            );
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
                        ui.label(RichText::new(t("Carpetas", "Folders")).strong());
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
                        if ui
                            .button(t("Agregar otra carpeta…", "Add another folder…"))
                            .clicked()
                        {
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
                        ui.label(RichText::new(t("Iconos del sistema", "System icons")).strong());
                        for (i, s) in SISTEMA.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let t = self.mini.ver(&format!("sis|{i}"), || {
                                    Pedido::Shell(format!("::{}", s.clsid))
                                });
                                miniatura(ui, t, 28.0);
                                let mut txt = RichText::new(s.titulo());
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
                    (format!("sis|{i}"), s.titulo().to_string(), format!("::{}", s.clsid), acc::id_sistema(s.clsid, s.valor), format!("sis|{i}"))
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
            self.ed_carp.vistas(ui, None);
            self.ed_carp.controles(ui, &self.pals, false);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let listo = self.ed_carp.resultado.is_some();
                if ui.add_enabled(listo, egui::Button::new(RichText::new(t("Aplicar icono", "Apply icon")).strong())).clicked() {
                    let img = self.ed_carp.resultado.clone().unwrap();
                    let nit = self.ed_carp.nitido();
                    let r = match self.carp_sel {
                        SelCarpeta::Usuario(i) => {
                            let (n, p) = self.carpetas[i].clone();
                            acc::aplicar_carpeta(&mut self.h, &n, &p, &img, nit)
                        }
                        SelCarpeta::Sistema(i) => acc::aplicar_sistema(&mut self.h, &SISTEMA[i], &img, nit),
                    };
                    self.resultado(r, t("Icono aplicado.", "Icon applied."));
                    self.mini.olvidar(&mini);
                }
                if ui.add_enabled(cambiado, egui::Button::new(t("Restaurar original", "Restore original"))).clicked() {
                    let r = self.h.restaurar(&id);
                    acc::refrescar_tras(&id);
                    self.resultado(r, t("Icono original restaurado.", "Original icon restored."));
                    self.mini.olvidar(&mini);
                    self.ed_carp.recargar();
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new(t("Para ver Este equipo, Red o la Papelera en el escritorio: Configuración › Personalización › Temas › Configuración de iconos de escritorio.", "To show This PC, Network or the Recycle Bin on the desktop: Settings › Personalization › Themes › Desktop icon settings.")).small().weak());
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
                    if ui.button(t("Agregar", "Add")).clicked() {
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
            ui.heading(tr!("Archivos {}", "{} files", ext));
            ui.label(RichText::new(tr!("Tipo registrado: {}", "Registered type: {}", catalogo::progid(&ext))).small().weak());
            self.ed_tipo.vistas(ui, None);
            self.ed_tipo.controles(ui, &self.pals, false);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let listo = self.ed_tipo.resultado.is_some();
                if ui.add_enabled(listo, egui::Button::new(RichText::new(t("Aplicar icono", "Apply icon")).strong())).clicked() {
                    let img = self.ed_tipo.resultado.clone().unwrap();
                    let r = acc::aplicar_tipo(&mut self.h, &ext, &img, self.ed_tipo.nitido());
                    self.resultado(r, tr!("Los archivos {} tienen icono nuevo.", "{} files have a new icon.", ext).as_str());
                    self.mini.olvidar(&format!("tipo|{ext}"));
                }
                if ui.add_enabled(cambiado, egui::Button::new(t("Restaurar original", "Restore original"))).clicked() {
                    let r = self.h.restaurar(&id);
                    acc::refrescar_tras(&id);
                    self.resultado(r, t("Icono original restaurado.", "Original icon restored."));
                    self.mini.olvidar(&format!("tipo|{ext}"));
                    self.ed_tipo.recargar();
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new(t("Las imágenes y los vídeos muestran una miniatura en el Explorador; el icono se ve en las vistas de lista y detalles. Si cambias la app que abre este tipo, el icono vuelve a ser el de esa app.", "Images and videos show a thumbnail in Explorer; the icon appears in list and details views. If you change the app that opens this type, the icon goes back to that app's.")).small().weak());
        });
    }

    // ------------------------------------------------------------ Cambios

    fn pagina_cambios(&mut self, ui: &mut egui::Ui) {
        ui.heading(t("Cambios hechos", "Changes made"));
        ui.label(RichText::new(t("Todo lo que cambia el Personalizador queda aquí con su original guardado. Restaurar lo deja exactamente como estaba.", "Everything Personalizador changes is listed here with its original saved. Restoring puts it back exactly as it was.")).weak());
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let n = self.h.cambios.len();
            if !self.confirmar_todo {
                if ui
                    .add_enabled(
                        n > 0,
                        egui::Button::new(
                            RichText::new(tr!("Restaurar todo ({})", "Restore everything ({})", n))
                                .strong(),
                        ),
                    )
                    .clicked()
                {
                    self.confirmar_todo = true;
                }
            } else {
                ui.colored_label(
                    ROJO,
                    tr!("¿Restaurar los {} cambios?", "Restore all {} changes?", n),
                );
                if ui
                    .button(
                        RichText::new(t("Sí, restaurar todo", "Yes, restore everything")).strong(),
                    )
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
                        self.ok(t("Todo restaurado.", "Everything restored."));
                    } else {
                        self.error(e.join("\n"));
                    }
                }
                if ui.button(t("Cancelar", "Cancel")).clicked() {
                    self.confirmar_todo = false;
                }
            }
            if ui.button(t("Refrescar iconos", "Refresh icons")).clicked() {
                win::refrescar_iconos();
                self.mini.tex.clear();
                self.ok(t("Iconos refrescados.", "Icons refreshed."));
            }
            if ui
                .button(t("Reiniciar Explorador", "Restart Explorer"))
                .clicked()
            {
                win::reiniciar_explorador();
                self.ok(t("Explorador reiniciado.", "Explorer restarted."));
            }
            if ui
                .button(t("Abrir carpeta de datos", "Open data folder"))
                .clicked()
            {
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
                    RichText::new(t(
                        "Todavía no hay cambios. Tu Windows está como lo dejaste.",
                        "No changes yet. Your Windows is just as you left it.",
                    ))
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
                    ui.label(RichText::new(idioma::grupo(g)).strong().color(ACENTO));
                    for c in self.h.cambios.iter().filter(|c| c.grupo == g) {
                        ui.horizontal(|ui| {
                            if ui.small_button(t("Restaurar", "Restore")).clicked() {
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
            self.resultado(r, t("Restaurado.", "Restored."));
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
                ui.label(
                    RichText::new(t(
                        "iconos · cursores · carpetas · tipos de archivo",
                        "icons · cursors · folders · file types",
                    ))
                    .weak(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut en = idioma::ingles();
                    ui.selectable_value(&mut en, true, "EN")
                        .on_hover_text("English");
                    ui.selectable_value(&mut en, false, "ES")
                        .on_hover_text("Español");
                    if en != idioma::ingles() {
                        idioma::poner(en);
                        self.cambio_idioma();
                    }
                    ui.separator();
                    if self.admin {
                        ui.label(RichText::new(t("Administrador", "Administrator")).color(ACENTO));
                    } else {
                        self.boton_admin(ui);
                    }
                    ui.label(
                        RichText::new(tr!(
                            "{} cambios guardados",
                            "{} saved changes",
                            self.h.cambios.len()
                        ))
                        .weak(),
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
                        if ui.small_button(t("Cerrar", "Close")).clicked() {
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
                    (Pagina::Cursores, t("Cursores", "Cursors")),
                    (
                        Pagina::Carpetas,
                        t("Carpetas y sistema", "Folders & system"),
                    ),
                    (Pagina::Tipos, t("Tipos de archivo", "File types")),
                    (Pagina::Cambios, t("Cambios", "Changes")),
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
                            RichText::new(t("¿Te sirve? Apóyame", "Like it? Support me"))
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
