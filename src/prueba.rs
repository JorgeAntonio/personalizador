//! `personalizador.exe --prueba`: comprueba el motor con copias temporales.
//! No toca accesos, carpetas ni ajustes reales; solo una clave de registro de prueba que borra al final.

use crate::acciones as acc;
use crate::catalogo::{self, Acceso, GrupoApp, Lugar};
use crate::historial::{self as hist, Historial};
use crate::pixel;
use crate::win;
use std::path::PathBuf;

struct Informe {
    fallos: usize,
    texto: String,
}

impl Informe {
    fn ver(&mut self, nombre: &str, ok: bool, detalle: impl std::fmt::Display) {
        let l = format!("[{}] {nombre} {detalle}", if ok { " OK " } else { "FALLA" });
        println!("{l}");
        self.texto.push_str(&l);
        self.texto.push('\n');
        if !ok {
            self.fallos += 1;
        }
    }
}

pub fn ejecutar(informe: Option<PathBuf>) -> bool {
    let base = std::env::temp_dir().join(format!("personalizador-prueba-{}", hist::marca()));
    let datos = base.join("datos");
    std::fs::create_dir_all(&datos).unwrap();
    std::env::set_var("PERSONALIZADOR_DATOS", &datos);
    println!("Carpeta de prueba: {}", base.display());
    let mut r = Informe {
        fallos: 0,
        texto: String::new(),
    };

    // --- Búsqueda de apps
    let apps = catalogo::buscar_apps();
    let accesos: usize = apps.iter().map(|g| g.accesos.len()).sum();
    r.ver(
        "buscar apps",
        !apps.is_empty(),
        format!("{} apps, {accesos} accesos", apps.len()),
    );
    let tienda = apps.iter().filter(|g| g.tienda.is_some()).count();
    r.ver("apps de Microsoft Store", tienda > 0, format!("{tienda}"));
    if let Some(g) = apps
        .iter()
        .find(|g| g.tienda.is_some() && g.accesos.is_empty())
    {
        let img = win::icono_shell(&g.nombre_shell(), 64);
        r.ver("icono de app de Store", img.is_some(), &g.nombre);
        // Acceso de prueba en la carpeta temporal (no en el escritorio).
        let lnk = base.join("tienda.lnk");
        let id = g.tienda.clone().unwrap();
        let ico = base.join("tienda.ico");
        let _ = pixel::escribir_ico(
            &ico,
            &img.unwrap_or_else(|| image::RgbaImage::new(64, 64)),
            false,
        );
        let e = win::crear_acceso_tienda(&lnk, &id, &ico.to_string_lossy());
        let info = win::leer_acceso(&lnk).unwrap_or_default();
        r.ver(
            "crear acceso a app de Store con icono propio",
            e.is_ok() && info.icono.ends_with("tienda.ico"),
            format!("{e:?}"),
        );
    }
    let barra = apps
        .iter()
        .flat_map(|g| &g.accesos)
        .filter(|a| a.lugar == Lugar::Barra)
        .count();
    r.ver(
        "accesos de la barra de tareas",
        barra > 0,
        format!("{barra}"),
    );

    // --- Pixel art e .ico
    let Some(g) = apps
        .iter()
        .find(|g| g.accesos.iter().any(|a| !a.info.destino.is_empty()))
    else {
        r.ver("app de muestra", false, "");
        return false;
    };
    let fuente = g
        .accesos
        .iter()
        .find(|a| !a.info.destino.is_empty())
        .unwrap();
    let copia = base.join("muestra.lnk");
    std::fs::copy(&fuente.ruta, &copia).unwrap();
    let bytes_originales = std::fs::read(&copia).unwrap();
    let orig = win::icono_shell(&copia.to_string_lossy(), 256);
    r.ver(
        "extraer icono 256 px",
        orig.is_some(),
        format!("de {}", g.nombre),
    );
    let orig = pixel::recortar(&orig.unwrap_or_else(|| image::RgbaImage::new(256, 256)));
    let _ = orig.save(std::env::temp_dir().join("personalizador-muestra-original.png"));
    let pals = pixel::paletas();
    let _ = pixel::escalar_nitido(
        &pixel::pixelar(&orig, &pixel::OpcionesPixel::default(), &pals),
        256,
    )
    .save(std::env::temp_dir().join("personalizador-muestra-pixel.png"));
    for (i, p) in pals.iter().enumerate() {
        let px = pixel::pixelar(
            &orig,
            &pixel::OpcionesPixel {
                paleta: i,
                cuadricula: 32,
                contorno: true,
            },
            &pals,
        );
        let opacos = px.pixels().filter(|p| p.0[3] > 0).count();
        let fuera = !p.colores.is_empty()
            && px
                .pixels()
                .filter(|q| q.0[3] > 0)
                .any(|q| !p.colores.iter().any(|c| *c == [q.0[0], q.0[1], q.0[2]]));
        r.ver(
            &format!("pixelar con «{}»", p.nombre),
            opacos > 250 && !fuera,
            format!("{opacos} píxeles"),
        );
    }
    let px = pixel::pixelar(&orig, &pixel::OpcionesPixel::default(), &pals);
    let ico = base.join("muestra.ico");
    let e = pixel::escribir_ico(&ico, &px, true);
    let entradas = std::fs::File::open(&ico)
        .ok()
        .and_then(|f| ico::IconDir::read(f).ok())
        .map(|d| d.entries().len())
        .unwrap_or(0);
    r.ver(
        "escribir .ico",
        e.is_ok() && entradas == 10,
        format!("{entradas} tamaños"),
    );

    // --- Aplicar y restaurar en una copia del acceso
    let mut h = Historial::default();
    let grupo = GrupoApp {
        clave: "prueba".into(),
        nombre: "Prueba".into(),
        accesos: vec![Acceso {
            ruta: copia.clone(),
            lugar: Lugar::Escritorio,
            info: fuente.info.clone(),
        }],
        tienda: None,
    };
    let res = acc::aplicar_icono_app(&mut h, &grupo, &px, true);
    let info = win::leer_acceso(&copia).unwrap_or_default();
    let aplicado = res.iter().all(|(_, x)| x.is_ok())
        && info.icono.contains("iconos")
        && h.tiene(&acc::id_acceso(&copia));
    r.ver(
        "aplicar icono a un acceso",
        aplicado,
        format!("→ {}", info.icono),
    );
    r.ver(
        "el acceso conserva su destino",
        info.destino.eq_ignore_ascii_case(&fuente.info.destino),
        &info.destino,
    );
    let orig2 = acc::imagen_original_acceso(&h, &copia, 64);
    r.ver(
        "recuperar imagen original tras el cambio",
        orig2.is_some(),
        "",
    );
    let e = acc::restaurar_app(&mut h, &grupo);
    let igual = std::fs::read(&copia)
        .map(|b| b == bytes_originales)
        .unwrap_or(false);
    r.ver(
        "restaurar acceso byte a byte",
        e.is_empty() && igual && h.cambios.is_empty(),
        "",
    );

    // --- Cursores
    let flecha = win::imagen_cursor("", "Arrow", 64);
    r.ver("leer cursor integrado", flecha.is_some(), "");
    if let Some((img, punto)) = flecha {
        let px = pixel::pixelar(
            &img,
            &pixel::OpcionesPixel {
                paleta: 0,
                cuadricula: 32,
                contorno: true,
            },
            &pals,
        );
        let cur = base.join("flecha.cur");
        let e = pixel::escribir_cur(&cur, &px, punto, true);
        let leido = win::imagen_cursor(&cur.to_string_lossy(), "Arrow", 32);
        r.ver(
            "escribir y volver a leer .cur",
            e.is_ok() && leido.is_some(),
            format!("punto activo {:?}", leido.map(|x| x.1)),
        );
    }
    for rol in catalogo::ROLES {
        let a = catalogo::cursor_actual(rol.id);
        if win::imagen_cursor(&a, rol.id, 32).is_none() {
            r.ver(&format!("leer cursor actual {}", rol.id), false, a);
        }
    }

    // --- Carpeta con desktop.ini
    let carpeta = base.join("Carpeta de prueba");
    std::fs::create_dir_all(&carpeta).unwrap();
    let attr0 = win::atributos(&carpeta).unwrap_or(0);
    let e = acc::aplicar_carpeta(&mut h, "Carpeta de prueba", &carpeta, &px, true);
    let ini = std::fs::read(carpeta.join("desktop.ini")).unwrap_or_default();
    let ini_txt: String = String::from_utf16_lossy(
        &ini.chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect::<Vec<_>>(),
    );
    let attr1 = win::atributos(&carpeta).unwrap_or(0);
    r.ver(
        "icono de carpeta",
        e.is_ok() && ini_txt.contains("IconResource=") && attr1 & 1 == 1,
        format!("{e:?}"),
    );
    let e = h.restaurar(&acc::id_carpeta(&carpeta));
    let limpio = !carpeta.join("desktop.ini").exists() && win::atributos(&carpeta) == Some(attr0);
    r.ver("restaurar carpeta", e.is_ok() && limpio, "");

    // --- Registro (clave de prueba)
    let clave = r"Software\PersonalizadorPrueba\Uno";
    let id = "prueba|registro";
    h.registrar(
        id,
        "Prueba",
        "Registro",
        || vec![hist::capturar_registro(clave, "Valor")],
        vec![],
    );
    let _ = h.guardar();
    let e1 = hist::escribir_texto(clave, "Valor", "%SystemRoot%\\x.ico,0", true);
    let leido = hist::leer_texto(clave, "Valor");
    let e2 = h.restaurar(id);
    let borrado = hist::leer_texto(clave, "Valor").is_none();
    let _ = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .delete_subkey_all(r"Software\PersonalizadorPrueba");
    r.ver(
        "registro: escribir y restaurar",
        e1.is_ok() && leido.is_some() && e2.is_ok() && borrado,
        "",
    );

    // --- Catálogo: tipos, sistema, sonidos
    let pdf = catalogo::progid(".pdf");
    r.ver("tipo de archivo .pdf", !pdf.is_empty(), &pdf);
    let m = acc::muestra(".txt");
    r.ver(
        "icono de tipo .txt",
        win::icono_shell(&m.to_string_lossy(), 48).is_some(),
        "",
    );
    for s in catalogo::SISTEMA {
        r.ver(
            &format!("icono del sistema «{}»", s.nombre),
            win::icono_shell(&format!("::{}", s.clsid), 48).is_some(),
            "",
        );
    }

    // ================= Errores reportados: el original no debe perderse nunca =================
    escenarios(&mut r, &base, &fuente, &bytes_originales, &pals);

    let _ = std::fs::remove_dir_all(&base);
    let fin = format!("\n{} comprobaciones fallidas.", r.fallos);
    println!("{fin}");
    if let Some(f) = informe {
        let _ = std::fs::write(f, format!("{}{fin}\n", r.texto));
    }
    r.fallos == 0
}

/// ¿Se parecen dos iconos? (diferencia media por canal a 32×32)
fn parecidos(a: &image::RgbaImage, b: &image::RgbaImage) -> (bool, f32) {
    let f = image::imageops::FilterType::Triangle;
    let x = image::imageops::resize(&pixel::recortar(a), 32, 32, f);
    let y = image::imageops::resize(&pixel::recortar(b), 32, 32, f);
    let mut d = 0f32;
    for (p, q) in x.pixels().zip(y.pixels()) {
        for i in 0..4 {
            d += (p.0[i] as f32 - q.0[i] as f32).abs();
        }
    }
    let m = d / (32.0 * 32.0 * 4.0);
    (m < 14.0, m)
}

fn vacia(d: &std::path::Path) -> bool {
    std::fs::read_dir(d)
        .map(|mut it| it.next().is_none())
        .unwrap_or(true)
}

/// Simula dos ventanas abiertas a la vez (cada una con su historial en memoria) y
/// aplica dos veces antes de restaurar. Antes de corregirlo, esto perdía el original.
fn escenarios(
    r: &mut Informe,
    base: &std::path::Path,
    fuente: &Acceso,
    bytes_originales: &[u8],
    pals: &[pixel::Paleta],
) {
    let datos = hist::carpeta_datos();
    let op = |p: usize| pixel::OpcionesPixel {
        paleta: p,
        cuadricula: 16,
        contorno: true,
    };

    // ---- App
    let copia = base.join("Escenario.lnk");
    std::fs::write(&copia, bytes_originales).unwrap();
    let antes = win::icono_shell(&copia.to_string_lossy(), 256).unwrap();
    let grupo = GrupoApp {
        clave: "esc".into(),
        nombre: "Escenario".into(),
        accesos: vec![Acceso {
            ruta: copia.clone(),
            lugar: Lugar::Escritorio,
            info: fuente.info.clone(),
        }],
        tienda: None,
    };
    let mut ventana1 = Historial::cargar();
    let mut ventana2 = Historial::cargar(); // abierta antes del primer cambio: no lo conoce
    let a1 = acc::aplicar_icono_app(
        &mut ventana1,
        &grupo,
        &pixel::pixelar(&antes, &op(0), pals),
        true,
    );
    let a2 = acc::aplicar_icono_app(
        &mut ventana2,
        &grupo,
        &pixel::pixelar(&antes, &op(1), pals),
        true,
    );
    let a3 = acc::aplicar_icono_app(
        &mut ventana1,
        &grupo,
        &pixel::pixelar(&antes, &op(2), pals),
        true,
    );
    let ok_aplicar = a1.iter().chain(&a2).chain(&a3).all(|(_, x)| x.is_ok());
    r.ver("app: aplicar 3 veces desde 2 ventanas", ok_aplicar, "");
    let vista = acc::imagen_original_acceso(&ventana2, &copia, 256);
    let (p, d) = vista
        .as_ref()
        .map(|v| parecidos(v, &antes))
        .unwrap_or((false, 999.0));
    r.ver(
        "app: la vista «Original» sigue siendo el original",
        p,
        format!("diferencia {d:.1}"),
    );
    let n = Historial::cargar().cambios.len();
    r.ver(
        "app: un solo registro en el historial",
        n == 1,
        format!("{n}"),
    );
    let e = acc::restaurar_app(&mut ventana1, &grupo);
    let igual = std::fs::read(&copia)
        .map(|b| b == bytes_originales)
        .unwrap_or(false);
    r.ver(
        "app: restaurar devuelve el acceso original exacto",
        e.is_empty() && igual,
        format!("{e:?}"),
    );
    let info = win::leer_acceso(&copia).unwrap_or_default();
    r.ver(
        "app: el acceso no apunta a un icono borrado",
        info.icono.is_empty()
            || std::path::Path::new(info.icono.split(',').next().unwrap_or("")).exists()
            || info.icono.starts_with('%')
            || !info.icono.contains("Personalizador"),
        &info.icono,
    );
    r.ver(
        "app: no quedan archivos sueltos",
        vacia(&datos.join("iconos"))
            && vacia(&datos.join("originales"))
            && vacia(&datos.join("respaldos")),
        "",
    );

    // ---- Carpeta
    let carpeta = base.join("Carpeta escenario");
    std::fs::create_dir_all(&carpeta).unwrap();
    let attr0 = win::atributos(&carpeta).unwrap_or(0);
    let antes = win::icono_shell(&carpeta.to_string_lossy(), 256).unwrap();
    let mut ventana1 = Historial::cargar();
    let mut ventana2 = Historial::cargar();
    let e1 = acc::aplicar_carpeta(
        &mut ventana1,
        "Carpeta escenario",
        &carpeta,
        &pixel::pixelar(&antes, &op(0), pals),
        true,
    );
    let e2 = acc::aplicar_carpeta(
        &mut ventana2,
        "Carpeta escenario",
        &carpeta,
        &pixel::pixelar(&antes, &op(3), pals),
        true,
    );
    r.ver(
        "carpeta: aplicar 2 veces desde 2 ventanas",
        e1.is_ok() && e2.is_ok(),
        format!("{e1:?} {e2:?}"),
    );
    let id = acc::id_carpeta(&carpeta);
    let vista = acc::imagen_original(&ventana1, &id, || None);
    let (p, d) = vista
        .as_ref()
        .map(|v| parecidos(v, &antes))
        .unwrap_or((false, 999.0));
    r.ver(
        "carpeta: la vista «Original» sigue siendo el original",
        p,
        format!("diferencia {d:.1}"),
    );
    let e = ventana2.restaurar(&id);
    let limpio = !carpeta.join("desktop.ini").exists() && win::atributos(&carpeta) == Some(attr0);
    r.ver(
        "carpeta: restaurar la deja como estaba",
        e.is_ok() && limpio,
        format!("{e:?}"),
    );

    // ---- Tipo de archivo inventado (no existe en el equipo)
    let ext = ".pzprueba";
    let reg = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let existia = reg.open_subkey(format!(r"Software\Classes\{ext}")).is_ok();
    let antes = win::icono_shell(&acc::muestra(ext).to_string_lossy(), 256).unwrap();
    let mut ventana1 = Historial::cargar();
    let mut ventana2 = Historial::cargar();
    let e1 = acc::aplicar_tipo(
        &mut ventana1,
        ext,
        &pixel::pixelar(&antes, &op(0), pals),
        true,
    );
    let e2 = acc::aplicar_tipo(
        &mut ventana2,
        ext,
        &pixel::pixelar(&antes, &op(4), pals),
        true,
    );
    r.ver(
        "tipo: aplicar 2 veces desde 2 ventanas",
        e1.is_ok() && e2.is_ok(),
        format!("{e1:?} {e2:?}"),
    );
    let e = ventana1.restaurar(&acc::id_tipo(ext));
    let quedo = reg.open_subkey(format!(r"Software\Classes\{ext}")).is_ok();
    r.ver(
        "tipo: restaurar no deja claves vacías",
        e.is_ok() && (existia || !quedo),
        format!("{e:?}"),
    );
    if !existia {
        let _ = reg.delete_subkey_all(format!(r"Software\Classes\{ext}"));
    }

    // ---- Icono del sistema real («Red»): se restaura al momento
    let s = catalogo::SISTEMA
        .iter()
        .find(|s| s.nombre == "Red")
        .unwrap();
    let clave = catalogo::clave_sistema(s.clsid);
    let valor_antes = hist::leer_texto(&clave, s.valor);
    let clave_existia = reg.open_subkey(&clave).is_ok();
    let antes = win::icono_shell(&format!("::{}", s.clsid), 256).unwrap();
    let mut ventana1 = Historial::cargar();
    let mut ventana2 = Historial::cargar();
    let e1 = acc::aplicar_sistema(
        &mut ventana1,
        s,
        &pixel::pixelar(&antes, &op(0), pals),
        true,
    );
    let e2 = acc::aplicar_sistema(
        &mut ventana2,
        s,
        &pixel::pixelar(&antes, &op(5), pals),
        true,
    );
    r.ver(
        "sistema: aplicar 2 veces desde 2 ventanas",
        e1.is_ok() && e2.is_ok(),
        format!("{e1:?} {e2:?}"),
    );
    let id = acc::id_sistema(s.clsid, s.valor);
    let vista = acc::imagen_original(&ventana2, &id, || None);
    let (p, d) = vista
        .as_ref()
        .map(|v| parecidos(v, &antes))
        .unwrap_or((false, 999.0));
    r.ver(
        "sistema: la vista «Original» sigue siendo el original",
        p,
        format!("diferencia {d:.1}"),
    );
    let e = ventana1.restaurar(&id);
    acc::refrescar_tras(&id);
    let valor_despues = hist::leer_texto(&clave, s.valor);
    let clave_queda = reg.open_subkey(&clave).is_ok();
    r.ver(
        "sistema: restaurar devuelve el valor original",
        e.is_ok() && valor_antes == valor_despues && clave_existia == clave_queda,
        format!("{valor_antes:?} → {valor_despues:?}"),
    );

    // ---- Claves padre que se crearon al aplicar
    let clave = r"Software\PersonalizadorPrueba\A\B";
    let mut h = Historial::cargar();
    let viejos = h.registrar(
        "prueba|padres",
        "Prueba",
        "Padres",
        || vec![hist::capturar_registro(clave, "")],
        vec![],
    );
    let _ = h.guardar();
    let e1 = hist::escribir_texto(clave, "", "x", false);
    let e2 = h.restaurar("prueba|padres");
    let quedo = reg.open_subkey(r"Software\PersonalizadorPrueba\A").is_ok();
    let _ = reg.delete_subkey_all(r"Software\PersonalizadorPrueba");
    r.ver(
        "registro: se borran las claves vacías creadas",
        viejos.is_empty() && e1.is_ok() && e2.is_ok() && !quedo,
        "",
    );

    // ---- Historial dañado: no se pisa
    let hf = datos.join("historial.json");
    let _ = std::fs::write(&hf, b"{ esto no es json");
    let h = Historial::cargar();
    let apartado = std::fs::read_dir(&datos)
        .map(|it| {
            it.flatten()
                .any(|e| e.file_name().to_string_lossy().contains("dañado"))
        })
        .unwrap_or(false);
    r.ver(
        "historial dañado: se aparta en vez de perderse",
        h.cambios.is_empty() && apartado,
        "",
    );
    r.ver(
        "historial final vacío",
        Historial::cargar().cambios.is_empty(),
        "",
    );
}
