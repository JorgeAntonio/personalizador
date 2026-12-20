//! Qué se puede personalizar: accesos, cursores, carpetas, iconos del sistema y tipos de archivo.

use crate::historial::{leer_clases, leer_texto};
use crate::win::{self, InfoAcceso};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use windows::Win32::UI::Shell::*;

// ---------------------------------------------------------------- apps (accesos directos)

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Lugar {
    Escritorio,
    EscritorioPublico,
    Inicio,
    InicioTodos,
    Barra,
}

impl Lugar {
    pub fn nombre(&self) -> &'static str {
        match self {
            Lugar::Escritorio => "Escritorio",
            Lugar::EscritorioPublico => "Escritorio (todos)",
            Lugar::Inicio => "Inicio",
            Lugar::InicioTodos => "Inicio (todos)",
            Lugar::Barra => "Barra de tareas",
        }
    }
    /// Los de "todos los usuarios" necesitan permisos de administrador.
    pub fn compartido(&self) -> bool {
        matches!(self, Lugar::EscritorioPublico | Lugar::InicioTodos)
    }
}

#[derive(Clone, Debug)]
pub struct Acceso {
    pub ruta: PathBuf,
    pub lugar: Lugar,
    pub info: InfoAcceso,
}

#[derive(Clone, Debug)]
pub struct GrupoApp {
    pub clave: String,
    pub nombre: String,
    pub accesos: Vec<Acceso>,
    /// AppUserModelID si es una app de Microsoft Store.
    pub tienda: Option<String>,
}

impl GrupoApp {
    /// Nombre que entiende el Shell para pedir su icono.
    pub fn nombre_shell(&self) -> String {
        match (self.accesos.first(), &self.tienda) {
            (Some(a), _) => a.ruta.to_string_lossy().to_string(),
            (None, Some(id)) => format!("shell:AppsFolder\\{id}"),
            (None, None) => String::new(),
        }
    }
    pub fn tiene_lugar(&self, l: Lugar) -> bool {
        self.accesos.iter().any(|a| a.lugar == l)
    }
}

fn sin_origen(args: &str) -> String {
    args.split_whitespace()
        .filter(|a| !a.starts_with("--source-shortcut-location"))
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn lnk_en(dir: &Path, lugar: Lugar, recursivo: bool, salida: &mut Vec<Acceso>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if recursivo {
                lnk_en(&p, lugar, true, salida);
            }
        } else if p
            .extension()
            .map(|x| x.eq_ignore_ascii_case("lnk"))
            .unwrap_or(false)
        {
            if let Ok(info) = win::leer_acceso(&p) {
                salida.push(Acceso {
                    ruta: p,
                    lugar,
                    info,
                });
            }
        }
    }
}

pub fn carpeta_barra() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
        .join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar")
}

pub fn buscar_apps() -> Vec<GrupoApp> {
    let mut todos = vec![];
    let lugares: [(windows::core::GUID, Lugar, bool); 4] = [
        (FOLDERID_Desktop, Lugar::Escritorio, false),
        (FOLDERID_PublicDesktop, Lugar::EscritorioPublico, false),
        (FOLDERID_Programs, Lugar::Inicio, true),
        (FOLDERID_CommonPrograms, Lugar::InicioTodos, true),
    ];
    for (id, lugar, rec) in lugares {
        if let Some(d) = win::carpeta_conocida(&id) {
            lnk_en(&d, lugar, rec, &mut todos);
        }
    }
    lnk_en(&carpeta_barra(), Lugar::Barra, false, &mut todos);

    let mut grupos: BTreeMap<String, GrupoApp> = BTreeMap::new();
    for a in todos {
        let base = a
            .ruta
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let baja = base.to_lowercase();
        // Desinstaladores y ayudas no son apps que se quieran decorar.
        if a.lugar != Lugar::Escritorio
            && (baja.contains("uninstall") || baja.contains("desinstal"))
        {
            continue;
        }
        let clave = if a.info.destino.trim().is_empty() {
            format!("nombre|{baja}")
        } else {
            format!(
                "{}|{}",
                a.info.destino.to_lowercase(),
                sin_origen(&a.info.argumentos)
            )
        };
        let g = grupos.entry(clave.clone()).or_insert_with(|| GrupoApp {
            clave,
            nombre: base.clone(),
            accesos: vec![],
            tienda: None,
        });
        // El nombre visible: el del escritorio o la barra si existe.
        if matches!(a.lugar, Lugar::Escritorio | Lugar::Barra) {
            g.nombre = base;
        }
        g.accesos.push(a);
    }
    // Apps de Microsoft Store: se unen al acceso que ya exista con su nombre.
    for (nombre, id) in win::apps_tienda() {
        let baja = nombre.to_lowercase();
        if let Some(g) = grupos.get_mut(&format!("nombre|{baja}")) {
            g.tienda = Some(id);
            continue;
        }
        if grupos.values().any(|g| g.nombre.to_lowercase() == baja) {
            continue;
        }
        let clave = format!("tienda|{}", id.to_lowercase());
        grupos.insert(
            clave.clone(),
            GrupoApp {
                clave,
                nombre,
                accesos: vec![],
                tienda: Some(id),
            },
        );
    }
    let mut v: Vec<GrupoApp> = grupos.into_values().collect();
    for g in &mut v {
        g.accesos.sort_by_key(|a| a.lugar);
    }
    v.sort_by_key(|g| g.nombre.to_lowercase());
    v
}

// ---------------------------------------------------------------- cursores

pub struct Rol {
    pub id: &'static str,
    pub nombre: &'static str,
    /// Punto activo por defecto para imágenes propias (fracción del lado).
    pub punto: (f32, f32),
}

pub const ROLES: &[Rol] = &[
    Rol {
        id: "Arrow",
        nombre: "Selección normal",
        punto: (0.0, 0.0),
    },
    Rol {
        id: "Help",
        nombre: "Selección de ayuda",
        punto: (0.0, 0.0),
    },
    Rol {
        id: "AppStarting",
        nombre: "Trabajando en segundo plano",
        punto: (0.0, 0.0),
    },
    Rol {
        id: "Wait",
        nombre: "Ocupado",
        punto: (0.5, 0.5),
    },
    Rol {
        id: "Crosshair",
        nombre: "Selección de precisión",
        punto: (0.5, 0.5),
    },
    Rol {
        id: "IBeam",
        nombre: "Selección de texto",
        punto: (0.5, 0.5),
    },
    Rol {
        id: "NWPen",
        nombre: "Escritura a mano",
        punto: (0.0, 0.0),
    },
    Rol {
        id: "No",
        nombre: "No disponible",
        punto: (0.5, 0.5),
    },
    Rol {
        id: "SizeNS",
        nombre: "Cambiar tamaño vertical",
        punto: (0.5, 0.5),
    },
    Rol {
        id: "SizeWE",
        nombre: "Cambiar tamaño horizontal",
        punto: (0.5, 0.5),
    },
    Rol {
        id: "SizeNWSE",
        nombre: "Diagonal 1",
        punto: (0.5, 0.5),
    },
    Rol {
        id: "SizeNESW",
        nombre: "Diagonal 2",
        punto: (0.5, 0.5),
    },
    Rol {
        id: "SizeAll",
        nombre: "Mover",
        punto: (0.5, 0.5),
    },
    Rol {
        id: "UpArrow",
        nombre: "Selección alternativa",
        punto: (0.5, 0.0),
    },
    Rol {
        id: "Hand",
        nombre: "Selección de vínculo",
        punto: (0.3, 0.0),
    },
    Rol {
        id: "Pin",
        nombre: "Selección de ubicación",
        punto: (0.0, 0.0),
    },
    Rol {
        id: "Person",
        nombre: "Selección de persona",
        punto: (0.0, 0.0),
    },
];

pub const CLAVE_CURSORES: &str = r"Control Panel\Cursors";

pub fn cursor_actual(rol: &str) -> String {
    leer_texto(CLAVE_CURSORES, rol).unwrap_or_default()
}

// ---------------------------------------------------------------- carpetas y sistema

pub struct CarpetaUsuario {
    pub nombre: &'static str,
    pub id: windows::core::GUID,
}

pub fn carpetas_usuario() -> Vec<(String, PathBuf)> {
    let lista = [
        CarpetaUsuario {
            nombre: "Escritorio",
            id: FOLDERID_Desktop,
        },
        CarpetaUsuario {
            nombre: "Documentos",
            id: FOLDERID_Documents,
        },
        CarpetaUsuario {
            nombre: "Descargas",
            id: FOLDERID_Downloads,
        },
        CarpetaUsuario {
            nombre: "Imágenes",
            id: FOLDERID_Pictures,
        },
        CarpetaUsuario {
            nombre: "Música",
            id: FOLDERID_Music,
        },
        CarpetaUsuario {
            nombre: "Vídeos",
            id: FOLDERID_Videos,
        },
        CarpetaUsuario {
            nombre: "Favoritos",
            id: FOLDERID_Favorites,
        },
        CarpetaUsuario {
            nombre: "Juegos guardados",
            id: FOLDERID_SavedGames,
        },
        CarpetaUsuario {
            nombre: "Carpeta personal",
            id: FOLDERID_Profile,
        },
    ];
    lista
        .iter()
        .filter_map(|c| win::carpeta_conocida(&c.id).map(|p| (c.nombre.to_string(), p)))
        .collect()
}

pub struct IconoSistema {
    pub nombre: &'static str,
    pub clsid: &'static str,
    /// "" = valor predeterminado; "full"/"empty" para la Papelera.
    pub valor: &'static str,
}

pub const SISTEMA: &[IconoSistema] = &[
    IconoSistema {
        nombre: "Este equipo",
        clsid: "{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
        valor: "",
    },
    IconoSistema {
        nombre: "Carpeta del usuario",
        clsid: "{59031A47-3F72-44A7-89C5-5595FE6B30EE}",
        valor: "",
    },
    IconoSistema {
        nombre: "Red",
        clsid: "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}",
        valor: "",
    },
    IconoSistema {
        nombre: "Papelera vacía",
        clsid: "{645FF040-5081-101B-9F08-00AA002F954E}",
        valor: "empty",
    },
    IconoSistema {
        nombre: "Papelera llena",
        clsid: "{645FF040-5081-101B-9F08-00AA002F954E}",
        valor: "full",
    },
    IconoSistema {
        nombre: "Panel de control",
        clsid: "{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}",
        valor: "",
    },
];

pub fn clave_sistema(clsid: &str) -> String {
    format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{clsid}\DefaultIcon")
}

// ---------------------------------------------------------------- tipos de archivo

pub const TIPOS: &[&str] = &[
    ".pdf", ".txt", ".md", ".doc", ".docx", ".xls", ".xlsx", ".csv", ".ppt", ".pptx", ".zip",
    ".rar", ".7z", ".png", ".jpg", ".gif", ".svg", ".mp3", ".wav", ".mp4", ".mkv", ".html", ".css",
    ".js", ".ts", ".json", ".py", ".rs", ".php", ".java", ".c", ".cpp", ".sql", ".xml", ".ini",
    ".log", ".iso", ".psd", ".kra",
];

/// El ProgID que decide el icono de una extensión.
pub fn progid(ext: &str) -> String {
    let uc =
        format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{ext}\UserChoice");
    if let Some(p) = leer_texto(&uc, "ProgId") {
        if !p.trim().is_empty() {
            return p;
        }
    }
    if let Some(p) = leer_texto(&format!(r"Software\Classes\{ext}"), "") {
        if !p.trim().is_empty() {
            return p;
        }
    }
    if let Some(p) = leer_clases(ext, "") {
        if !p.trim().is_empty() {
            return p;
        }
    }
    ext.to_string()
}

pub fn clave_tipo(ext: &str) -> String {
    format!(r"Software\Classes\{}\DefaultIcon", progid(ext))
}
