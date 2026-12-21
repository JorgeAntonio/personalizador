<div align="center">

<img src="docs/img/banner.png" alt="Personalizador: Windows icons, cursors, and folders in pixel art" width="100%">

# Personalizador

**Turn your Windows icons, cursors, and folders into pixel art, or customize them with your own images.<br>Apply changes in one click and undo them at any time.**

[![Download](https://img.shields.io/github/v/release/jArt352/personalizador?label=Download&style=for-the-badge&color=1bc5a0)](https://github.com/jArt352/personalizador/releases/latest)
[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0b252b?style=for-the-badge&logo=windows)](#requirements)
[![Built with Rust](https://img.shields.io/badge/Rust-egui-ffb347?style=for-the-badge&logo=rust&logoColor=white)](#build-from-source)
[![MIT License](https://img.shields.io/badge/license-MIT-35746c?style=for-the-badge)](LICENSE)

[Download](https://github.com/jArt352/personalizador/releases/latest) ·
[Project website](https://jart352.github.io/personalizador/) ·
[Report an issue](https://github.com/jArt352/personalizador/issues/new/choose) ·
[Español](README.md)

</div>

---

## ✨ Features

| | |
|---|---|
| 🖥️ **Apps everywhere** | Change an app's icon on the **desktop**, in the **Start menu**, and on the **taskbar** all at once. This also includes **Microsoft Store** apps such as Spotify and WhatsApp. |
| 🖱️ **Cursors** | Customize all 17 Windows cursors (pointer, text cursor, busy cursor, hand, etc.) with pixel art or your own `.cur` / `.ani` files. |
| 📁 **Folders & system** | Desktop, Documents, Downloads, Pictures, and more, as well as This PC, Recycle Bin (empty and full), Network, and Control Panel. |
| 📄 **File types** | Change the icon for all `.pdf`, `.txt`, `.zip`, `.mp3` files, or any other extension you add. |
| 🎨 **7 palettes** | Forest, Lake, Dungeon, Sunset, Neon, Grayscale, and Original colors. Choose a 16–48 px grid and an optional outline. |
| ✏️ **Draw your own icon** | A pixel-art canvas with pencil, eraser, fill, color picker, mirror, and undo. Start with a blank canvas or touch up the original icon. |
| 🖼️ **Your own image** | Use any PNG, JPG, ICO, GIF, or WebP image, either as-is or pixelated. |
| ⚡ **Batch mode** | Convert all your apps to pixel art in one click, or **only those on your desktop**. |
| 🌐 **Spanish and English** | Follows your Windows language. Switch using the **ES / EN** controls in the top-right corner. |
| ↩️ **Undo any change** | The original is backed up before each change. Restore one item, a group, or everything at once from **Changes**. |

<div align="center">
<img src="docs/img/antes-despues.png" alt="Before and after: Windows icons converted to pixel art" width="100%">
<br><br>
<img src="docs/img/paletas.gif" alt="The same folder in all seven palettes" width="420">
</div>

## 📸 Screenshots

<table>
<tr>
<td><img src="docs/img/apps-bosque.png" alt="Apps page with the Forest palette (Spanish interface)"></td>
<td><img src="docs/img/apps-neon-en.png" alt="Apps page with the Neon palette"></td>
</tr>
<tr>
<td align="center"><b>Apps</b>: Forest palette (Spanish UI)</td>
<td align="center"><b>Apps</b>: Neon palette</td>
</tr>
<tr>
<td><img src="docs/img/dibujar-en.png" alt="Canvas for drawing a pixel-art icon"></td>
<td><img src="docs/img/tipos.png" alt="File types page (Spanish interface)"></td>
</tr>
<tr>
<td align="center"><b>Draw</b>: create your own icon, pixel by pixel</td>
<td align="center"><b>File types</b> (Spanish UI)</td>
</tr>
<tr>
<td><img src="docs/img/cursores.png" alt="Cursors page (Spanish interface)"></td>
<td><img src="docs/img/carpetas-en.png" alt="Folders and system icons page"></td>
</tr>
<tr>
<td align="center"><b>Cursors</b> (Spanish UI)</td>
<td align="center"><b>Folders &amp; system</b></td>
</tr>
</table>

## 🚀 Getting started

1. Download **`Personalizador.exe`** from the [latest release](https://github.com/jArt352/personalizador/releases/latest).
2. Open it. No installation is required.
3. Select an app, folder, cursor, or file type, choose a palette, and apply the change.

> [!NOTE]
> The executable is not digitally signed yet, so Windows SmartScreen may display *"Windows protected your PC"*. If you trust the download, select **More info → Run anyway**. The source code is open: you can review it or [build it yourself](#build-from-source).

### Requirements

- Windows 10 or 11 (64-bit).
- Administrator privileges are needed to modify shortcuts shared by *all users* (in the Start menu or on the public desktop). The app provides a **Run as administrator** button.

## 🛡️ Safe by design

- **Nothing is lost.** Before making a change, Personalizador backs up the original `.lnk` shortcut, `desktop.ini` file, or registry value, as well as an image of the original icon.
- **No Windows system files are modified.** It only changes shortcuts, folder `desktop.ini` files, and per-user registry keys (`HKCU`). It never modifies `imageres.dll` or any files in `System32`.
- **Works offline.** It does not transmit data or check for updates. Its only external link is the *Donate* button.
- **Single window.** Opening the app a second time brings the existing window to the foreground, preventing two windows from interfering with the change history.
- **Built-in self-test:** `Personalizador.exe --prueba` performs 48 checks of applying and restoring changes using temporary copies.
- **Does not modify the apps themselves.** They continue to work as usual; only the icon Windows displays changes.

Data is stored in `%LOCALAPPDATA%\Personalizador`: `historial.json`, generated icons, and backups.

## ❓ Frequently asked questions

<details>
<summary><b>Why is the taskbar still showing the old icon?</b></summary>

Windows caches icons. Go to **Changes → Restart Explorer**. Keep in mind that an open app's window uses the program's own icon if the app is not pinned.
</details>

<details>
<summary><b>Why can't I change a Microsoft Store app's icon?</b></summary>

Windows uses the icon from the app's protected package. Instead, Personalizador creates a **custom shortcut with your icon** on the desktop and in the Start menu. You can pin that shortcut to the taskbar.
</details>

<details>
<summary><b>Is it safe to change my apps' icons?</b></summary>

Yes. Personalizador does not modify the apps themselves: it only changes the **shortcut icon** (`.lnk`) and keeps a backup of the original. The app opens and works just as it did before.

One thing to keep in mind: when an app **updates**, it may recreate its shortcut and restore the default icon. If that happens, apply your custom icon again. Some Microsoft Store apps do not allow their icons to be changed; Personalizador creates a custom shortcut for them.
</details>

<details>
<summary><b>How do I restore everything to its original state?</b></summary>

On the **Changes** page, select **Restore everything**. You can also use the terminal: `Personalizador.exe --restaurar-todo`.
</details>

<details>
<summary><b>Why isn't my custom folder icon showing up?</b></summary>

Windows only reads `desktop.ini` when the folder has the read-only attribute. Personalizador sets it for you, but you may sometimes need to select **Refresh icons** on the Changes page.
</details>

<a name="build-from-source"></a>

## 🧱 Build from source

You need [Rust](https://rustup.rs) and the Visual Studio *Build Tools* (C++).

```powershell
git clone https://github.com/jArt352/personalizador
cd personalizador
cargo build --release
.\target\release\personalizador.exe
```

| Argument | Description |
|---|---|
| `--prueba [informe.txt]` | Run the self-test using temporary copies. |
| `--restaurar-todo` | Undo all recorded changes. |
| `--capturas <carpeta>` | Visit each page and save screenshots without revealing paths from your computer. |
| `--exportar-arte <carpeta>` | Export the app icon, Donate button, and pixel-art samples. |
| `--idioma es\|en` | Open the app in the selected language for this session only. |

**Project structure:** `pixel.rs` (pixelation, palettes, `.ico` and `.cur`), `win.rs` (Shell, COM, and GDI), `historial.rs` (backups and restoration), `acciones.rs` (applying changes), `catalogo.rs` (customizable items), `lienzo.rs` (drawing tools), `idioma.rs` (Spanish and English), and `app.rs` (egui interface).

## 🗺️ Roadmap

- [ ] Themes: save and share a complete set of icons, cursors, and folders
- [ ] More palettes and a palette editor
- [ ] Animated cursor preview (`.ani`)
- [x] Full English translation of the app
- [x] Drawing tools for creating pixel-art icons
- [ ] Signed executable and availability through `winget`

Have an idea? [Open a feature request](https://github.com/jArt352/personalizador/issues/new/choose).

## 🤝 Contributing

Contributions are welcome! Read [CONTRIBUTING.md](CONTRIBUTING.md) (in Spanish). New palettes, translations, and bug reports are a great help.

## 💛 Support

If Personalizador has brightened up your desktop, you can buy the author a coffee:

<a href="https://www.paypal.me/jartdraw"><img src="docs/img/donate.png" alt="Donate with PayPal" height="60"></a>

Starring the repository also helps more people discover the project.

## 📜 License

[MIT](LICENSE) © 2026 José Vásquez. Windows is a trademark of Microsoft. This project is not affiliated with Microsoft.
