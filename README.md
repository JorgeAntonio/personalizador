<div align="center">

<img src="docs/img/banner.png" alt="Personalizador: iconos, cursores y carpetas de Windows en pixel art" width="100%">

# Personalizador

**Convierte los iconos, cursores y carpetas de Windows en pixel art, o ponles tus propias imágenes.<br>Todo se aplica en un clic y todo se puede deshacer.**

[![Descargar](https://img.shields.io/github/v/release/jArt352/personalizador?label=Descargar&style=for-the-badge&color=1bc5a0)](https://github.com/jArt352/personalizador/releases/latest)
[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0b252b?style=for-the-badge&logo=windows)](#requisitos)
[![Hecho en Rust](https://img.shields.io/badge/Rust-egui-ffb347?style=for-the-badge&logo=rust&logoColor=white)](#compilar-desde-el-código)
[![Licencia MIT](https://img.shields.io/badge/licencia-MIT-35746c?style=for-the-badge)](LICENSE)

[Descargar](https://github.com/jArt352/personalizador/releases/latest) ·
[Página del proyecto](https://jart352.github.io/personalizador/) ·
[Reportar un problema](https://github.com/jArt352/personalizador/issues/new/choose) ·
[English](#english)

</div>

---

## ✨ Qué hace

| | |
|---|---|
| 🖥️ **Apps en todas partes** | Cambia el icono de una app a la vez en el **escritorio**, el **menú Inicio** y la **barra de tareas**. También las apps de **Microsoft Store**, como Spotify o WhatsApp. |
| 🖱️ **Cursores** | Los 17 cursores de Windows (flecha, texto, cargando, mano…) en pixel art, o con tus propios `.cur` / `.ani`. |
| 📁 **Carpetas y sistema** | Escritorio, Documentos, Descargas, Imágenes… y también Este equipo, la Papelera (vacía y llena), Red y Panel de control. |
| 📄 **Tipos de archivo** | El icono de todos tus `.pdf`, `.txt`, `.zip`, `.mp3`… o de cualquier extensión que agregues. |
| 🎨 **7 paletas** | Bosque, Lago, Mazmorra, Atardecer, Neón, Grises y Colores originales. Tamaño de píxel de 16 a 48 y contorno opcional. |
| ✏️ **Dibuja tu icono** | Un lienzo pixel art con lápiz, borrador, relleno, gotero, espejo y deshacer. Empieza en blanco o retoca el icono original. |
| 🖼️ **Tu propia imagen** | Usa cualquier PNG, JPG, ICO, GIF o WebP, tal cual o pixelado. |
| ⚡ **En lote** | Pasa a pixel art todas tus apps de un clic, o **solo las del escritorio**. |
| 🌐 **Español e inglés** | Sigue el idioma de tu Windows; cámbialo arriba a la derecha con **ES / EN**. |
| ↩️ **Todo se puede deshacer** | Antes de tocar algo se guarda el original. Puedes restaurar una cosa, un grupo o todo a la vez desde **Cambios**. |

<div align="center">
<img src="docs/img/antes-despues.png" alt="Antes y después: iconos de Windows convertidos a pixel art" width="100%">
<br><br>
<img src="docs/img/paletas.gif" alt="La misma carpeta en las 7 paletas" width="420">
</div>

## 📸 Capturas

<table>
<tr>
<td><img src="docs/img/apps-bosque.png" alt="Página Apps con la paleta Bosque"></td>
<td><img src="docs/img/apps-neon.png" alt="Página Apps con la paleta Neón"></td>
</tr>
<tr>
<td align="center"><b>Apps</b>: paleta Bosque</td>
<td align="center"><b>Apps</b>: paleta Neón</td>
</tr>
<tr>
<td><img src="docs/img/dibujar.png" alt="Lienzo para dibujar un icono en pixel art"></td>
<td><img src="docs/img/tipos.png" alt="Página Tipos de archivo"></td>
</tr>
<tr>
<td align="center"><b>Dibujar</b>: tu propio icono píxel a píxel</td>
<td align="center"><b>Tipos de archivo</b></td>
</tr>
<tr>
<td><img src="docs/img/cursores.png" alt="Página Cursores"></td>
<td><img src="docs/img/carpetas.png" alt="Página Carpetas y sistema"></td>
</tr>
<tr>
<td align="center"><b>Cursores</b></td>
<td align="center"><b>Carpetas y sistema</b></td>
</tr>
</table>

## 🚀 Empezar

1. Descarga **`Personalizador.exe`** desde [la última versión](https://github.com/jArt352/personalizador/releases/latest).
2. Ábrelo. No necesita instalación.
3. Elige una app, carpeta, cursor o tipo de archivo, una paleta, y pulsa **Aplicar**.

> [!NOTE]
> Como el programa todavía no está firmado digitalmente, Windows SmartScreen puede mostrar *"Windows protegió su PC"*. Pulsa **Más información → Ejecutar de todas formas**. El código es abierto: puedes revisarlo o [compilarlo tú mismo](#compilar-desde-el-código).

### Requisitos

- Windows 10 o 11 (64 bits).
- Para cambiar accesos *de todos los usuarios* (Inicio o escritorio compartido) hace falta administrador. La app tiene un botón **Abrir como administrador**.

## 🛡️ Seguro por diseño

- **Nada se pierde.** Cada cambio guarda antes una copia del original: el acceso `.lnk`, el `desktop.ini` o el valor del registro, y también una imagen del icono original.
- **Sin tocar archivos de Windows.** Solo cambia accesos directos, `desktop.ini` de carpetas y claves de tu usuario (`HKCU`). Nunca modifica `imageres.dll` ni nada en `System32`.
- **Sin internet.** No envía datos ni busca actualizaciones. El único enlace es el botón *Donar*.
- **Una sola ventana.** Si la abres dos veces, se trae al frente la que ya estaba, para que dos ventanas no se pisen el historial.
- **Autoprueba incluida:** `Personalizador.exe --prueba` hace 48 comprobaciones de aplicar y restaurar con copias temporales.
- **No toca los programas.** Las apps siguen funcionando igual: solo cambia el icono que muestra Windows.

Los datos se guardan en `%LOCALAPPDATA%\Personalizador`: `historial.json`, los iconos creados y las copias de seguridad.

## ❓ Preguntas frecuentes

<details>
<summary><b>La barra de tareas sigue mostrando el icono viejo</b></summary>

Windows guarda los iconos en caché. Ve a **Cambios → Reiniciar Explorador**. Ten en cuenta que, mientras una app está abierta, su ventana usa el icono del propio programa si no está anclada.
</details>

<details>
<summary><b>¿Por qué no puedo cambiar el icono de una app de Microsoft Store?</b></summary>

Windows toma ese icono del paquete protegido de la app. El Personalizador crea en su lugar un **acceso propio con tu icono** en el escritorio y en Inicio. Desde ahí puedes anclarlo a la barra.
</details>

<details>
<summary><b>¿Es seguro cambiar los iconos de mis apps?</b></summary>

Sí. El Personalizador no modifica los programas: solo cambia el **icono del acceso directo** (`.lnk`) y guarda una copia del original. La app abre y funciona igual que antes.

Lo único a tener en cuenta: cuando una app **se actualiza**, a veces vuelve a crear su acceso y recupera su icono de siempre. Si pasa, aplica el icono otra vez. Algunas apps de Microsoft Store no dejan cambiar su icono; para ellas el Personalizador crea un acceso propio.
</details>

<details>
<summary><b>¿Cómo vuelvo todo a como estaba?</b></summary>

En la página **Cambios**, pulsa **Restaurar todo**. También desde la terminal: `Personalizador.exe --restaurar-todo`.
</details>

<details>
<summary><b>¿Por qué un icono no se ve en una carpeta?</b></summary>

Windows solo lee `desktop.ini` si la carpeta tiene el atributo de solo lectura. El Personalizador lo pone por ti, pero a veces hace falta **Refrescar iconos** en Cambios.
</details>

## 🧱 Compilar desde el código

Necesitas [Rust](https://rustup.rs) y las *Build Tools* de Visual Studio (C++).

```powershell
git clone https://github.com/jArt352/personalizador
cd personalizador
cargo build --release
.\target\release\personalizador.exe
```

| Argumento | Qué hace |
|---|---|
| `--prueba [informe.txt]` | Ejecuta la autoprueba con copias temporales. |
| `--restaurar-todo` | Deshace todos los cambios guardados. |
| `--capturas <carpeta>` | Recorre las páginas y guarda capturas, sin mostrar rutas de tu equipo. |
| `--exportar-arte <carpeta>` | Guarda el icono de la app, el botón Donar y muestras en pixel art. |
| `--idioma es\|en` | Abre la app en ese idioma solo esta vez. |

**Estructura:** `pixel.rs` (pixelado, paletas, `.ico` y `.cur`), `win.rs` (Shell, COM y GDI), `historial.rs` (copias y restauración), `acciones.rs` (aplicar cada cosa), `catalogo.rs` (qué se puede personalizar), `lienzo.rs` (el pincel), `idioma.rs` (español e inglés), `app.rs` (interfaz con egui).

## 🗺️ Próximamente

- [ ] Temas: guardar y compartir un conjunto completo (iconos, cursores y carpetas)
- [ ] Más paletas y editor de paletas
- [ ] Vista previa del cursor en movimiento (`.ani`)
- [x] Traducción completa al inglés
- [x] Pincel para dibujar iconos en pixel art
- [ ] Ejecutable firmado y en `winget`

¿Ideas? [Abre una propuesta](https://github.com/jArt352/personalizador/issues/new/choose).

## 🤝 Contribuir

¡Las contribuciones son bienvenidas! Lee [CONTRIBUTING.md](CONTRIBUTING.md). Paletas nuevas, traducciones y reportes de errores ayudan muchísimo.

## 💛 Apoyar

Si el Personalizador te alegró el escritorio, puedes invitarme un café:

<a href="https://www.paypal.me/jartdraw"><img src="docs/img/donar.png" alt="Donar con PayPal" height="60"></a>

Una ⭐ en el repositorio también ayuda a que más gente lo encuentre.

## 📜 Licencia

[MIT](LICENSE) © 2026 José Vásquez. Windows es una marca de Microsoft. Este proyecto no está afiliado a Microsoft.

---

## English

**Personalizador** turns your Windows icons, cursors and folders into **pixel art**, or uses your own images, and **everything can be undone**.

- **Apps everywhere:** one click changes an app's icon on the desktop, Start menu and taskbar, including Microsoft Store apps.
- **Cursors:** all 17 Windows cursors, pixelated or from your own `.cur`/`.ani` files.
- **Folders & system icons:** Desktop, Documents, Downloads…, This PC, Recycle Bin, Network, Control Panel.
- **File types:** change the icon for every `.pdf`, `.txt`, `.zip`, and so on.
- **Draw your own icon:** a pixel-art canvas with pencil, eraser, fill, color picker, mirror and undo. Start blank or touch up the original icon.
- **7 palettes**, 16–48 px grid, optional outline, batch mode for all apps or **desktop only**.
- **Safe:** originals are backed up before any change. Restore one item or everything. No system files are touched and nothing is sent online.

**Download:** [latest release](https://github.com/jArt352/personalizador/releases/latest) → run `Personalizador.exe` (no install). The app follows your Windows language and switches between English and Spanish with the **ES / EN** buttons at the top right.

<table>
<tr>
<td><img src="docs/img/apps-neon-en.png" alt="Apps page in English with the Neon palette"></td>
<td><img src="docs/img/dibujar-en.png" alt="Drawing canvas in English"></td>
</tr>
<tr>
<td align="center"><b>Apps</b>: Neon palette</td>
<td align="center"><b>Draw</b>: your own icon, pixel by pixel</td>
</tr>
</table>

**Is it safe to change my apps' icons?** Yes. Personalizador doesn't modify the programs, only the shortcut's icon, and it keeps a backup. When an app updates it may recreate its shortcut with the default icon; just apply yours again.

If you like it, you can support the project:

<a href="https://www.paypal.me/jartdraw"><img src="docs/img/donate.png" alt="Donate with PayPal" height="60"></a>
