fn main() {
    // Icono de la luna dentro del .exe (lo usan el escritorio, Inicio y la barra de tareas).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/personalizador.ico");
        r.set("FileDescription", "Personalizador");
        r.set("ProductName", "Personalizador");
        r.compile().expect("no se pudo incrustar el icono");
    }
}
