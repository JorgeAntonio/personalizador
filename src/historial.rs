//! Historial de cambios: antes de tocar algo se guarda su estado original,
//! para poder restaurar cada cambio por separado o todos a la vez.

use crate::win;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use winreg::enums::*;
use winreg::{RegKey, RegValue};

pub fn carpeta_datos() -> PathBuf {
    if let Ok(p) = std::env::var("PERSONALIZADOR_DATOS") {
        return PathBuf::from(p);
    }
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Personalizador")
}

/// Imagen del icono original de un cambio (se guarda la primera vez que se cambia).
pub fn ruta_vista(id: &str) -> PathBuf {
    // FNV-1a: nombre de archivo estable para cada id.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in id.to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    carpeta_datos()
        .join("originales")
        .join(format!("{h:016x}.png"))
}

pub fn marca() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Original {
    /// Un archivo: si existía se guardó una copia en `respaldo`.
    Archivo {
        ruta: String,
        existia: bool,
        respaldo: Option<String>,
        atributos: u32,
    },
    /// Atributos de una carpeta o archivo.
    Atributos { ruta: String, atributos: u32 },
    /// Un valor del registro de HKCU.
    Registro {
        clave: String,
        nombre: String,
        existia: bool,
        tipo: u32,
        datos: Vec<u8>,
        clave_existia: bool,
    },
    /// El fondo de escritorio (se vuelve a aplicar al restaurar).
    Fondo { ruta: String },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Cambio {
    pub id: String,
    pub grupo: String,
    pub titulo: String,
    pub fecha: u128,
    pub originales: Vec<Original>,
    /// Archivos que creó el Personalizador para este cambio (se borran al restaurar).
    pub creados: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Historial {
    pub cambios: Vec<Cambio>,
}

impl Historial {
    fn ruta() -> PathBuf {
        carpeta_datos().join("historial.json")
    }

    pub fn cargar() -> Self {
        let r = Self::ruta();
        let Ok(b) = std::fs::read(&r) else {
            return Self::default();
        };
        match serde_json::from_slice(&b) {
            Ok(h) => h,
            Err(_) => {
                // No se pisa un historial dañado: se aparta para poder recuperarlo.
                let _ = std::fs::rename(&r, r.with_extension(format!("dañado-{}.json", marca())));
                Self::default()
            }
        }
    }

    /// Vuelve a leer el historial del disco, por si otro proceso lo cambió.
    pub fn recargar(&mut self) {
        *self = Self::cargar();
    }

    pub fn guardar(&self) -> Result<(), String> {
        let r = Self::ruta();
        std::fs::create_dir_all(r.parent().unwrap()).map_err(|e| e.to_string())?;
        let tmp = r.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap())
            .map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &r).map_err(|e| e.to_string())
    }

    pub fn tiene(&self, id: &str) -> bool {
        self.cambios.iter().any(|c| c.id == id)
    }

    pub fn get(&self, id: &str) -> Option<&Cambio> {
        self.cambios.iter().find(|c| c.id == id)
    }

    /// Registra un cambio. Si ya existía se conservan los originales de la primera vez
    /// y se devuelven los archivos creados antes, que ya no hacen falta.
    pub fn registrar(
        &mut self,
        id: &str,
        grupo: &str,
        titulo: &str,
        capturar: impl FnOnce() -> Vec<Original>,
        creados: Vec<String>,
    ) -> Vec<String> {
        if let Some(c) = self.cambios.iter_mut().find(|c| c.id == id) {
            c.fecha = marca();
            return std::mem::replace(&mut c.creados, creados);
        }
        self.cambios.push(Cambio {
            id: id.into(),
            grupo: grupo.into(),
            titulo: titulo.into(),
            fecha: marca(),
            originales: capturar(),
            creados,
        });
        vec![]
    }

    /// Quita un registro sin restaurar (cuando el cambio no se llegó a aplicar).
    pub fn olvidar(&mut self, id: &str) {
        if let Some(pos) = self.cambios.iter().position(|c| c.id == id) {
            let c = self.cambios.remove(pos);
            for o in &c.originales {
                if let Original::Archivo {
                    respaldo: Some(r), ..
                } = o
                {
                    let _ = std::fs::remove_file(r);
                }
            }
            for f in &c.creados {
                let _ = std::fs::remove_file(f);
            }
        }
    }

    /// Devuelve todo lo de `id` a como estaba y lo quita del historial.
    pub fn restaurar(&mut self, id: &str) -> Result<(), String> {
        self.recargar();
        let Some(pos) = self.cambios.iter().position(|c| c.id == id) else {
            return Ok(());
        };
        let c = self.cambios[pos].clone();
        let mut errores = vec![];
        for o in c.originales.iter().rev() {
            if let Err(e) = devolver(o) {
                errores.push(e);
            }
        }
        if !errores.is_empty() {
            return Err(errores.join("\n"));
        }
        for f in &c.creados {
            let _ = std::fs::remove_file(f);
        }
        for o in &c.originales {
            if let Original::Archivo {
                respaldo: Some(r), ..
            } = o
            {
                let _ = std::fs::remove_file(r);
            }
        }
        self.cambios.remove(pos);
        self.guardar()
    }

    pub fn restaurar_todo(&mut self) -> Vec<String> {
        let ids: Vec<String> = self.cambios.iter().rev().map(|c| c.id.clone()).collect();
        let mut errores = vec![];
        for id in ids {
            if let Err(e) = self.restaurar(&id) {
                errores.push(format!("{id}: {e}"));
            }
        }
        errores
    }
}

// ---------------------------------------------------------------- capturar originales

pub fn capturar_archivo(ruta: &Path) -> Original {
    let existia = ruta.exists();
    let mut respaldo = None;
    if existia {
        let dir = carpeta_datos().join("respaldos");
        let _ = std::fs::create_dir_all(&dir);
        let nombre = ruta
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let destino = dir.join(format!("{}-{}", marca(), nombre));
        if std::fs::copy(ruta, &destino).is_ok() {
            respaldo = Some(destino.to_string_lossy().to_string());
        }
    }
    Original::Archivo {
        ruta: ruta.to_string_lossy().to_string(),
        existia,
        respaldo,
        atributos: win::atributos(ruta).unwrap_or(0),
    }
}

pub fn capturar_atributos(ruta: &Path) -> Original {
    Original::Atributos {
        ruta: ruta.to_string_lossy().to_string(),
        atributos: win::atributos(ruta).unwrap_or(0x10),
    }
}

pub fn capturar_registro(clave: &str, nombre: &str) -> Original {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match hkcu.open_subkey(clave) {
        Err(_) => Original::Registro {
            clave: clave.into(),
            nombre: nombre.into(),
            existia: false,
            tipo: 0,
            datos: vec![],
            clave_existia: false,
        },
        Ok(k) => match k.get_raw_value(nombre) {
            Ok(v) => Original::Registro {
                clave: clave.into(),
                nombre: nombre.into(),
                existia: true,
                tipo: tipo_a_u32(&v.vtype),
                datos: v.bytes,
                clave_existia: true,
            },
            Err(_) => Original::Registro {
                clave: clave.into(),
                nombre: nombre.into(),
                existia: false,
                tipo: 0,
                datos: vec![],
                clave_existia: true,
            },
        },
    }
}

// ---------------------------------------------------------------- devolver originales

fn devolver(o: &Original) -> Result<(), String> {
    match o {
        Original::Archivo {
            ruta,
            existia,
            respaldo,
            atributos,
        } => {
            let p = Path::new(ruta);
            if p.exists() {
                let _ = win::poner_atributos(p, 0x80);
            }
            if *existia {
                let r = respaldo.as_ref().ok_or(crate::idioma::t(
                    "falta la copia de seguridad",
                    "the backup is missing",
                ))?;
                std::fs::copy(r, p).map_err(|e| format!("{ruta}: {e}"))?;
                let _ = win::poner_atributos(p, *atributos);
            } else if p.exists() {
                std::fs::remove_file(p).map_err(|e| format!("{ruta}: {e}"))?;
                // La carpeta «Personalizador» de Inicio se quita cuando queda vacía.
                if let Some(d) = p.parent() {
                    if d.file_name()
                        .map(|n| n == "Personalizador")
                        .unwrap_or(false)
                    {
                        let _ = std::fs::remove_dir(d);
                    }
                }
            }
            if ruta.to_lowercase().ends_with(".lnk") {
                win::avisar_cambio_ruta(p);
            }
            if let Some(dir) = p.parent() {
                win::avisar_carpeta(dir);
            }
            Ok(())
        }
        Original::Atributos { ruta, atributos } => {
            let p = Path::new(ruta);
            win::poner_atributos(p, *atributos)?;
            win::avisar_carpeta(p);
            Ok(())
        }
        Original::Registro {
            clave,
            nombre,
            existia,
            tipo,
            datos,
            clave_existia,
        } => {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            if *existia {
                let (k, _) = hkcu
                    .create_subkey(clave)
                    .map_err(|e| format!("{clave}: {e}"))?;
                k.set_raw_value(
                    nombre,
                    &RegValue {
                        bytes: datos.clone(),
                        vtype: u32_a_tipo(*tipo),
                    },
                )
                .map_err(|e| format!("{clave}\\{nombre}: {e}"))?;
            } else if let Ok(k) = hkcu.open_subkey_with_flags(clave, KEY_ALL_ACCESS) {
                match k.delete_value(nombre) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(format!("{clave}\\{nombre}: {e}")),
                }
                drop(k);
                if !*clave_existia {
                    quitar_claves_vacias(&hkcu, clave);
                }
            }
            Ok(())
        }
        Original::Fondo { ruta } => win::poner_fondo(ruta),
    }
}

// ---------------------------------------------------------------- utilidades de registro

/// Claves que nunca se borran aunque queden vacías.
const RAICES: &[&str] = &[
    r"software\classes",
    r"software\microsoft\windows\currentversion\explorer\clsid",
    r"control panel\cursors",
    r"control panel",
];

/// Borra `clave` si quedó vacía y sube por sus padres mientras también lo estén
/// (son claves que creó el Personalizador al aplicar el cambio).
fn quitar_claves_vacias(hkcu: &RegKey, clave: &str) {
    let mut actual = clave.trim_end_matches('\\').to_string();
    loop {
        let baja = actual.to_lowercase();
        if RAICES.contains(&baja.as_str()) || baja.matches('\\').count() < 2 {
            break;
        }
        let vacia = hkcu
            .open_subkey(&actual)
            .and_then(|k| k.query_info())
            .map(|i| i.values == 0 && i.sub_keys == 0)
            .unwrap_or(false);
        if !vacia || hkcu.delete_subkey(&actual).is_err() {
            break;
        }
        match actual.rfind('\\') {
            Some(i) => actual.truncate(i),
            None => break,
        }
    }
}

fn tipo_a_u32(t: &RegType) -> u32 {
    match t {
        REG_NONE => 0,
        REG_SZ => 1,
        REG_EXPAND_SZ => 2,
        REG_BINARY => 3,
        REG_DWORD => 4,
        REG_DWORD_BIG_ENDIAN => 5,
        REG_LINK => 6,
        REG_MULTI_SZ => 7,
        REG_RESOURCE_LIST => 8,
        REG_FULL_RESOURCE_DESCRIPTOR => 9,
        REG_RESOURCE_REQUIREMENTS_LIST => 10,
        REG_QWORD => 11,
    }
}

fn u32_a_tipo(t: u32) -> RegType {
    match t {
        1 => REG_SZ,
        2 => REG_EXPAND_SZ,
        3 => REG_BINARY,
        4 => REG_DWORD,
        5 => REG_DWORD_BIG_ENDIAN,
        6 => REG_LINK,
        7 => REG_MULTI_SZ,
        8 => REG_RESOURCE_LIST,
        9 => REG_FULL_RESOURCE_DESCRIPTOR,
        10 => REG_RESOURCE_REQUIREMENTS_LIST,
        11 => REG_QWORD,
        _ => REG_NONE,
    }
}

fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(|c| c.to_le_bytes())
        .collect()
}

pub fn leer_texto(clave: &str, nombre: &str) -> Option<String> {
    let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey(clave).ok()?;
    let v = k.get_raw_value(nombre).ok()?;
    match v.vtype {
        REG_SZ | REG_EXPAND_SZ => {
            let w: Vec<u16> = v
                .bytes
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let n = w.iter().position(|&c| c == 0).unwrap_or(w.len());
            Some(String::from_utf16_lossy(&w[..n]))
        }
        _ => None,
    }
}

pub fn escribir_texto(
    clave: &str,
    nombre: &str,
    valor: &str,
    expandible: bool,
) -> Result<(), String> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(clave)
        .map_err(|e| e.to_string())?;
    let vtype = if expandible { REG_EXPAND_SZ } else { REG_SZ };
    k.set_raw_value(
        nombre,
        &RegValue {
            bytes: utf16z(valor),
            vtype,
        },
    )
    .map_err(|e| e.to_string())
}

/// Lee un valor de HKEY_CLASSES_ROOT (vista combinada de HKCU y HKLM).
pub fn leer_clases(clave: &str, nombre: &str) -> Option<String> {
    let k = RegKey::predef(HKEY_CLASSES_ROOT).open_subkey(clave).ok()?;
    k.get_value::<String, _>(nombre).ok()
}
