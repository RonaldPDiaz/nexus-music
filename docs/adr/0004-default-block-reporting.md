# ADR 0004 · Reporte del bloque por defecto

## Contexto

El probe debe reportar el bloque predeterminado del dispositivo. CPAL expone una configuración por defecto y un rango de búfer soportado, pero el backend WASAPI de este equipo no presenta un tamaño efectivo fijo que el probe pueda identificar como bloque predeterminado.

## Opciones

- Publicar el mínimo o el punto medio del rango como bloque por defecto.
- Devolver un bloque solo cuando el driver expone un valor fijo y usar null cuando no lo expone.

## Decisión

`default_block_frames` es null cuando no hay tamaño fijo verificable. La herramienta no deriva un bloque efectivo a partir del rango. La frecuencia de muestreo por defecto y el formato de muestra se conservan por separado cuando CPAL los expone.

## Consecuencias

Los informes de este equipo no contienen una cifra de bloque predeterminado para WASAPI. H0 debe registrar por separado el tamaño de bloque efectivo al abrir la configuración real de la sesión.
