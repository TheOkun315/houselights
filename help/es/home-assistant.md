title: Home Assistant
group: Conexiones
tab:
words: casa inteligente, HA, automatización, integración, token de acceso
---
Home Assistant y LightUsher pueden trabajar juntos en las dos direcciones. Esto es para quien cuida las luces del edificio.

## Luces de Home Assistant en LightUsher
1. En **Edificio**, presiona **Conectar Home Assistant**.
2. Escribe la **Dirección de Home Assistant** y un **Token de acceso**. En Home Assistant, abre tu perfil, luego Seguridad, y crea un token de larga duración.
3. Presiona **Conectar** y luego **Elegir luces…**.

El token se queda en esta Mac. Las horas fijas de LightUsher no cambian estas luces; ponlas en Home Assistant.

## Luces del hub en Home Assistant
Funciona incluso con la Mac apagada.
1. Actualiza los hubs en **Edificio**.
2. Pon la carpeta del complemento de LightUsher en `custom_components` de Home Assistant y reinícialo.
3. En LightUsher presiona **Copiar el código para Home Assistant**.
4. En Home Assistant, abre **Ajustes › Dispositivos y servicios › Añadir integración**, elige **LightUsher building hub** y pega el código.

El complemento está en https://lightusher.com/lightusher-home-assistant.zip.

## Cuando no funciona
- **No se puede llegar a Home Assistant:** revisa la dirección y que ambos estén en la misma red.
- **No acepta el token:** crea uno nuevo.
- **Una luz sale no disponible:** no responde, o un repetidor está tomando el relevo del principal.

No compartas el código: puede cambiar esas luces.
