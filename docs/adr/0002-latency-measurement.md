# ADR 0002 · Evidencia de latencia física

## Contexto

La revisión 1.2 exige medir retorno físico con 1.000 impulsos, tres ejecuciones de 30 minutos y 60 segundos de estabilización. El CLI además admite parámetros abreviados para ensayos rápidos, pero no define un cableado de loopback ni selección independiente de entrada y salida.

## Opciones

- Inferir la latencia a partir del tamaño de bloque o del búfer anunciado por el driver.
- Implementar captura duplex sin identificar y validar una ruta de retorno física.
- Registrar el ensayo como pendiente hasta disponer de un método y ruta verificables.

## Decisión

No convertir bloques o estimaciones del driver en mediciones. La orden `latency run` registra pendiente y una causa explícita hasta contar con salida de referencia, entrada monitorizada y correlación cruzada sincronizada.

## Consecuencias

La orden devuelve código distinto de cero y deja evidencia auditable. No certifica F0. Su implementación diagnóstica futura deberá validar cableado, sincronización, estabilización y duración antes de publicar estadísticas.
