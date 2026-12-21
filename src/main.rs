#![windows_subsystem = "windows"]

mod acciones;
mod app;
mod catalogo;
mod donar;
mod historial;
mod idioma;
mod lienzo;
mod pixel;
mod prueba;
mod win;

fn consola() {
    use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn icono_ventana() -> eframe::egui::IconData {
    let grande = pixel::escalar_nitido(&luna(), 128);
    eframe::egui::IconData {
        rgba: grande.into_raw(),
        width: 128,
        height: 128,
    }
}

/// Una luna creciente en pixel art, hecha con la paleta Bosque.
fn luna() -> image::RgbaImage {
    let g = 32u32;
    let mut img = image::RgbaImage::new(g, g);
    for y in 0..g {
        for x in 0..g {
            let (fx, fy) = (x as f32 - 15.5, y as f32 - 15.5);
            let dentro = fx * fx + fy * fy < 13.0 * 13.0;
            let (sx, sy) = (fx - 6.0, fy + 4.0);
            let sombra = sx * sx + sy * sy < 11.0 * 11.0;
            if dentro && !sombra {
                let c = if fx + fy < -6.0 {
                    [147, 239, 191]
                } else {
                    [27, 197, 160]
                };
                img.put_pixel(x, y, image::Rgba([c[0], c[1], c[2], 255]));
            }
        }
    }
    img
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    win::iniciar_com();
    idioma::iniciar();
    // `--idioma es|en` fuerza el idioma solo para esta vez (capturas, pruebas).
    if let Some(i) = args.iter().position(|a| a == "--idioma") {
        if let Some(v) = args.get(i + 1) {
            idioma::forzar(v.eq_ignore_ascii_case("en"));
        }
    }

    if args.iter().any(|a| a == "--prueba") {
        consola();
        let informe = args
            .iter()
            .position(|a| a == "--prueba")
            .and_then(|i| args.get(i + 1))
            .map(std::path::PathBuf::from);
        let ok = prueba::ejecutar(informe);
        std::process::exit(if ok { 0 } else { 1 });
    }
    if let Some(i) = args.iter().position(|a| a == "--exportar-arte") {
        // Guarda el botón «Donar» y el icono de la app como imágenes (para revisarlos o empaquetarlos).
        let d = std::path::PathBuf::from(args.get(i + 1).cloned().unwrap_or_else(|| ".".into()));
        let _ = std::fs::create_dir_all(&d);
        for (texto, nombre) in [("DONAR", "donar"), ("DONATE", "donate")] {
            for (encima, sufijo) in [(false, ""), (true, "-encima")] {
                let b = donar::sprite_con(encima, texto);
                let _ = image::imageops::resize(
                    &b,
                    b.width() * 6,
                    b.height() * 6,
                    image::imageops::FilterType::Nearest,
                )
                .save(d.join(format!("{nombre}{sufijo}.png")));
            }
        }
        let _ = pixel::escribir_ico(&d.join("personalizador.ico"), &luna(), true);
        // Muestras para la portada: iconos genéricos de Windows en distintas paletas.
        let pals = pixel::paletas();
        let docs = win::carpeta_conocida(&windows::Win32::UI::Shell::FOLDERID_Documents)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let txt = acciones::muestra(".txt").to_string_lossy().to_string();
        let muestras = [
            ("carpeta", docs.as_str(), 3usize),
            ("papelera", "::{645FF040-5081-101B-9F08-00AA002F954E}", 0),
            ("equipo", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", 4),
            ("texto", txt.as_str(), 1),
            ("red", "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", 2),
        ];
        for (n, s, p) in muestras {
            if let Some(o) = win::icono_shell(s, 256) {
                let px = pixel::pixelar(
                    &pixel::recortar(&o),
                    &pixel::OpcionesPixel {
                        paleta: p,
                        cuadricula: 32,
                        contorno: true,
                    },
                    &pals,
                );
                let _ = pixel::escalar_nitido(&px, 256).save(d.join(format!("muestra-{n}.png")));
                let _ = pixel::recortar(&o).save(d.join(format!("muestra-{n}-original.png")));
            }
        }
        // La misma carpeta en todas las paletas (para la animación del README).
        if let Some(o) = win::icono_shell(&docs, 256) {
            let o = pixel::recortar(&o);
            for (i, _) in pals.iter().enumerate() {
                let px = pixel::pixelar(
                    &o,
                    &pixel::OpcionesPixel {
                        paleta: i,
                        cuadricula: 32,
                        contorno: true,
                    },
                    &pals,
                );
                let _ = pixel::escalar_nitido(&px, 256).save(d.join(format!("paleta-{i}.png")));
            }
        }
        if let Some((o, _)) = win::imagen_cursor("", "Arrow", 64) {
            let px = pixel::pixelar(
                &o,
                &pixel::OpcionesPixel {
                    paleta: 1,
                    cuadricula: 32,
                    contorno: true,
                },
                &pals,
            );
            let _ = pixel::escalar_nitido(&px, 256).save(d.join("muestra-cursor.png"));
        }
        std::process::exit(0);
    }
    if args.iter().any(|a| a == "--restaurar-todo") {
        consola();
        let mut h = historial::Historial::cargar();
        let n = h.cambios.len();
        let errores = h.restaurar_todo();
        win::refrescar_iconos();
        win::recargar_cursores();
        println!("Restaurados {} de {n} cambios.", n - errores.len().min(n));
        for e in &errores {
            println!("  {e}");
        }
        std::process::exit(if errores.is_empty() { 0 } else { 1 });
    }

    let capturas = args
        .iter()
        .position(|a| a == "--capturas")
        .map(|i| std::path::PathBuf::from(args.get(i + 1).cloned().unwrap_or_else(|| ".".into())));
    if capturas.is_none() && !win::primera_instancia() {
        return;
    }
    let opciones = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Personalizador")
            .with_inner_size([1200.0, 780.0])
            .with_min_inner_size([960.0, 620.0])
            .with_icon(icono_ventana()),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Personalizador",
        opciones,
        Box::new(move |cc| {
            let mut a = app::App::new(cc);
            if let Some(d) = capturas {
                let _ = std::fs::create_dir_all(&d);
                a.capturas = Some(app::Capturas::new(d));
            }
            Ok(Box::new(a))
        }),
    );
}
