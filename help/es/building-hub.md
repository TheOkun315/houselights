title: Hub del edificio
group: Configurar
tab:
words: hub Zigbee, ESP32, repetidor, alcance, placa wifi, emparejar, instalar hub
---
Un **hub** es una placa pequeña que enciende las luces normales del edificio con enchufes e interruptores Zigbee. Necesita la Mac una sola vez; después funciona con cualquier cargador USB.

## Configurar un hub
1. Activa **Luces del edificio (Zigbee)** en **LightUsher › Ajustes…**.
2. Conecta la placa (una ESP32-C5) a la Mac con un cable USB.
3. En **Edificio**, presiona **Instalar el programa del hub**.
4. Ponle un **Nombre del hub** y presiona **La misma Wi-Fi que los paneles** o **Configurar Wi-Fi…**, y luego **Conectar**.
5. Cuando diga que está listo, desconéctalo y cuélgalo donde haya corriente.

El primer hub es el principal. Los demás son repetidores que llevan su señal más lejos. Un repetidor con Wi-Fi toma el relevo si falla el principal.

## Mantenerlo al día
**Actualizar hub** envía el programa nuevo por Wi-Fi.

## Agregar un interruptor sin la Mac
Mantén presionado un segundo el botón pequeño BOOT en la placa del hub principal. Durante dos minutos puede unirse un interruptor o enchufe en modo de emparejamiento. Mantenlo presionado otra vez para terminar.

## Si el hub principal se rompe
Presiona **Convertir en hub principal** en un repetidor. Toma las luces y horas programadas del otro.

## Cuando no funciona
- **No responde:** sin corriente o sin Wi-Fi.
- **Conectada, pero no responde por USB:** desconéctala y conéctala otra vez, o usa **Volver a instalar el programa del hub**.
- **Una luz responde despacio:** cuelga un repetidor entre el hub y la luz.
- **Un hub dice «Todavía no está en la red de las luces»:** presiona **Agregar un interruptor o enchufe** y se une solo.
- **No encuentra la red:** el hub debe estar en la misma red que la Mac; una red de invitados suele separar los equipos.

Nunca pongas letreros de salida ni luces de emergencia en un hub.
