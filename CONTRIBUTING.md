# Cómo contribuir

¡Gracias por querer ayudar! Algunas formas de hacerlo:

- **Reportar un error:** usa la plantilla *Error* en [Issues](https://github.com/jArt352/personalizador/issues/new/choose). Di tu versión de Windows y los pasos para que pase.
- **Proponer una idea:** usa la plantilla *Idea*.
- **Paletas nuevas:** se definen en `src/pixel.rs`, en la función `paletas()`. Cada una es una lista de colores en hexadecimal.
- **Traducciones:** los textos están en `src/app.rs`.

## Antes de abrir un pull request

```powershell
cargo fmt
cargo build --release
.\target\release\personalizador.exe --prueba
```

La autoprueba trabaja con copias temporales y una clave de registro de prueba que borra al final. Debe terminar en **0 comprobaciones fallidas**.

## Reglas de oro

1. **Todo cambio pasa por el historial** (`acciones::con_registro`), para que siempre se pueda restaurar.
2. **Nunca tocar archivos de sistema** (`System32`, `imageres.dll`…), solo accesos directos, `desktop.ini` y `HKCU`.
3. Textos de la interfaz claros y en español neutro.
