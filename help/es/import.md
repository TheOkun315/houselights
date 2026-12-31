title: Traer un show o luces
group: Configurar
tab:
words: importar, Lightkey, QLC+, MVR, hoja de cálculo, CSV, mover, pasar, otra app, abrir otro show
---
LightUsher puede traer luces y más desde otro show u otra app. Solo lee el archivo, nunca lo cambia.

## Importar
1. Abre **Patch** y presiona **Importar luces…**.
2. Elige un archivo: otro show de LightUsher, una hoja de cálculo (CSV o TSV), un espacio de trabajo de QLC+, un archivo MVR o un proyecto de Lightkey (`.lightkeyproj`).
3. Marca qué traer y revisa nombres, direcciones y lugares.
4. Si tu show ya tiene cosas, elige **Combinar y reemplazar.** o **Combinar y conservar todo lo de los dos.**
5. Presiona el botón que lo agrega y luego **Archivo › Guardar como…** para darle su propio archivo.

## Qué llega
- Un show de LightUsher: lo que marques, pero nunca su PIN del teléfono ni los ajustes de paneles.
- Un proyecto de Lightkey: luces, tipos de equipo, presets, cues como escenas y notas MIDI. Un CSV de su Fixture Manager solo trae las luces.
- Una hoja de cálculo necesita al menos las columnas `Address` y `Model`.

Las importaciones de QLC+ y MVR no se han probado con archivos reales.

## Cuando no funciona
- **No se pudo leer un elemento:** aparece en una lista con el motivo.
- **Modelo desconocido:** elígele un tipo de equipo.
- **Quedó mal:** elige **Edición › Deshacer**, o **Archivo › Versiones anteriores…**.

No importes durante un servicio.
