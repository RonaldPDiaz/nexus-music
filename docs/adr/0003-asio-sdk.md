# ADR 0003 · Compilación de CPAL con ASIO

## Contexto

La característica ASIO de CPAL 0.18.2 requiere el SDK de Steinberg durante la compilación. No hay un SDK instalado en el entorno y el descargador invocado por `asio-sys` falla aquí antes de compilar. La construcción reproducible del workspace también debe funcionar sin depender de ese SDK propietario.

## Opciones

- Activar siempre la característica ASIO y bloquear compilación hasta provisionar el SDK.
- Compilar CPAL con los backends disponibles en la instalación y reportar honestamente cualquier backend ausente.

## Decisión

La compilación base no activa ASIO. `audio list` informa los hosts que CPAL expone realmente. En este entorno ASIO y WDM no están expuestos y no se fingirá enumeración. La compilación opcional con ASIO se pospone hasta provisionar una copia autorizada del SDK y validar su integración.

## Consecuencias

El binario base puede compilarse sin el SDK. La evidencia de este entorno solo caracteriza los backends efectivamente expuestos por CPAL y no satisface la comprobación ASIO de H0.
