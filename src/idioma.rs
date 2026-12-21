//! Idioma de la interfaz: español o inglés.
//!
//! Por defecto sigue el idioma de Windows (español si Windows está en español, si no inglés).
//! La elección del usuario se guarda en `idioma.txt` dentro de la carpeta de datos.

use std::sync::atomic::{AtomicBool, Ordering};

static INGLES: AtomicBool = AtomicBool::new(false);

pub fn ingles() -> bool {
    INGLES.load(Ordering::Relaxed)
}

/// Elige el texto según el idioma actual.
pub fn t(es: &'static str, en: &'static str) -> &'static str {
    if ingles() {
        en
    } else {
        es
    }
}

/// Como `format!`, con una versión en español y otra en inglés.
#[macro_export]
macro_rules! tr {
    ($es:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::idioma::ingles() {
            format!($en $(, $arg)*)
        } else {
            format!($es $(, $arg)*)
        }
    };
}

fn archivo() -> std::path::PathBuf {
    crate::historial::carpeta_datos().join("idioma.txt")
}

fn windows_en_espanol() -> bool {
    // LANG_SPANISH = 0x0A en los 10 bits bajos del identificador de idioma.
    let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    id & 0x3ff == 0x0a
}

/// Carga la elección guardada o, si no hay, la del sistema.
pub fn iniciar() {
    let en = match std::fs::read_to_string(archivo()).map(|s| s.trim().to_lowercase()) {
        Ok(s) if s == "en" => true,
        Ok(s) if s == "es" => false,
        _ => !windows_en_espanol(),
    };
    INGLES.store(en, Ordering::Relaxed);
}

/// Cambia el idioma sin guardarlo.
pub fn forzar(en: bool) {
    INGLES.store(en, Ordering::Relaxed);
}

/// Cambia el idioma y lo recuerda para la próxima vez.
pub fn poner(en: bool) {
    INGLES.store(en, Ordering::Relaxed);
    let a = archivo();
    if let Some(d) = a.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(a, if en { "en" } else { "es" });
}

/// Nombre visible de un grupo del historial (se guardan en español).
pub fn grupo(g: &str) -> &str {
    if !ingles() {
        return g;
    }
    match g {
        "Apps" => "Apps",
        "Cursores" => "Cursors",
        "Carpetas" => "Folders",
        "Sistema" => "System",
        "Tipos de archivo" => "File types",
        otro => otro,
    }
}
