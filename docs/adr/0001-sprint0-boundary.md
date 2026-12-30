# ADR 0001 · Límite de Sprint 0

## Contexto

La arquitectura 1.2 describe un sistema amplio de motores, mientras este sprint se limita a H0 y prohíbe audio de estudio, interfaz del estudio, IPC y procesamiento en tiempo real.

## Opciones

- Preparar únicamente contratos, persistencia y sondeos de hardware.
- Adelantar componentes del motor para facilitar futuras pruebas de integración.

## Decisión

Implementar solo los contratos de datos, esquema SQLite v1.0, enumeración/captura diagnóstica y escucha de puertos. Tauri queda como ventana vacía. La captura de audio de `nexus-probe` es una herramienta de comprobación y no es un motor de audio.

## Consecuencias

H0 puede reunir evidencia de dispositivos y persistencia sin validar rendimiento de una sesión. La latencia se marca pendiente si no se ejecuta el ensayo físico definido por la arquitectura.
