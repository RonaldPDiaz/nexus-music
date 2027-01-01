# ADR 0005 · Runtime F0 individual

## Estado

Aceptado para el recorrido individual de F0. No habilita las prestaciones aplazadas en los apartados 9 y 13 de Arquitectura 1.2.

## Contexto

El panel H0 y `nexus-probe` ya usan CPAL 0.18.2, midir 0.11.2 y SQLite mediante rusqlite 0.32.1. F0 necesita una ruta nativa comprobable sin cargar plugins externos ni añadir una dependencia RT no evaluada.

## Decisiones

- El callback CPAL prefiere la salida WASAPI `Main 1/2 (MiniFuse 2)` y usa otro endpoint MiniFuse solo si Main no está disponible. Exige F32 estéreo a 48 kHz y solicita 256 frames fijos. La aplicación informa el dispositivo realmente abierto. No cambia el formato si la apertura falla.
- La autoridad del transporte es un contador de muestras incrementado por el callback de salida. El mínimo usa BPM 122, compás 4/4, loop de un compás, metrónomo y voces sinusoidales básicas para notas MIDI.
- El callback no reserva memoria, toma locks ni realiza I/O. El control entra por una SPSC fija de 32 comandos. Cada entrada MIDI conectada tiene una SPSC de 1024 eventos. Las colas rechazan al llenarse y cuentan pérdidas fuera del hilo de audio mediante atómicos.
- Los mensajes MIDI de canal se anclan a la muestra de audio observada al llegar. Los perfiles SOFTWARE/HYBRID aceptan todos los puertos admitidos, AKAI filtra MPC Studio y MPK Mini, y NOVATION filtra LKMK3/Launchkey. No se incorporan mapas específicos de controles ni SysEx.
- La toma física abre MiniFuse Input 1/2 a 48 kHz, F32 estéreo con `BufferSize::Default` de CPAL. El callback copia las muestras a una SPSC preasignada. Un hilo escritor independiente convierte a WAV PCM16 little-endian. La cola llena se registra como discontinuidad.
- CPAL/WASAPI puede emitir `A buffer underrun or overrun occurred.` al iniciar o durante captura. Los dos primeros callbacks de datos de F0 y los primeros 250 ms del probe se consideran ventana de arranque. Un xrun dentro de esa ventana se conserva en el diagnóstico, pero no cambia el estado de la toma. Un xrun posterior, o muestras descartadas por saturación de cola, da `ok_con_discontinuidades` cuando hay frames válidos. Cero frames o un error distinto de xrun, que se trata como pérdida/no disponibilidad del dispositivo, da `fallo`.
- El tamaño efectivo con `BufferSize::Default` lo eligen CPAL y WASAPI según el endpoint y el modo compartido del sistema. No se promete un tamaño concreto ni continuidad temporal exacta. CPAL reporta el error, pero no ofrece un conteo fiable de frames omitidos para reconstruir el hueco, así que la toma se conserva con aviso y sin interpolar audio.
- Tauri transporta comandos de control y snapshots de estado. Las consultas periódicas de la interfaz no gobiernan el transporte. CPU y latencia se publican como ausentes (`--`) hasta que exista una medición definida y verificada.
- `.nmp` es SQLite. El guardado reemplaza pistas, clips y tomas en una transacción inmediata y la apertura reconstruye el documento mínimo. Los controles reciben una ruta explícita, sin dependencia de `localStorage` ni de un diálogo externo.

## Consecuencias y límites

La ruta prueba audio nativo, transporte por muestras, MIDI genérico, captura física y una sesión recuperable. La síntesis es una señal de referencia mínima. No se afirma latencia, CPU, sincronía duplex, ausencia de pérdidas durante una sesión larga ni compatibilidad con bloques fuera de la capacidad del driver. R0, VST3, ASIO, F2 y F3 permanecen diferidos.

La apertura WASAPI requiere un equipo con MiniFuse 2 conectado y su configuración F32/48 kHz disponible. Las pruebas offline no abren hardware. Se tolera el xrun de arranque porque algunos endpoints WASAPI lo notifican al preparar/reanudar el stream antes de estabilizar las entregas. La ventana es deliberadamente acotada, por lo que xruns posteriores permanecen visibles y no se silencian. Antes de declarar el hito F0 completo, ejecutar la sesión física prolongada y revisar `midi_events_dropped`, discontinuidades y reapertura del proyecto.
