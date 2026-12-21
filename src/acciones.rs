//! Aplicar y restaurar cada tipo de personalización. Todo pasa por el historial.

use crate::catalogo::{self, GrupoApp};
use crate::historial::{self as hist, carpeta_datos, marca, Historial, Original};
use crate::pixel;
use crate::win;
use image::RgbaImage;
use std::path::{Path, PathBuf};

fn slug(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let t = t.trim_matches('-').to_string();
    if t.is_empty() {
        "x".into()
    } else {
        t.chars().take(40).collect()
    }
}

fn nuevo_archivo(sub: &str, nombre: &str, ext: &str) -> PathBuf {
    let d = carpeta_datos().join(sub);
    let _ = std::fs::create_dir_all(&d);
    d.join(format!("{}-{}.{}", slug(nombre), marca(), ext))
}

/// Aplica un cambio con su registro: si falla y era nuevo, se deshace el registro.
fn con_registro(
    h: &mut Historial,
    id: &str,
    grupo: &str,
    titulo: &str,
    capturar: impl FnOnce() -> Vec<Original>,
    mut creados: Vec<String>,
    vista: impl FnOnce() -> Option<RgbaImage>,
    aplicar: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    // Siempre se parte del historial del disco: así nunca se toma un icono ya
    // cambiado (por otra ventana o una versión anterior) como si fuera el original.
    h.recargar();
    let era_nuevo = !h.tiene(id);
    let png = hist::ruta_vista(id);
    if era_nuevo {
        let _ = std::fs::remove_file(&png);
        if let Some(img) = vista() {
            let _ = std::fs::create_dir_all(png.parent().unwrap());
            let _ = img.save(&png);
        }
    }
    if png.exists() {
        creados.push(png.to_string_lossy().to_string());
    }
    let viejos = h.registrar(id, grupo, titulo, capturar, creados.clone());
    match aplicar() {
        Ok(()) => {
            for v in viejos {
                if !creados.contains(&v) {
                    let _ = std::fs::remove_file(v);
                }
            }
            h.guardar()
        }
        Err(e) => {
            if era_nuevo {
                h.olvidar(id);
            } else if let Some(c) = h.cambios.iter_mut().find(|c| c.id == id) {
                c.creados = viejos;
            }
            let png_s = png.to_string_lossy().to_string();
            for f in creados {
                if era_nuevo || f != png_s {
                    let _ = std::fs::remove_file(f);
                }
            }
            let _ = h.guardar();
            Err(e)
        }
    }
}

// ---------------------------------------------------------------- apps

pub fn id_acceso(ruta: &Path) -> String {
    format!("app|{}", ruta.to_string_lossy().to_lowercase())
}

/// Imagen guardada del icono original de un cambio, o `actual()` si no se ha cambiado.
pub fn imagen_original(
    h: &Historial,
    id: &str,
    actual: impl FnOnce() -> Option<RgbaImage>,
) -> Option<RgbaImage> {
    if h.tiene(id) {
        if let Ok(i) = image::open(hist::ruta_vista(id)) {
            return Some(i.to_rgba8());
        }
    }
    actual()
}

/// Imagen original (antes de cualquier cambio del Personalizador) de un acceso.
pub fn imagen_original_acceso(h: &Historial, ruta: &Path, lado: i32) -> Option<RgbaImage> {
    if h.tiene(&id_acceso(ruta)) {
        if let Ok(i) = image::open(hist::ruta_vista(&id_acceso(ruta))) {
            return Some(i.to_rgba8());
        }
    }
    if let Some(c) = h.get(&id_acceso(ruta)) {
        for o in &c.originales {
            if let Original::Archivo {
                respaldo: Some(r), ..
            } = o
            {
                let tmp = std::env::temp_dir().join("personalizador");
                let _ = std::fs::create_dir_all(&tmp);
                let copia = tmp.join(format!("original-{}.lnk", marca()));
                if std::fs::copy(r, &copia).is_ok() {
                    let img = win::icono_shell(&copia.to_string_lossy(), lado);
                    let _ = std::fs::remove_file(&copia);
                    if img.is_some() {
                        return img;
                    }
                }
            }
        }
    }
    win::icono_shell(&ruta.to_string_lossy(), lado)
}

/// Cambia el icono en todos los accesos del grupo (escritorio, Inicio, barra).
/// Devuelve un mensaje por acceso.
pub fn aplicar_icono_app(
    h: &mut Historial,
    g: &GrupoApp,
    img: &RgbaImage,
    nitido: bool,
) -> Vec<(String, Result<(), String>)> {
    let mut out = vec![];
    for a in &g.accesos {
        let ico = nuevo_archivo("iconos", &g.nombre, "ico");
        let r = pixel::escribir_ico(&ico, img, nitido)
            .map_err(|e| e.to_string())
            .and_then(|_| {
                let ruta = a.ruta.clone();
                let ico_s = ico.to_string_lossy().to_string();
                con_registro(
                    h,
                    &id_acceso(&a.ruta),
                    "Apps",
                    &format!("{} ({})", g.nombre, a.lugar.nombre()),
                    || vec![hist::capturar_archivo(&ruta)],
                    vec![ico_s.clone()],
                    || win::icono_shell(&a.ruta.to_string_lossy(), 256),
                    || win::poner_icono_acceso(&ruta, Some((&ico_s, 0))),
                )
            });
        if r.is_err() {
            let _ = std::fs::remove_file(&ico);
        }
        out.push((a.lugar.nombre().to_string(), r));
    }
    win::refrescar_iconos();
    out
}

/// Imagen original del grupo: la de su primer acceso o, si no tiene, la de la app de la Store.
pub fn imagen_original_grupo(h: &Historial, g: &GrupoApp, lado: i32) -> Option<RgbaImage> {
    match g.accesos.first() {
        Some(a) => imagen_original_acceso(h, &a.ruta, lado),
        None => win::icono_shell(&g.nombre_shell(), lado),
    }
}

fn nombre_archivo(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let t = t.trim().trim_end_matches('.').to_string();
    if t.is_empty() {
        "App".into()
    } else {
        t
    }
}

/// Para apps de Microsoft Store: crea accesos propios con el icono nuevo
/// en el escritorio y/o en Inicio (carpeta «Personalizador»). Restaurar los borra.
pub fn crear_accesos_tienda(
    h: &mut Historial,
    g: &GrupoApp,
    img: &RgbaImage,
    nitido: bool,
    escritorio: bool,
    inicio: bool,
) -> Vec<(String, Result<(), String>)> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs};
    let mut out = vec![];
    let Some(aumid) = g.tienda.clone() else {
        return out;
    };
    let mut destinos = vec![];
    if escritorio && !g.tiene_lugar(catalogo::Lugar::Escritorio) {
        if let Some(d) = win::carpeta_conocida(&FOLDERID_Desktop) {
            destinos.push((
                crate::idioma::t("Escritorio", "Desktop"),
                d.join(format!("{}.lnk", nombre_archivo(&g.nombre))),
            ));
        }
    }
    if inicio && !g.tiene_lugar(catalogo::Lugar::Inicio) {
        if let Some(d) = win::carpeta_conocida(&FOLDERID_Programs) {
            destinos.push((
                crate::idioma::t("Inicio", "Start"),
                d.join("Personalizador")
                    .join(format!("{}.lnk", nombre_archivo(&g.nombre))),
            ));
        }
    }
    for (lugar, ruta) in destinos {
        if ruta.exists() {
            out.push((
                lugar.to_string(),
                Err(crate::tr!(
                    "Ya existe {}",
                    "{} already exists",
                    ruta.display()
                )),
            ));
            continue;
        }
        let ico = nuevo_archivo("iconos", &g.nombre, "ico");
        let r = pixel::escribir_ico(&ico, img, nitido)
            .map_err(|e| e.to_string())
            .and_then(|_| {
                let ico_s = ico.to_string_lossy().to_string();
                let r2 = ruta.clone();
                con_registro(
                    h,
                    &id_acceso(&ruta),
                    "Apps",
                    &crate::tr!(
                        "{} ({}, acceso nuevo)",
                        "{} ({}, new shortcut)",
                        g.nombre,
                        lugar
                    ),
                    || vec![hist::capturar_archivo(&r2)],
                    vec![ico_s.clone()],
                    || None,
                    || win::crear_acceso_tienda(&ruta, &aumid, &ico_s),
                )
            });
        if r.is_err() {
            let _ = std::fs::remove_file(&ico);
        }
        out.push((lugar.to_string(), r));
    }
    win::refrescar_iconos();
    out
}

pub fn restaurar_app(h: &mut Historial, g: &GrupoApp) -> Vec<String> {
    let mut errores = vec![];
    for a in &g.accesos {
        if let Err(e) = h.restaurar(&id_acceso(&a.ruta)) {
            errores.push(format!("{}: {e}", a.lugar.nombre()));
        }
    }
    win::refrescar_iconos();
    errores
}

pub fn app_cambiada(h: &Historial, g: &GrupoApp) -> bool {
    g.accesos.iter().any(|a| h.tiene(&id_acceso(&a.ruta)))
}

// ---------------------------------------------------------------- cursores

pub fn id_cursor(rol: &str) -> String {
    format!("cursor|{rol}")
}

fn texto_de_registro(o: &Original) -> Option<String> {
    if let Original::Registro {
        existia: true,
        datos,
        ..
    } = o
    {
        let w: Vec<u16> = datos
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let n = w.iter().position(|&c| c == 0).unwrap_or(w.len());
        return Some(String::from_utf16_lossy(&w[..n]));
    }
    None
}

/// Archivo de cursor original (antes del Personalizador). Vacío = cursor integrado.
pub fn cursor_original(h: &Historial, rol: &str) -> String {
    if let Some(c) = h.get(&id_cursor(rol)) {
        return c
            .originales
            .first()
            .and_then(texto_de_registro)
            .unwrap_or_default();
    }
    catalogo::cursor_actual(rol)
}

pub enum FuenteCursor<'a> {
    /// Imagen generada (pixel art o imagen propia) con su punto activo.
    Imagen {
        img: &'a RgbaImage,
        punto: (f32, f32),
        nitido: bool,
    },
    /// Un .cur o .ani existente, que se copia tal cual.
    Archivo(&'a Path),
}

pub fn aplicar_cursor(
    h: &mut Historial,
    rol: &str,
    nombre: &str,
    fuente: FuenteCursor,
) -> Result<(), String> {
    let destino = match &fuente {
        FuenteCursor::Imagen { img, punto, nitido } => {
            let p = nuevo_archivo("cursores", rol, "cur");
            pixel::escribir_cur(&p, img, *punto, *nitido).map_err(|e| e.to_string())?;
            p
        }
        FuenteCursor::Archivo(f) => {
            let ext = f
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_else(|| "cur".into());
            let p = nuevo_archivo("cursores", rol, &ext);
            std::fs::copy(f, &p).map_err(|e| e.to_string())?;
            p
        }
    };
    let d = destino.to_string_lossy().to_string();
    let r = con_registro(
        h,
        &id_cursor(rol),
        "Cursores",
        nombre,
        || vec![hist::capturar_registro(catalogo::CLAVE_CURSORES, rol)],
        vec![d.clone()],
        || None,
        || hist::escribir_texto(catalogo::CLAVE_CURSORES, rol, &d, true),
    );
    win::recargar_cursores();
    r
}

pub fn restaurar_cursor(h: &mut Historial, rol: &str) -> Result<(), String> {
    let r = h.restaurar(&id_cursor(rol));
    win::recargar_cursores();
    r
}

// ---------------------------------------------------------------- carpetas

pub fn id_carpeta(ruta: &Path) -> String {
    format!("carpeta|{}", ruta.to_string_lossy().to_lowercase())
}

fn leer_ini(ruta: &Path) -> (String, bool) {
    let Ok(b) = std::fs::read(ruta) else {
        return (String::new(), true);
    };
    if b.len() >= 2 && b[0] == 0xFF && b[1] == 0xFE {
        let w: Vec<u16> = b[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        (String::from_utf16_lossy(&w), true)
    } else {
        (b.iter().map(|&c| c as char).collect(), false)
    }
}

/// Pone `IconResource=` en la sección [.ShellClassInfo] conservando lo demás.
fn ini_con_icono(texto: &str, icono: &str) -> String {
    let mut lineas: Vec<String> = texto.lines().map(|l| l.to_string()).collect();
    lineas.retain(|l| {
        let b = l.trim().to_lowercase();
        !(b.starts_with("iconresource=")
            || b.starts_with("iconfile=")
            || b.starts_with("iconindex="))
    });
    let linea = format!("IconResource={icono},0");
    match lineas
        .iter()
        .position(|l| l.trim().eq_ignore_ascii_case("[.shellclassinfo]"))
    {
        Some(i) => lineas.insert(i + 1, linea),
        None => {
            lineas.insert(0, linea);
            lineas.insert(0, "[.ShellClassInfo]".into());
        }
    }
    let mut s = lineas.join("\r\n");
    s.push_str("\r\n");
    s
}

pub fn aplicar_carpeta(
    h: &mut Historial,
    nombre: &str,
    carpeta: &Path,
    img: &RgbaImage,
    nitido: bool,
) -> Result<(), String> {
    let ico = nuevo_archivo("iconos", nombre, "ico");
    pixel::escribir_ico(&ico, img, nitido).map_err(|e| e.to_string())?;
    let ico_s = ico.to_string_lossy().to_string();
    let ini = carpeta.join("desktop.ini");
    let c2 = carpeta.to_path_buf();
    let ini2 = ini.clone();
    con_registro(
        h,
        &id_carpeta(carpeta),
        "Carpetas",
        nombre,
        || vec![hist::capturar_atributos(&c2), hist::capturar_archivo(&ini2)],
        vec![ico_s.clone()],
        || win::icono_shell(&carpeta.to_string_lossy(), 256),
        || {
            let (texto, unicode) = leer_ini(&ini);
            let nuevo = ini_con_icono(&texto, &ico_s);
            if ini.exists() {
                let _ = win::poner_atributos(&ini, 0x80);
            }
            let bytes: Vec<u8> = if unicode {
                let mut v = vec![0xFF, 0xFE];
                v.extend(nuevo.encode_utf16().flat_map(|c| c.to_le_bytes()));
                v
            } else {
                nuevo
                    .chars()
                    .map(|c| if (c as u32) < 256 { c as u8 } else { b'?' })
                    .collect()
            };
            std::fs::write(&ini, bytes).map_err(|e| e.to_string())?;
            win::poner_atributos(&ini, 0x2 | 0x4)?; // oculto + sistema
            let a = win::atributos(carpeta).unwrap_or(0x10);
            win::poner_atributos(carpeta, a | 0x1)?; // solo lectura: así Windows lee desktop.ini
            win::avisar_carpeta(carpeta);
            Ok(())
        },
    )?;
    win::refrescar_iconos();
    Ok(())
}

// ---------------------------------------------------------------- iconos del sistema

pub fn id_sistema(clsid: &str, valor: &str) -> String {
    format!("sistema|{clsid}|{valor}")
}

pub fn aplicar_sistema(
    h: &mut Historial,
    s: &catalogo::IconoSistema,
    img: &RgbaImage,
    nitido: bool,
) -> Result<(), String> {
    let ico = nuevo_archivo("iconos", s.nombre, "ico");
    pixel::escribir_ico(&ico, img, nitido).map_err(|e| e.to_string())?;
    let ico_s = format!("{},0", ico.to_string_lossy());
    let clave = catalogo::clave_sistema(s.clsid);
    let valor = s.valor;
    let papelera = !valor.is_empty();
    con_registro(
        h,
        &id_sistema(s.clsid, valor),
        "Sistema",
        s.titulo(),
        || {
            let mut v = vec![hist::capturar_registro(&clave, valor)];
            if papelera {
                v.push(hist::capturar_registro(&clave, ""));
            }
            v
        },
        vec![ico.to_string_lossy().to_string()],
        || win::icono_shell(&format!("::{}", s.clsid), 256),
        || {
            hist::escribir_texto(&clave, valor, &ico_s, true)?;
            if papelera {
                // El valor predeterminado refleja el estado actual de la Papelera.
                let estado = if win::papelera_vacia() {
                    "empty"
                } else {
                    "full"
                };
                if let Some(v) = hist::leer_texto(&clave, estado) {
                    hist::escribir_texto(&clave, "", &v, true)?;
                }
            }
            Ok(())
        },
    )?;
    win::refrescar_iconos();
    Ok(())
}

// ---------------------------------------------------------------- tipos de archivo

pub fn id_tipo(ext: &str) -> String {
    format!("tipo|{}", ext.to_lowercase())
}

/// Archivo vacío de muestra para pedirle a Windows el icono de una extensión.
pub fn muestra(ext: &str) -> PathBuf {
    let d = std::env::temp_dir().join("personalizador").join("muestras");
    let _ = std::fs::create_dir_all(&d);
    let p = d.join(format!("muestra{ext}"));
    if !p.exists() {
        let _ = std::fs::write(&p, b"");
    }
    p
}

pub fn aplicar_tipo(
    h: &mut Historial,
    ext: &str,
    img: &RgbaImage,
    nitido: bool,
) -> Result<(), String> {
    let ico = nuevo_archivo("iconos", &format!("tipo{ext}"), "ico");
    pixel::escribir_ico(&ico, img, nitido).map_err(|e| e.to_string())?;
    let ico_s = format!("{},0", ico.to_string_lossy());
    let clave = catalogo::clave_tipo(ext);
    con_registro(
        h,
        &id_tipo(ext),
        "Tipos de archivo",
        &crate::tr!("Archivos {}", "{} files", ext),
        || vec![hist::capturar_registro(&clave, "")],
        vec![ico.to_string_lossy().to_string()],
        || win::icono_shell(&muestra(ext).to_string_lossy(), 256),
        || hist::escribir_texto(&clave, "", &ico_s, true),
    )?;
    win::refrescar_iconos();
    Ok(())
}

// ---------------------------------------------------------------- después de restaurar

pub fn refrescar_tras(id: &str) {
    if id.starts_with("cursor|") {
        win::recargar_cursores();
    } else {
        win::refrescar_iconos();
    }
}
