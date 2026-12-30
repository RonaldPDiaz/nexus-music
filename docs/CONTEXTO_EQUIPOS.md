**CONTEXTO PARA DEEPSEEK — EQUIPOS E INSTRUMENTOS DE NEXUS MUSIC**

El programa se desarrollará inicialmente para aprovechar los siguientes equipos físicos que ya posee el usuario.

### 1. Hardware disponible

| Equipo | Función prevista |
|---|---|
| **Akai MPC Studio 2 (MKII)** | Percusión, sampling, secuenciación, pads RGB, presión, tira táctil, transporte y control de escenas. |
| **Akai MPK Mini** | Interpretación melódica, bajos, sintetizadores, pads y control de parámetros. |
| **Novation Launchkey 49** | Teclado principal, composición, interpretación a dos manos, instrumentos orquestales y mezcla. |
| **Micrófono** | Grabación de voces, instrumentos acústicos, ambientes, efectos cinematográficos y creación de muestras propias. |

Quedan por confirmar las generaciones exactas del MPK Mini y del Novation, además del modelo del micrófono y la interfaz de audio.

### 2. Modos de funcionamiento

- **Modo AKAI:** MPC Studio 2 + MPK Mini.
- **Modo NOVATION:** Launchkey 49.
- **Modo HYBRID:** los tres controladores MIDI simultáneamente.
- **Modo VOCAL:** micrófono y procesamiento de audio.
- **Modo FULL STUDIO:** todos los equipos simultáneamente.
- **Modo CUSTOM:** asignaciones personalizadas.
- **Modo SOFTWARE:** funcionamiento sin dispositivos físicos.

### 3. Instrumentos virtuales que se pretende desarrollar

- Pianos acústicos y eléctricos.
- Bajos.
- Baterías electrónicas y acústicas mediante muestras.
- Instrumentos de percusión.
- Violines, violas, violonchelos y contrabajos.
- Instrumentos de viento y metales.
- Coros y texturas vocales.
- Sintetizadores analógicos virtuales.
- Sintetizadores FM, AM, granulares y wavetable.
- Instrumentos mediante modelado físico.
- Samplers personalizados.
- Instrumentos cinematográficos.
- Generadores de ambientes.
- Generadores de sonido procedural para videojuegos.
- Instrumentos experimentales programados por el usuario.

### 4. Métodos de creación de instrumentos

El programa deberá contemplar cinco métodos:

1. Construcción visual mediante nodos.
2. Programación mediante Faust.
3. Construcción utilizando grabaciones propias.
4. Generación asistida por inteligencia artificial.
5. Combinación de los cuatro métodos anteriores.

### 5. Interoperabilidad

Se pretende que el programa pueda:

- Recibir instrumentos y efectos VST3 y CLAP externos.
- Construir instrumentos virtuales propios.
- Exportar instrumentos y efectos propios como VST3 y CLAP.
- Crear instrumentos independientes.
- Exportar bibliotecas de muestras.
- Integrar sonido interactivo en Godot.
- Utilizar instrumentos propios en producción musical, cine y videojuegos.

### 6. Condición arquitectónica fundamental

Los controladores físicos deben ser independientes del motor de instrumentos. Cualquier instrumento virtual podrá asignarse a cualquiera de los tres controladores, individualmente o simultáneamente.

El sistema deberá permitir incorporar posteriormente equipos de otras marcas mediante adaptadores y perfiles MIDI.

**La intención es aprovechar completamente el hardware disponible sin depender obligatoriamente de MPC Software, MPC Beats, Ableton Live ni sus restricciones comerciales.**

Este es el alcance funcional completo del proyecto. La implementación respetará el plan individual progresivo establecido en la revisión 1.2 de la arquitectura. Todavía estamos en etapa de investigación y diseño. No comenzar a programar.
