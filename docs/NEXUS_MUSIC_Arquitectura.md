# Arquitectura, motores, comunicación, formatos y plan de fases — NEXUS MUSIC

**Especificación previa a implementación · Revisión 1.2 · 29 de diciembre de 2026**

**Cambios de 1.1 respecto a 1.0**

- **Añadidas** · 13, 14 y 15.
- **Modificadas** · 1, 2, 4, 5, 8 y 11.
- **Intactas** · 3, 6, 7, 9, 10 y 12.

El apartado 5.1 rige la latencia por fase. El 13 separa el itinerario individual del plan completo del 9. Los formatos permanecen en 1.0.

Las reglas y cifras siguientes son decisiones propuestas para revisión. Los límites de aceptación son objetivos sin medir. Los supuestos se identifican expresamente. Las fuentes enlazadas respaldan hechos externos, sin certificar todavía los binarios que se distribuirán.

## 1. CONTRATOS DE MOTORES

**Convención.** Cada firma tiene la forma `operación(entradas) → salida`. Los resultados de control admiten error. En tiempo real (RT) se devuelve un estado numérico y se escribe en memoria previamente reservada. Las dependencias enumeran llamadas directas admitidas, además de tipos comunes. Consumir datos publicados por otro motor no concede permiso para invocarlo. El arranque inyecta canales y servicios. Project ordena comandos y emite solicitudes por esos canales. Los motores no se llaman en sentido inverso para completar una petición.

| Motor | Responsabilidad | Firma abstracta · entradas → salidas | Datos y unidades | Errores propios | Dependencias permitidas |
|---|---|---|---|---|---|
| Project | Autoridad de edición, revisiones e historial | `aplicar(Comando, RevBase) → Rev, Cambios` | ID, revisión u64, secuencia u64 | Conflicto, formato, disco | SQLite, archivos y validadores puros |
| Audio | Dispositivo, reloj y ejecución por bloque | `procesar(Contexto, Plan, Entrada) → Salida, EstadoRT` | f32 planar, Hz, muestras | Dispositivo perdido, plazo | CPAL, WASAPI, ASIO, Sequencer, plan preparado |
| MIDI | Puertos, perfiles, notas activas y retorno físico | `traducir(Paquete, Perfil, Ancla) → Eventos, Retorno` | bytes, canal, nota, ns, muestras | Puerto perdido, desborde | midir, adaptadores de equipo |
| DSP | Síntesis, efectos y modulación | `procesar(Voces, Entradas, Parámetros) → Bloque, EstadoRT` | f32, Hz, dB, s, fase normalizada | Valor no finito, voz agotada | Procesadores propios o artefactos aprobados |
| Graph | Validar y compilar conexiones | `preparar(Grafos, Capacidades, Config) → Plan, Latencias` | canales, muestras, bytes | Tipo, ciclo, presupuesto | Descriptores puros de nodos y adaptadores |
| Sequencer | Transporte, tempo, clips, escenas y agenda | `programar(Rango, Mapa, Eventos) → Agenda` | ticks, muestras, BPM, fracciones | Tiempo inválido, evento tardío | Mapas inmutables y reloj suministrado |
| Plugin | Explorar, alojar y restaurar instancias | `intercambiar(Instancia, Bloque, Eventos) → Bloque, Eventos, EstadoRT` | ID, bytes, f32, muestras | Incompatible, cuelgue, caída | Puente IPC, VST3 SDK y CLAP en proceso aislado |
| Sampling | Capas, cortes, afinación y precarga | `leer(Zona, Voz, Rango) → Bloque, EstadoRT` | muestras, cents, velocidad | Recurso ausente, precarga | Caché reservada y lector asíncrono |
| Recording | Captura multipista y cierre de tomas | `capturar(Sesión, Bloques, Eventos) → Tramos, Toma` | índice de muestra, frames válidos, bytes | Cola llena, disco, discontinuidad | Colas de captura y escritor de archivos |
| Mixing | Canales, envíos, retornos y máster | `mezclar(Buses, Rutas, Curvas) → Salidas, Medidas` | f32, dBFS, LUFS, dBTP | Ruta, canales, saturación | DSP, búferes del plan |
| Video | Índice temporal, decodificación y sincronía | `localizar(Medio, Tiempo) → Cuadro, PTS` | fotograma, PTS entero, base racional | Códec, índice, cuadro tardío | FFmpeg LGPL, lector de medios |
| Spatial | Posición, recintos y distribución espacial | `espacializar(Fuentes, Oyente, Salida) → Canales` | m, m/s, radianes, f32 | Geometría, disposición | DSP y escena preparada |
| AI | Análisis y propuestas sobre una revisión | `proponer(Selección, Rev, Permisos) → Propuesta, Recursos` | ID, confianza 0–1, rangos | Modelo, permiso, obsolescencia | Python y ONNX Runtime en servicio separado |
| Script | Validar fuentes y declarar puertos | `analizar(Fuente, Contrato) → Descriptor, Solicitud` | UTF-8, bytes, línea y columna | Sintaxis, permiso, interfaz | Analizador propio, protocolo de Faust |
| Build | Compilar, empaquetar y verificar artefactos | `construir(Definición, Destino, Inventario) → Artefacto, Informe` | versión, plataforma, huella | Compilación, licencia, prueba | Script, Graph, Faust externo, CMake, SDK del destino |
| Game Audio | Eventos, transiciones y reproducción embebida | `avanzar(Estado, Eventos, Ancla) → Estado, Acciones` | ns, muestras, m, valores tipados | Versión, evento fuera de orden | Adaptador Godot y subconjunto portable del plan |
| Export | Renderizar y publicar una revisión fija | `entregar(Rev, Rango, Perfil) → Archivos, Informe` | muestras, fps racional, canales, bytes | Recurso, licencia, sincronía | Graph, Audio offline, Video, Build, Game Audio, FFmpeg |

**Puertos canónicos.** Cada extremo declara ID estable, dirección, clase, tipo, unidad, cardinalidad, frecuencia de actualización y dominio temporal. Cada bloque de B frames que empieza en la muestra s cubre `[s, s + B)`. Un evento en el extremo derecho pertenece al siguiente bloque.

| Clase | Representación | Tiempo y semántica |
|---|---|---|
| Audio | f32 planar finito por canal, amplitud lineal, disposición explícita | B frames consecutivos a la frecuencia del proyecto. Un frame contiene una muestra por canal. |
| MIDI | Origen lógico, grupo, canal, clase, ID de nota, número, valor entero y resolución original. SysEx por referencia acotada | Muestra absoluta i64, desplazamiento u32 y ordinal. Una liberación sigue la identidad de la pulsación original. |
| Modulación | Escalar o vector f32, unidad y polaridad | Valor por bloque, rampa o señal por muestra. Declarar interpolación y combinación aditiva o multiplicativa. |
| Automatización | ID de parámetro o acción, valor tipado, curva, dominio y prioridad | Puntos musicales o absolutos resueltos a muestra antes del bloque. Las acciones discretas no se interpolan. |
| Eventos IA | ID de tarea, revisión base, objetivos, resultados referenciados y operaciones propuestas | Entrega asíncrona. Solo una propuesta validada puede producir eventos musicales futuros. |

**Compatibilidad.** Conectar salida a entrada de la misma clase, tipo, unidad y dominio. Cada entrada admite un productor salvo mezcla o fusión explícita. Los adaptadores declaran coste, transformación, pérdidas y latencia. Se requieren para canales, remuestreo, escalas, MIDI a control, envolvente de audio a modulación y cambios de reloj. Una propuesta de IA solo entra por Project. Rechazar conversiones ambiguas. Por muestra se aplican base o automatización, gesto según modo de escritura, modulación, límites y suavizado en ese orden. Resolver empates por prioridad declarada y ordinal estable.

**Control.** Comando = versión, ID idempotente, proyecto, revisión base, origen, operación, destino y datos. Project responde confirmado, rechazado, pendiente o conflicto. Una repetición devuelve el resultado previo. Los eventos llevan revisión, secuencia y causa. Un salto solicita resincronización. Las tareas largas añaden cancelación, entradas por huella y revisión de origen. El puente Tauri transporta control y telemetría. Project también admite `abrir(Origen) → Rev`, `guardar(Rev) → Confirmación`, `deshacer(Rev) → Rev` y `rehacer(Rev, Rama) → Rev`. Las revisiones confirmadas son inmutables. Rust valida en la frontera los contratos compartidos con TypeScript estricto.

**Errores.** Registro = código estable, motor, severidad, objeto, revisión, instante, causa y acción recuperable. Un aviso permite continuar. Un rechazo revierte la transacción completa. Un fallo local aísla la ruta y conserva su estado. Un fallo de dispositivo detiene ordenadamente el transporte y rescata la toma. RT emite solo códigos y contadores acotados. El supervisor amplía el diagnóstico fuera de RT. Una entrega con errores de integridad nunca se publica como correcta.

**Cumplimiento de dependencias.** La columna de dependencias es la lista de llamadas autorizadas. El arranque entrega por separado lectores de datos inmutables y capacidades de invocación. Las publicaciones transportan valores o IDs, nunca funciones ni acceso al servicio. Rust limita visibilidad y enlaces entre motores. TypeScript estricto distingue lectura y comando. CI compara la matriz con dependencias Rust, importaciones TypeScript y enlaces C++ y falla ante una arista adicional.

En ejecución, el receptor nativo verifica identidad del canal establecida al arrancar, operación, objeto y revisión. Se rechaza por defecto con `DEPENDENCIA_DENEGADA` antes de mutar. En RT solo existen rutas ya validadas en el plan. **Prueba F0.** Audio puede pedir una agenda a Sequencer. Un consumidor de la misma agenda sin esa capacidad debe fallar al intentar enlazar la llamada y, por IPC, recibir rechazo sin cambio de revisión. Repetir la comprobación por cada nuevo motor.

## 2. FORMATO DE PROYECTO

**Formato 1.0.** Un directorio de trabajo contiene un único archivo de entrada `nombre.nmp` en SQLite, recursos `media/`, capturas abiertas `recovery/`, derivados reconstruibles `cache/` y entregas `exports/`. SQLite conserva el estado canónico y las referencias a contenidos inmutables. Una carpeta portable `nombre.nmpack` contiene una copia consistente del documento y los recursos autorizados. Se importa como proyecto de trabajo nuevo. No exige otra base ni rutas absolutas.

**Notación de esquemas para los apartados 2 y 3.** Cada fila define un registro lógico. Sin sufijo = obligatorio. `?` = opcional. `[]` = colección ordenada que puede estar vacía. `Ref` identifica por ID estable un registro del tipo indicado por el campo. Los nombres solo sirven de etiqueta. Texto UTF-8, booleanos, enteros i64 salvo tipo explícito, cantidades finitas y racionales con denominador positivo. En el puente de control los enteros de 64 bits viajan como texto decimal exacto. La versión del esquema es un par mayor.menor. La versión externa se conserva literalmente. Cada registro referenciable tiene ID único en su colección. Los archivos externos llevan tamaño y huella de contenido. Campos condicionales exigidos cuando se cumple su condición.

| Registro | Campos persistidos |
|---|---|
| Raíz | formato, versiónEsquema, prestacionesRequeridas[], versión mínima de lectura, versión del escritor, idProyecto, nombre, creación y modificación UTC, revisión activa, rama activa, ajustes, inventario, secuencias[], pistas[], clips[], tomas[], grafos[], instrumentos[], instancias[], curvas[], escenas[], mezclas[], perfiles[], destinos[], espacios[], resultadosIA[], historial, extensiones?, autor?, notas? |
| Ajustes | Hz del proyecto, resolución en ticks por negra, disposición de salida, origen en muestras, secuencia activa si existe, semilla de generación, modo de sincronía, perfil de escucha? |
| Secuencia | nombre, mapa de tempo[], cambios de compás[], pistasRef[], marcadores[], regiones[], bucle?, imagen?, preentrada? |
| Tiempo y mapas | Posición = dominio y valor entero. Música en ticks, audio en muestras, imagen en PTS con base racional y medioRef. Segmento de tempo = tick inicial, BPM inicial y final, forma constante o lineal en ticks, fin si rampa. Compás = tick, numerador, denominador. Marcador o región = inicio, fin exclusivo si región, nombre, clase, vínculo a imagen? |
| Pista | clase audio, MIDI, instrumento, video, grupo, retorno o máster, nombre, entrada lógica?, destinoRef?, canalMezclaRef?, clipsRef[], grafoRef?, modo de monitorización, armado solicitado, instanciaRef? |
| Clip | inicio, duración positiva en su dominio, desplazamiento fuente, fuente = recursoRef, tomaRef o eventos[], bucle?, fundidos?, ganancia?, transposición?, estiramiento?, transformaciones[], tramos seleccionados[] |
| Evento MIDI y toma | Evento = posición, ordinal, mensaje del apartado 1, duración para nota completa, expresión[]. Toma = puerto lógico, pistaRef, inicio, tramos[], canalización, compensación aplicada, discontinuidades[], estado, tomaOrigen?. Cada tramo identifica recurso o eventos, inicio y longitud válida. |
| Grafo e instancia | Grafo = definición de nodos y enlaces del apartado 3. Instancia = definiciónRef y versión fijada o ID externo con formato y versión del plugin, buses, bypass, parámetros[], estadoBinarioRef?, latencia declarada, sustituto de audio? |
| Automatización y mezcla | Curva = objetoRef, parámetroRef, unidad, dominio, modo y puntos ordenados con valor y forma. Mezcla = canales[], buses[], másterRef, monitores[]. Canal = disposición, ganancia, panorama, mute, solo, inserciones[], salidas[], envíos con nivel y posición pre/post, entradas laterales[], posiciónEspacial? |
| Escena y perfil | Escena = asignaciones pista/clip, acciones[], cuantización, retorno al montaje y siguiente escena?. Perfil = rol, capacidades, zonas[], bancos[], enlaces del apartado 3 y reglas de retorno[]. Las conexiones físicas se resuelven localmente. |
| Inventario | recursos[], dependencias[], licencias[]. Recurso = tipo, ubicación embebida/relativa/enlazada, clave o ruta, tamaño, huella, licenciaRef, formato, origen?, metadatos de audio o imagen aplicables, derivadoDe?. Dependencia = clase, identificador, versión, destino, necesidad, huella si se incluye, licenciaRef. |
| Imagen y espacio | Imagen = recursoRef, flujo, base temporal, inicio PTS, fps racional si constante, numeración SMPTE, origen, marcas[], diálogos[] con texto, personaje, idioma, rango y tomasRef. Espacio = oyente, ejes, posiciones, orientaciones, emisores[], recintos[], obstáculos[], trayectorias[] y disposición de altavoces. |
| Destino | clase, versión, selección, perfil. Audio o video = rango, canales, frecuencia, profundidad o códec, colas y pistas separadas. Instrumento = definiciónRef, revisión, formato, plataforma y arquitectura. Juego = estados[], estado inicial, parámetros tipados[], eventos[], capas[], bucles[], transiciones con condición, prioridad, cuantización, fundido y recursosRef[]. |
| Historial y procedencia | Ramas con punta y cursor. Revisiones con padre?, secuencia, operación, inversa o instantánea, dependencias retenidas y fecha. Resultado de IA aceptado = revisión de origen, selección, modelo y versión, recursos o ediciones concretas, semilla?, instrucciones si se autoriza. |

**Invariantes.** Cada clip pertenece a una sola pista, que mantiene el orden de sus clips. Una escena solo los referencia. Todo ID referenciado existe o figura en el inventario como dependencia externa sin resolver. Los mapas comienzan en el origen musical, sin solapes, con BPM positivo. Se propone una resolución inicial de 960 ticks por negra. Cada objeto conserva su dominio al cambiar el tempo. Los tiempos absolutos de grabación permanecen fijos salvo estiramiento explícito. No se persisten claves, permisos vigentes, rutas de drivers ni procesos activos.

**Guardado y recuperación.** Un escritor confirma cada edición compuesta en una transacción y registra su inversa. Crear un punto de recuperación cada 30 s con cambios, al cerrar una toma y al guardar. Primero estabilizar y verificar recursos, después confirmar referencias. Registrar tramos de captura recuperables cada segundo. Al reabrir, validar la última revisión íntegra, recuperar tramos completos en una toma aparte y marcar huecos. Si falla el disco, detener la captura afectada y preservar lo escrito. Deshacer mueve el cursor al padre. Rehacer elige un descendiente. Una edición después de deshacer crea una rama. El número de secuencia de confirmación siempre avanza, incluso al mover el cursor, para detectar comandos obsoletos. Retener originales mientras una revisión conservada los referencie.

**Portabilidad.** Recorrer desde la revisión elegida todas las referencias, incluidos presets, scripts, muestras, estados y videos. Copiar una vez por huella, convertir vínculos en rutas relativas internas, verificar el paquete y registrar exclusiones. No incluir binarios externos sin permiso. El paquete declara si incluye historial o solo una instantánea inicial. Al abrir, resolver por identificación y huella, nunca solo por nombre. Conservar referencias ausentes, ofrecer revinculación verificada o sustitución registrada. Permitir edición degradada y bloquear solo entregas que exijan lo faltante.

**Migración.** Conservar el original. Validar versión, integridad y espacio, migrar una copia por pasos registrados, verificar referencias, duración y recuentos y activar solo al confirmar. Un fallo conserva la versión inicial. Preservar campos opcionales desconocidos. Si se desconoce una versión mayor o una prestación obligatoria, permitir inspección sin escritura o rechazar la apertura si la lectura no es segura.

**Resolución musical.** Elegimos 960 pulsos por negra (PPQ) para los proyectos nuevos. A 120 BPM una negra dura 500 ms. A 480, 960 y 1920 PPQ, un tick dura respectivamente 1,0417, 0,5208 y 0,2604 ms. Las tres rejillas representan tresillos y quintillos exactos. A 960 también caben 64 divisiones iguales de la negra, con 15 ticks cada una. A 480 requieren 7,5. Duplicar a 1920 beneficia la edición más fina, sin alterar el reloj de muestras. Se admite esa resolución cuando la fuente la requiera.

**Intercambio con otros DAW.** Leer el PPQ declarado en el archivo, ya que puede variar incluso al [exportar desde Cubase](https://www.steinberg.help/r/cubase-pro/16.0/en/cubase_nuendo/topics/track_handling/track_handling_export_options_for_midi_files_r.html). Escalar cada posición absoluta por el cociente destino/origen con aritmética racional. Conservar el recurso original y su división. En un proyecto vacío se puede adoptar el PPQ de origen. Si el destino obliga a redondear, usar el entero más cercano con empate al par, conservar el orden e informar de colisiones o notas que pierdan duración antes de confirmar. Verificar ida y vuelta exacta 480 → 960 → 480 y error máximo de medio tick de destino por extremo en conversiones no exactas. No cuantizar por esa vía audio ni marcas de imagen.

## 3. ESQUEMA DE DEFINICIÓN DE INSTRUMENTO

**Formato 1.0.** La definición usa las convenciones del apartado 2. La clave es `idInstrumento + versión + revisión`. Un proyecto fija esa revisión. El contenedor intercambiable `.nmi` conserva una definición y su inventario en una base SQLite autónoma con recursos embebidos. Los medios enlazados deben resolverse para declarar el instrumento autónomo. Las instancias solo almacenan ajustes particulares.

| Registro | Campos y restricciones |
|---|---|
| Definición | versiónEsquema, versiónInstrumento, revisión, nombre, autor, clase instrumento/efecto, entradas[], salidas[], grafoRaíz, subgrafos[], parámetros[], voces, presets[], interfaz?, MIDI[], zonas[], dependencias[], licencias[], destinos[], descripción?, extensiones? |
| Grafo y nodo | Grafo = nodos[], conexiones[], puertos públicos[]. Nodo = tipo, versión, puertos[], configuración tipada, parámetrosRef[], estadoInicial?, subgrafoRef?, fuenteRef?, recursosRef[], latencia, duración de cola, destinos admitidos[]. |
| Puerto y conexión | Puerto según apartado 1. Conexión = nodo y puerto emisor, nodo y puerto receptor, orden, habilitación, transformaciónRef?, retardo explícito en muestras si hay realimentación. Adaptadores identificables y versionados. |
| Parámetro y macro | ID interno permanente, IDs públicos por formato, tipo, unidad, mínimo, máximo, valor inicial, paso?, opciones para enumeración, escala, suavizado en ms, automatizable, destinos[] con curva, profundidad y modo. Prohibido reutilizar IDs retirados. |
| Voces y muestras | Polifonía, prioridad, sustitución, pedal y liberación. Zona = muestraRef, raíz MIDI, rangos de nota y velocidad, afinación en cents, inicio y fin en muestras, bucle?, fundido?, grupo de alternancia?, capa?, ganancia. |
| Preset e interfaz | Preset = nombre, versión de definición, valores por ID y recursosRef[]. Interfaz = versión del contrato, controles[] con parámetro o acción, rango, conversión y recursos autorizados. Solo metadatos de enlace. |
| MIDI | Rol de entrada, canal o comodín, clase de mensaje, número?, banco?, zona?, modo absoluto/relativo, curva, destino, prioridad, respuesta física? Las liberaciones conservan el destino original aunque cambie el banco. |
| Fuente programable | Lenguaje, bytes originales UTF-8, huella, versión del compilador, opciones permitidas, importaciones resueltas con versión y huella, contrato de puertos y parámetros. Obligatoria para un nodo Faust. |
| Dependencia y licencia | Inventario del apartado 2 más componente padre, alcance de uso, derechos, atribución, evidencia, estado por destino y fecha de revisión según apartado 8. |

**Autoridad.** Editar cables o macros modifica solo enlaces y valores. El fuente Faust se guarda sin reformatear ni reconstruirlo desde el grafo. Cambiar el código produce un borrador con diagnóstico y comparación de puertos. Conservar conexiones compatibles por ID. Para puertos retirados exigir reasignación o eliminación explícita. Si falla la compilación, conservar el borrador separado y la última revisión activa íntegra. Los binarios y el código generado se pueden reconstruir.

**Migración y validación.** Separar evolución del esquema de cambios musicales. Migrar una copia con correspondencia de IDs para presets, control MIDI y automatización. Mantener instancias antiguas fijadas hasta aceptar el cambio. Antes de compilar verificar unicidad, tipos, rangos, valores finitos, ciclos, presupuesto, muestras y bucles, código e importaciones, destinos y licencias. Tras compilar comparar puertos declarados, estado, salida de referencia y dependencias efectivas.

## 4. ESTRATEGIA DE PROCESOS Y TIEMPO REAL

**Ejecución.** Audio solicita un bloque desde las salidas activas (pull). Graph prepara fuera de RT un orden topológico de rutas alcanzables, incluidas capturas y envíos laterales. Cada nodo se evalúa una vez por intervalo requerido. MIDI y controles se insertan por tiempo (push). Solo se corta un ciclo en una línea de retardo explícita positiva. Si el retardo es menor que B, subdividir el componente en tramos de longitud máxima igual al menor retardo que rompe sus ciclos. Rechazar ciclos instantáneos y ciclos entre procesos con menos retardo que la tubería IPC. Eliminar las aristas diferidas debe dejar un grafo acíclico.

**Actualización.** Preparar recursos y plan fuera de RT. Publicar una generación en el siguiente límite de bloque. Transferir estado compatible, liberar notas huérfanas y retirar el plan anterior fuera de RT después del acuse del consumidor. Un plan inválido nunca sustituye al vigente.

| Canal | Transporte y dueño | Regla bajo presión |
|---|---|---|
| Interfaz a control | Mensajes Tauri tipados. Un despachador nativo consolida productores. | Rechazo o espera fuera de RT. La interfaz no comparte punteros del motor. |
| Control y MIDI a audio | Una cola circular lock-free de productor único y consumidor único por productor nativo. Audio fusiona por instante y ordinal. | Reservar salidas de nota y parada. Si se agotan, marcar reinicio de notas del origen mediante bandera independiente. Contabilizar toda pérdida. |
| Audio a control y grabación | Colas independientes preasignadas para medidas, incidencias y tomas. | Omitir medidas antiguas. Ante pérdida de captura detener esa toma, registrar hueco y avisar. |
| Audio a plugin y retorno | Dos anillos lock-free por instancia en memoria compartida. Un escritor por anillo. | Descartar resultados vencidos, aplicar sustitución y registrar plazo incumplido. Nunca esperar al proceso. |

**IPC de plugins.** Un proceso por instancia, escáner desechable y canal de gestión separado. Negociar versión, generación, frecuencia, B máximo, buses, capacidades e identidad. Cada ranura contiene generación, secuencia, inicio, frames válidos, canales, recuentos, offsets de eventos y regiones de muestras. Índices atómicos de publicación y consumo con orden liberación/adquisición verificados entre procesos. Ningún puntero cruza el límite. Validar capacidades, tamaños y offsets antes de leer. La respuesta al bloque n vence al comienzo de n+1. El plan usa un bloque interno fijo B, reserva B muestras por salto y adapta bloques variables del dispositivo con un búfer cuya demora se mide.

El canal de gestión admite negociar, preparar, activar, suspender, guardar, restaurar y cerrar con ID de petición y acuse. El supervisor serializa fuera de RT el estado opaco con formato, ID, versión, tamaño y huella, junto con parámetros y última secuencia aplicada. Capturar en punto seguro o suspender la instancia con sustitución temporal. Un efecto fallido usa señal seca con demora equivalente cuando sea compatible. Un instrumento fallido produce silencio y libera notas. Tres plazos consecutivos perdidos, salida del proceso o ausencia de pulso durante 1 s provocan aislamiento. Reiniciar una vez con generación nueva, restaurar estado confirmado y eventos de control posteriores, sin repetir pulsaciones antiguas. Segundo fallo deja la instancia en cuarentena.

**Compensación de latencia (PDC).** Para cada entrada sincronizada calcular su llegada acumulada en muestras, incluidos adaptadores, anticipación e IPC. En cada convergencia tomar la llegada máxima y retrasar cada entrada por la diferencia. La salida suma latencia del nodo a ese máximo. Aplicar también a rutas paralelas, sidechain, retornos, MIDI generado, automatización vinculada y audio grabado. Excluir la demora musical intencional y las aristas de realimentación de la compensación recursiva.

Para una nota secuenciada que debe oírse en t, inyectar en t menos la demora restante hasta la salida, contando los retardos de alineación una vez y reservando prearranque. El MIDI emitido por un procesador conserva la marca de tiempo de origen y añade su demora declarada. Ejemplo a B = 128, una ruta de 145 muestras frente a otra de 32 exige añadir 113 a la segunda. La entrada física futura no puede anticiparse. En directo, alinear al trayecto elegido, excluir del monitor procesadores que excedan el presupuesto con aviso y conservarlos para la mezcla. Registrar tiempo original y corrección calibrada por separado. Un cambio de latencia fuerza recalcular el plan y conmutar en un punto seguro.

**Disciplina RT.** Prohibidos reservar o liberar memoria, redimensionar, destruir objetos de coste incierto, bloquear, esperar IPC, acceder a disco o red, ejecutar consultas, registrar texto, compilar o inferir. Preasignar voces, colas, retardos y memoria temporal. Comprobar que los atómicos son lock-free en cada destino. El reloj de audio gobierna la imagen. Separar posición monotónica de procesamiento de la posición musical que puede saltar o repetirse.

**Aislamiento.** Compilador Faust externo, herramientas de construcción y plugins con permisos mínimos del sistema, directorio temporal privado, entradas autorizadas de solo lectura, red desactivada por defecto y límites de memoria, CPU y tiempo. Prohibir opciones o rutas arbitrarias, importaciones no declaradas y ejecución automática al abrir. Probar el DSP generado en un proceso restringido. El código de usuario permanece aislado durante su ejecución salvo promoción explícita tras validación. Contabilizar su IPC. Si el aislamiento requerido falla, bloquear la carga y conservar la definición.

**Offline.** Clonar revisión, estados, semillas y recursos. Reloj virtual por muestras, precarga, interpolación de mayor calidad y sobremuestreo solo donde se admita, con PDC recalculada, prearranque y colas de efectos. Admitir espera acotada de plugins fuera de RT. Para un plugin exclusivo de tiempo real exigir pasada sincronizada o pista consolidada. Un fallo cancela la publicación. Separar el perfil de equivalencia del perfil de calidad superior.

### 4.1. MODELO DE SEGURIDAD

**Amenazas y frontera.** Tratar como hostiles un plugin y su estado, un proyecto compartido con medios enlazados, un modelo importado, el código Faust ajeno o generado y sus importaciones. Proteger tomas, archivos, credenciales, dispositivos, claves de firma e integridad del plan frente a lectura, modificación, ejecución o consumo de recursos no autorizados. Se presupone íntegro el sistema operativo y el supervisor instalado. La procedencia declarada no concede permisos.

Abrir compartidos en lectura restringida. Verificar tamaños, huellas y destinos reales de rutas antes de importar. Rechazar escapes de la raíz y vínculos ambiguos. Exigir autorización independiente para resolver material externo. Solo el supervisor concede acceso a recursos concretos. El escáner y cada instancia se confinan antes de cargar el binario. Faust recibe únicamente fuentes e importaciones aprobadas. Su salida se valida antes de ejecutar o empaquetar. Una promoción requiere revisión de la huella exacta y nueva aprobación al cambiarla.

| Plataforma | Perfil obligatorio del proceso subordinado |
|---|---|
| Windows | [AppContainer](https://learn.microsoft.com/es-es/windows/win32/secauthz/implementing-an-appcontainer) de privilegios mínimos, sin capacidades de red. Permisos explícitos para leer entradas y escribir únicamente en área privada. Heredar solo los canales necesarios. [Job Object](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) para limitar procesos, memoria y CPU y finalizar el grupo al cerrar. |
| Linux | [bubblewrap](https://github.com/containers/bubblewrap) con espacios separados de usuario, procesos, red y montajes. Raíz mínima, dependencias de solo lectura, temporales privados, sin directorio personal ni sockets de sesión. [seccomp](https://docs.kernel.org/userspace-api/seccomp_filter.html) con lista permitida distinta para compilador y reproductor. Supervisor con cuotas y plazo. |
| macOS | Auxiliar firmado con [App Sandbox](https://developer.apple.com/documentation/security/app-sandbox), contenedor privado y permisos mínimos, sin red, micrófono ni acceso general a documentos. Entregar recursos por descriptores limitados. Mantener validación de bibliotecas en el núcleo. Si un plugin exige una [excepción](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.disable-library-validation), evaluarla solo en el auxiliar de plugins y repetir las pruebas. |

**Sin confinamiento comprobado**, denegar exploración, carga, compilación o inferencia afectada, registrar causa y conservar la sesión en edición segura. No degradar a ejecución con permisos del usuario. Antes de habilitar cada plataforma, comprobar lectura de una muestra autorizada y denegación de archivo ajeno, escritura exterior y red. Forzar expiración de cuota y ausencia de sandbox. Registrar resultados por plataforma y perfil.

**CI y divulgación.** En cada cambio revisar inventario transitivo, versiones, huellas, avisos de seguridad y análisis estático de Rust, TypeScript y C++. Bloquear cambios sin procedencia, nuevos errores de análisis y vulnerabilidades altas o críticas aplicables sin resolver. Registrar responsable, evaluación y prueba de regresión. Antes de la primera distribución habilitar contacto privado de seguridad, confirmar recepción en tres días hábiles y clasificar en siete. Coordinar con el informante corrección y aviso que indique versiones afectadas, mitigación y fecha. Ante daño activo, adelantar el aviso de protección. No publicar datos privados del informe.

## 5. OBJETIVOS DE RENDIMIENTO Y CRITERIOS DE ACEPTACIÓN

**Supuesto R.** Equipo de referencia propuesto con Windows x64, 8 núcleos físicos, 32 GB, almacenamiento de estado sólido e interfaz con dos entradas, dos salidas, retorno físico y ASIO estable. Fijar en fase 0 modelo exacto, sistema, firmware, driver, modo de energía, herramientas y versiones. Repetir aparte por WASAPI. Un resultado solo acredita la configuración ensayada.

**Carga R1.** 48 kHz, B = 128, estéreo. Ocho pistas de muestras mono con ocho voces sostenidas diferentes por pista, 16 pistas estéreo en reproducción y dos entradas mono en grabación. Un efecto externo activo por pista estéreo, en paralelo, ocho VST3 y ocho CLAP aislados, con ganancia y un filtro por canal, latencia interna cero, versiones y presets fijados. Un bus común y monitorización por software. R0 sustituye los ocho CLAP por VST3. Medir tres ejecuciones de 30 minutos tras 60 s de estabilización y exigir los límites en cada una. Sin pérdidas, plazos vencidos ni sustituciones durante las pruebas positivas.

| Objetivo propuesto | Límite | Cómo se acepta |
|---|---|---|
| Latencia en vivo | Máximo observado de 12 ms de ida y vuelta | Con R0 y R1, dividir 1.000 impulsos por ejecución entre referencia externa y entrada física. Capturar simultáneamente referencia y salida monitorizada por software, sin retorno directo del dispositivo. Correlacionar ambas señales y comunicar mediana, p99 y máximo. |
| Polifonía | Mínimo 64 voces sostenidas | Registrar voces activas y comprobar contribución de cada tono en la salida. Ningún robo prematuro ni nota retenida tras liberación y cola. |
| Plugins | Mínimo 16 instancias activas | Confirmar que las 16 procesan señales no nulas, responden a automatización y restauran el estado al reabrir. |
| CPU | Máximo 50 % del equipo en cualquier ventana de 1 s | Sumar tiempo CPU del estudio y sus procesos normalizado por capacidad lógica. Además, p99,9 del tiempo de proceso de audio ≤ 70 % del plazo y ningún bloque ≥ su plazo. Plazo = frames solicitados / frecuencia. |
| Arranque | Máximo 8 s | Cinco inicios, cada uno tras reiniciar el sistema, catálogo ya indexado, proyecto vacío. Desde iniciar el proceso hasta el primer bloque válido y recepción MIDI. Documentar por separado exploración inicial. |
| Compilación | Máximo 5 s para DSP y 90 s para el par VST3/CLAP | Diez compilaciones limpias locales con herramientas instaladas. Instrumento fijo de ocho voces, dos osciladores por voz, ADSR, filtro y ocho parámetros. Medir desde solicitud hasta prueba sonora DSP y hasta ambos binarios verificados localmente. Excluir certificación en DAW. |

Los mínimos de capacidad no son topes de proyecto. El tiempo de bloque de R1 es 2,667 ms. La prueba de retorno debe incluir la ruta bajo ensayo exactamente una vez, sin realimentación. Medir aparte el tiempo desde recepción MIDI hasta salida para cada perfil.

### 5.1. OBJETIVOS INTERMEDIOS DE LATENCIA

**Precedencia de la revisión 1.1.** Para cerrar fases, esta tabla sustituye únicamente los umbrales de latencia tempranos de los apartados 5 y 9. Se mantiene el resto de sus criterios. El objetivo de 12 ms se exige desde F3, cuando se repiten R0 y R1. Son presupuestos de ingeniería, pendientes de medición.

| Fase | Máximo observado de ida y vuelta | Ensayo y motivo |
|---|---|---|
| F0 | 24 ms | Proyecto mínimo del apartado 9, 48 kHz y B = 256. Permite caracterizar ambos drivers y la primera frontera IPC con bloques de 5,33 ms. |
| F1 | 18 ms | R0 a 48 kHz y B = 128. Reducir el bloque a 2,67 ms y verificar mezcla, captura, PDC y las 16 instancias bajo carga. F2 conserva este límite. |
| F3 | 12 ms | R0 y R1 con B = 128. Exigir el límite final con ambos formatos y limitar la demora acumulada de la ruta monitorizada. F4 y F5 conservan este límite. |

En F0, el plazo del bloque se evalúa con B = 256. Aplicar por separado a ASIO y WASAPI el método de 1.000 impulsos por ejecución, tres ejecuciones de 30 min y 60 s de estabilización. Publicar máximo, p99, bloque efectivo y plazos perdidos por driver. Si uno falla o no puede ensayarse, consignar pendiente la combinación y el cierre completo. Los recortes del apartado 13 no convierten un ensayo parcial en una fase aprobada.

## 6. PLATAFORMAS Y FORMATOS OBJETIVO

| Destino | Decisión de alcance | Consecuencia arquitectónica |
|---|---|---|
| Windows x64 | Primera plataforma de aceptación. Concentra las dos rutas de audio acordadas. | CPAL con WASAPI y ASIO bajo el acuerdo correspondiente. Aislar drivers, tamaños de bloque y rutas nativas. Probar cada ruta por separado. |
| macOS | Segunda plataforma, posterior a la aceptación inicial. Priorizar equipos con demanda y hardware de prueba disponibles. | Mantener reloj y proyectos independientes del sistema. Compilar, aislar y probar binarios locales por arquitectura. Revisar firma y distribución antes de publicar. |
| Linux | Tercera plataforma, una vez fijada una configuración reproducible. | Validar backend de CPAL, transporte MIDI, memoria compartida, paquetes y rutas de búsqueda. No asumir equivalencia con el driver de Windows. |
| VST3 | Alojamiento desde fase 0. Exportación de instrumentos y efectos desde fase 3. | Puente C++ limitado al SDK. IDs estables por clase y parámetro, buses, eventos, estado, latencia y validador. |
| CLAP | Alojamiento y exportación en fase 3. | Adaptador independiente, negociación de extensiones y expresión por nota. Mantener el mismo significado de parámetros que en VST3. |
| AU | Pospuesto a la validación en macOS. | Reservar identificación y traducción de estado. Sin promesa de compatibilidad hasta disponer de adaptador y pruebas. |
| LV2 | Pospuesto a la validación en Linux. | Separar descripción, puertos, recursos y empaquetado del núcleo. |
| MIDI | MIDI 1.0, SysEx y retorno físico desde fase 0. MIDI 2.0 pospuesto. | Preservar grupo, resolución y expresión en el modelo. Verificar transporte y equipos antes de habilitar 2.0. Señalar conversiones con pérdida. |

En Godot, el editor negocia versión y capacidades. El adaptador recibe eventos con sesión, secuencia, instante, emisor y valor. Descarta duplicados y al reconectar solicita el estado vigente. El paquete final incluye solo recursos, reglas y procesadores portables.

El contrato común usa identificadores y unidades especificados, con longitudes explícitas y sin exponer estructuras internas de Rust o C++ al otro lado. Un proyecto puede abrirse con una instancia ausente. El binario compilado para un sistema jamás se considera automáticamente portable a otro.

## 7. ESTRATEGIA DE PRUEBAS

**Regla de evidencia.** Cada ejecución identifica revisión, equipo, versión de herramientas, driver, proyecto, binarios, recursos por huella, configuración, resultado y archivos de comparación. Una prueba sin evidencia queda pendiente. No actualizar una referencia de audio sin revisión y motivo registrado.

| Prueba | Procedimiento y aceptación |
|---|---|
| Golden exacto | Renderizar dos veces señales y proyectos deterministas con misma compilación, arquitectura, semilla y perfil, sin dither aleatorio. Comparar muestras decodificadas y longitud bit a bit contra la referencia aprobada. Cero diferencias. |
| Golden tolerante | Para rutas numéricas equivalentes entre compilaciones, igualar frecuencia, canales y longitud. Por canal, error absoluto máximo ≤ 0,00001 y RMS del error ≤ 0,000001 respecto a amplitud unitaria. Cero valores no finitos. Versionar referencias distintas si cambia el algoritmo. |
| Cancelación o null test | Invertir la polaridad de una de dos rutas equivalentes y sumar. Tras compensar solo la latencia declarada, exigir cero digital en bypass exacto o residual RMS ≤ −120 dBFS en la ruta tolerante. No realinear después para ocultar fallos. |
| PDC y tiempo | Impulsos y notas en posiciones 0, B−1 y B. Ramas paralelas, cadena lateral, MIDI transformado, dos saltos IPC, latencias 0, 17, 128 y 511 muestras, cambio de tempo y bucle. Error interno cero muestras en eventos programados e impulsos deterministas de retardo entero. Medir la ruta física aparte según apartado 5. |
| Fallo de plugin | Interrumpir, congelar y devolver estado inválido en una instancia durante reproducción y toma. Diez repeticiones por fallo y formato. Verificar sustitución al primer vencimiento, aislamiento según apartado 4, continuidad de las demás pistas, restauración o cuarentena y reapertura sin notas colgadas. |
| Fuzzing de entradas | En entorno aislado, mutar proyectos, definiciones, muestras y video, incluyendo truncados, tamaños incoherentes, ciclos y referencias fuera de raíz. Mínimo 10.000 entradas por familia en cada versión candidata. Casos de hasta 1 MiB, límite de 2 s por entrada y 256 MiB adicionales por proceso. Incumplir un límite falla la prueba. Cero caídas del estudio, escrituras fuera de destino o bloqueos sin límite. Conservar semilla y caso mínimo de cada fallo. |
| Persistencia | Interrumpir guardado, migración y cierre de toma en cada punto de confirmación. Abrir en otra ruta, sin caché y con una dependencia ausente. Verificar última revisión completa, tramos recuperables, huecos señalados y retorno al estado anterior al deshacer. |
| Sincronía audiovisual | Probar 24, 25 y 30000/1001 fps, material de tasa variable y salto entre escenas. Marcadores asignados al cuadro esperado, error de presentación ≤ un cuadro y sin deriva acumulada superior a un cuadro en 30 min. |

**Matriz mínima para exportaciones en Windows x64.** Usar instalaciones autorizadas y registrar versión exacta del anfitrión en cada celda. I = instrumento. E = efecto.

| DAW real | VST3 | CLAP |
|---|---|---|
| Cubase | I + E | Fuera de la matriz |
| [REAPER](https://www.reaper.fm/about.php) | I + E | I + E |
| [Bitwig Studio](https://www.bitwig.com/learnings/plug-in-hosting-crash-protection-in-bitwig-studio-20/) | I + E | I + E |

Cada combinación exige detección, apertura, dos instancias independientes, entrada de notas o audio, automatización, preset, guardar y reabrir, cambio de frecuencia y renderizado. Probar 44,1 y 48 kHz, con bloques de 128 y 512 cuando el host lo permita. Documentar cualquier combinación no disponible como pendiente. El [validador VST3](https://github.com/steinbergmedia/vst3_dev_portal/blob/main/src/pages/What%2Bis%2Bthe%2BVST%2B3%2BSDK/Validator.md) complementa las diez combinaciones de producto y anfitrión. La validación de un DAW adicional no sustituye otra celda.

## 8. GESTIÓN DE LICENCIAS COMO COMPUERTA DE CI

**Registro por revisión y destino.** Build recorre desde el instrumento sus grafos, fuentes, bibliotecas, plantillas, código generado, recursos, modelos, dependencias transitivas y artefactos enlazados. Cada hallazgo registra padre y origen, versión o revisión exacta, huella, titular, texto de licencia y evidencia, uso como herramienta, vínculo, copia o recurso, modificaciones, derechos de distribución, obligaciones, avisos, destinos, responsable y fecha de revisión.

**Decisión automática.** El exportador local y la integración continua (CI) comparan el inventario aprobado con los insumos resueltos antes de compilar y con el paquete real después de construir. La condición más restrictiva domina. Exportable con avisos exige comprobar que se incluyeron los textos y demás materiales exigidos. Requiere revisión y bloqueado impiden publicar. Una dependencia desconocida, evidencia caducada o cambio de huella vuelve a revisión. Registrar informe por artefacto. El bloqueo afecta al destino implicado, sin borrar el proyecto ni impedir una edición legítima.

| Componente → alcance | Resultado por defecto | Evidencia para liberar |
|---|---|---|
| Fuentes y grabaciones propias | Exportable | Autoría y derechos registrados, incluida autorización de intérpretes cuando proceda. |
| [Faust](https://faustdoc.grame.fr/manual/faq/) como compilador independiente | Exportable para la salida propia | Separar herramienta de código generado. Si se distribuye el compilador, revisar por separado cumplimiento de [LGPL](https://github.com/grame-cncm/faust/blob/master-dev/COPYING.txt). |
| [Bibliotecas Faust](https://faustlibraries.grame.fr/contributing/), funciones y arquitecturas | Requiere revisión | Revisar importaciones transitivas, excepciones de generación, versiones y modificaciones. Bloquear licencias incompatibles con el destino. |
| [VST3 SDK](https://github.com/steinbergmedia/vst3sdk/blob/master/LICENSE.txt) y [CLAP](https://github.com/free-audio/clap/blob/main/LICENSE) | Exportable con avisos para versiones MIT verificadas | Conservar copyright y licencia. Revisar componentes adicionales y submódulos por separado. |
| [VSTGUI](https://github.com/steinbergmedia/vstgui#license) | Exportable con avisos | Retener condiciones y descargo BSD aplicables. Sin atribuir respaldo al proveedor. |
| [ASIO SDK](https://forums.steinberg.net/t/asio-sdk-proprietary-licensing-faq/1044024) | Requiere revisión | Para el host propietario, archivar acuerdo aplicable y comprobar alcance. Excluir del plugin cuando el DAW ya gestiona el dispositivo. |
| [FFmpeg](https://ffmpeg.org/legal.html) | Requiere revisión | Probar configuración LGPL sin componentes GPL ni nonfree, revisar vínculos, fuentes, avisos y códecs para el destino. |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) y modelos | Exportable con avisos para el motor MIT verificado. Modelos en revisión | Revisar por separado pesos, redistribución, restricciones de uso y términos sobre resultados. |
| Muestras o presets de terceros | Requiere revisión | Distinguir uso en mezcla de redistribución de muestras en instrumento o juego. Sin autorización exigible, bloquear ese contenido. |
| Binarios de plugins externos | Bloqueado para inclusión sin autorización | Mantener como requisito externo declarado. Una entrega autónoma no admite dependencias externas sin resolver. |
| Marcas VST, VST3, CLAP y AU | Requiere revisión | Separar nombre descriptivo, declaraciones de compatibilidad, logotipo y aval. Omitir distintivos sin autorización documentada. |
| Componente prohibido por política o licencia incompatible | Bloqueado | Retirar o sustituir y reconstruir. Un aviso no subsana incompatibilidad. |

### 8.1. CATÁLOGO DE MODELOS DE IA

Registro SQLite local en `<datos de usuario>/NEXUS MUSIC/models/catalog.sqlite`, esquema 1.0. Pesos fuera del proyecto, en `models/weights/<huella>/`. La identidad inmutable es modelo, versión y huella. Cada cambio de evidencia incrementa la revisión del catálogo. Migrar una copia y conservar la anterior. El proyecto solo guarda referencia, procedencia y resultados aceptados.

| Registro | Campos obligatorios |
|---|---|
| Modelo | ID, versión, huella, origen, proveedor, tarea, formatos de entrada y salida, ejecución y versiones compatibles, memoria máxima probada, plataformas y operaciones admitidas. |
| Derechos por destino | Titular, texto y versión de licencia, evidencia, fecha, revisor, permisos separados para uso de pesos, modificación, redistribución y uso comercial de resultados, restricciones, atribuciones y condiciones de datos. Cada permiso es permitido, prohibido o desconocido. |
| Admisión | Revisión, huella del lote de pruebas, resultado técnico, estado por destino, motivo y fecha. Estados candidato, aprobado, restringido, retirado o en cuarentena. |

**Alta.** Registrar procedencia y verificar la huella. Revisar condiciones antes de ejecutar. Probar aislado con entradas conocidas, límites de memoria y tiempo y salida conforme al contrato. Aprobar únicamente tareas y destinos ensayados. CI bloquea usos sin permiso acreditado. Si solo se prohíbe redistribuir pesos, excluirlos del paquete y evaluar aparte el resultado. Una nueva huella exige otra admisión. Retirar un modelo desactiva nuevas tareas y conserva las ediciones aceptadas.

**Vocabulario cerrado.** AI devuelve una propuesta con ID, modelo y huella, revisión base, selección autorizada, operaciones ordenadas y recursos provisionales. Se aplican los tipos y unidades de los apartados 1 a 3.

| Ámbito | Operaciones permitidas en la propuesta |
|---|---|
| Composición | `CrearPista(clase, destino)`, `InsertarClip(pista, posición, fuente)`, `ProponerNotas(clip, rango, eventos)` |
| Mezcla | `AjustarParametro(instancia, parámetro, valor, unidad)`, `EscribirCurva(destino, rango, puntos)` |
| Imagen y juego | `AñadirMarcador(secuencia, posición, clase)`, `ProponerTransicion(destino, origen, fin, condición, fundido)` |
| Instrumentos | `AgregarNodo(grafo, tipo, versión)`, `ConectarPuertos(grafo, salida, entrada)`, `AdjuntarBorradorFaust(nodo, recurso)` |

Project rechaza operaciones desconocidas, objetos ajenos a la selección, revisiones obsoletas y salidas fuera de rango. Validar el lote completo, preescuchar si procede y requerir aceptación explícita para confirmar una única transacción reversible. Prohibidas las órdenes de instalar, compilar, ejecutar, conceder permisos, borrar o publicar. Antes de cerrar F5, probar cada verbo con un caso válido y uno denegado.

## 9. PLAN DE FASES CON CRITERIOS DE SALIDA

**Nota de alcance.** En el escenario individual, los umbrales de latencia de F0 y F1 se rigen por el apartado 5.1 y el alcance de ambas fases por el apartado 13. Las pruebas de funciones diferidas se aplazan con ellas.

Cada fase conserva las pruebas aprobadas de fases anteriores. Las métricas de capacidad se aplican al conjunto de funciones ya disponible. Las cifras son umbrales propuestos. Una dependencia de hardware o verificación documental pendiente se registra como tal.

| Fase | Construcción y entregable mínimo | Fuera de esta fase | Demostración obligatoria de salida |
|---|---|---|---|
| 0 · Audio, MIDI, proyecto y host VST3 | Núcleo, contratos, dispositivos, canales RT, transporte mínimo, captura de una toma, SQLite, recuperación, perfiles y alojamiento VST3 aislado en el plan completo; diferido en el plan individual. Fijar equipo R. | Arreglo completo, sampler, Faust, CLAP y exportador. | Tres MIDI simultáneos y micrófono durante 30 min. Grabar, cerrar, reabrir y reproducir. Una instancia VST3 de instrumento y otra de efecto. Verificar fallo aislado, arranque ≤ 8 s y retorno físico ≤ 24 ms (ver 5.1) en ambas rutas de audio con el proyecto mínimo. |
| 1 · Secuenciador, mezclador y sampler | Piano roll, patrones, clips, escenas en directo, automatización, tomas, buses, mezcla, voz, capas, máster, exportación WAV y MIDI. | Edición libre de grafos, compilación y construcción de plugins. | En el plan individual, la demostración de H2 del apartado 13 sustituye a R0. En el plan completo, completar R0 con 16 VST3 y 64 voces. Pasar CPU, latencia, PDC, null, recuperación y reapertura. Reproducir una canción con cambio de tempo y bucle sin perder eventos. |
| 2 · Nodos y Faust | Edición de grafos tipados, DSP, modulación, automatización, contrato diferido de IA, editor de fuentes, proceso Faust y sustitución segura. | Generación de plugins distribuibles, video, inferencia. | Aprobar 20 grafos de referencia y rechazar 20 inválidos con causa. Cumplir tiempo DSP. Cambiar conexiones sin alterar los bytes de la fuente Faust y provocar fallo de compilación sin perder el plan activo. |
| 3 · Constructor y VST3/CLAP | Definición portable, presets, metadatos del panel, anfitrión CLAP, compilación nativa de instrumentos y efectos, control de licencias y entrega independiente. | Cine, conexión con juego e IA. | Construir instrumento y efecto en ambos formatos. Pasar R1, tiempos de compilación, matriz completa de DAW y los cuatro resultados de CI del apartado 8. Cargar las creaciones sin el estudio instalado. |
| 4 · Imagen y juego | Transporte audiovisual, ADR, Foley, espacio, mezcla multicanal y entrega de video. Adaptador Godot, prueba en vivo y paquete ejecutable en el juego. | Inferencia y conectores adicionales. | Pasar sincronía de 30 min. Sustituir audio preservando imagen compatible. Verificar canales con señales identificadas. Reproducir 100 eventos ordenados en Godot, desconectar el editor y repetir desde el paquete. Exigir la misma secuencia de estados y marcas musicales en ambas pasadas. |
| 5 · IA sobre API interna | Análisis, composición, asistencia de interpretación, voz, mezcla, imagen, juego y desarrollo DSP. Modelos locales, propuestas versionadas, aceptación y reversión. | Acceso autónomo al hilo RT, edición sin autorización y ejecución arbitraria. | Ejecutar 30 casos trazables sobre proyectos de prueba, incluidos resultados tardíos, conflicto de revisión y cancelación. Cero escrituras sin aceptación. Deshacer cada propuesta aceptada, reproducir sin modelo y repetir R1 con análisis activo. |

## 10. RIESGOS ABIERTOS Y DECISIONES PENDIENTES

| Supuesto o incógnita | Cómo se despeja y qué cambia si falla |
|---|---|
| R admite 12 ms con aislamiento y 16 procesos activos. | Fases 0 y 1 miden drivers y planificación. Si falla, identificar la ruta responsable y revisar el perfil de monitorización o la capacidad declarada. No relajar el límite silenciosamente. |
| Identidad y capacidades del Novation 49, MPK Mini, MPC Studio 2, micrófono e interfaz. | Fase 0 identifica versiones, puertos, alimentación, reloj y retorno físico. Comprobar presión, luces, bancos, rueda, pantalla y SysEx en el hardware. Si el micrófono tiene reloj independiente, medir deriva y validar sincronización antes de ofrecer captura conjunta. |
| Aislamiento de procesos compatible con plugins, activación y estado. | Medir excepciones por plugin sin conceder permisos globales. Si una instancia no se restaura, indicar incompatibilidad y conservar estado o audio consolidado. |
| Binarios autónomos y calidad equivalente. | Confirmar destino por sistema y arquitectura en fase 3. Un script que requiera recursos del estudio invalida la autonomía hasta resolverlos. |
| Formatos de video, modelos, canales físicos y kit de juego. | Fijar códecs, modelos, conjuntos de prueba y capacidades del adaptador antes de cerrar fases 4 y 5. Verificar consumo concurrente y derechos por recurso. |

**Verificación documental pendiente.** Distinguir evidencia pública de la comprobación del artefacto concreto.

| Expediente | Ya localizado | Pendiente antes de declarar conformidad |
|---|---|---|
| JUCE 9 | [EULA, apartados 1.4 y 1.12](https://juce.com/legal/juce-9-licence/) sobre productos que crean productos. | Archivar la edición aplicable y verificar ausencia de código, plantillas y dependencias transitivas en núcleo y exportador propietario. La exclusión se mantiene. |
| VST3 SDK 3.8.0 | [Anuncio de la versión y licencia MIT](https://forums.steinberg.net/t/vst-3-8-0-sdk-released/1011988). | Fijar revisión exacta, huella, LICENSE de la distribución 3.8.0 y submódulos. La rama actual por sí sola no acredita ese paquete. |
| Cmajor | [Licencia del motor](https://cmajor.dev/docs/Licence) y [destinos de generación](https://cmajor.dev/docs/PatchFormat). | Si se activa el adaptador opcional, revisar por destino código añadido, plantillas y derecho de redistribución. Hasta entonces queda fuera del paquete. |
| Faust | [Criterio del compilador](https://faustdoc.grame.fr/manual/faq/) y metadatos de bibliotecas. | Archivar licencia por función y biblioteca efectiva, excepción aplicable y plantilla de salida de la versión fijada. |
| Marcas | [Reglas de Steinberg](https://github.com/steinbergmedia/vst3sdk#trademark-and-logo-usage) y [referencia de Apple](https://developer.apple.com/licensing-trademarks/files/audio_units_guides_041505.pdf). | Confirmar vigencia y condiciones de VST, VST3, CLAP y AU para textos y logotipos por separado. Registrar autorización o prescindir de la marca gráfica. |

## 11. CONTRADICCIONES DETECTADAS EN LA BASE CONCEPTUAL

| Tensión o vacío | Mecanismo concreto de mitigación | Dueño | Fase de verificación | Criterio de cierre |
|---|---|---|---|---|
| Se exige intercambio lock-free con la interfaz, pero la frontera Tauri no garantiza esa propiedad. | Mantener Tauri en el tramo de control fuera de RT. Un único despachador nativo entrega eventos por colas acotadas. Verificar atómicos en el destino y saturar el puente con 10 veces la tasa de mensajes registrada durante un minuto de operación normal. | Integración | F0 y cada plataforma | 30 min sin esperas de audio, pérdida de liberaciones ni plazos vencidos. Si un atómico crítico usa bloqueo, el destino no se habilita. |
| El aislamiento añade demora y la PDC de MIDI en vivo no puede anticipar una tecla futura. | Separar MIDI anticipable de interpretación física. Al cambiar driver, búfer o plan sumar al retorno calibrado sin efectos la mayor demora adicional de monitor, incluidos IPC y PDC, sin contar dos veces el búfer. Confirmar por retorno físico. | Audio | F0, F1 y F3 | Informar «verificada», «estimada» o «fuera de objetivo», ms, límite y tramo dominante. Si excede, ofrecer omitir ese tramo solo en monitor y repetir. Solo verificar con medida dentro del apartado 5.1. |
| Un solo instrumento editable no implica conversión reversible de cualquier fuente a nodos. | Mantener la fuente original y editar por ID los enlaces y macros. Al cambiar el contrato generar un borrador y solicitar reasignación de puertos retirados. | DSP | F2 | Tras editar enlaces, guardar y reabrir, la huella de la fuente no cambia. Un error de compilación deja sonando el plan anterior. |
| Aceptar plugins en un grafo no garantiza que puedan empaquetarse dentro de otro producto. | Clasificar dependencias en incluidas, externas y prohibidas. Rechazar la etiqueta autónoma cuando se necesite una instalación externa. Ofrecer consolidación de audio como entrega distinta. | Plugins | F3 | Cargar el paquete autónomo en un equipo limpio. Un caso con plugin comercial sin permiso de redistribución debe bloquear la inclusión y señalar su ID. |
| Un proceso independiente limita el impacto de una caída, pero no garantiza confinamiento. | Aplicar los perfiles del apartado 4.1 antes de cargar entradas no confiables. Probar denegación efectiva y desactivar el mecanismo en un ensayo controlado. | Seguridad | F0, F2, F3, F5 y cada plataforma | Cada perfil supera la prueba positiva y las denegaciones. Con confinamiento ausente se registran cero ejecuciones del componente y la revisión se conserva. |
| Se pide un contrato de interfaz de instrumento y se excluye el diseño gráfico. | Limitar el contrato a ID, destino, unidad, rango, conversión y recurso autorizado. Verificarlo sin cargar un panel. | Integración | F3 | El 100 % de controles resuelve un destino válido. Un ID huérfano impide exportar. La restauración de presets funciona sin representación gráfica. |
| El editor de nodos llega después del anfitrión y la mezcla. | Usar en F0 y F1 el mismo formato de plan que consume F2. Comparar el plan de una sesión migrada con su equivalente creado con nodos. | Audio | F0 a F2 | Las dos rutas coinciden en orden causal, canales, latencias y resultado de cancelación del apartado 7. Una sola implementación de ejecución. |
| La reproducción fuera del estudio no puede depender de sus servicios de IA. | Fijar el perfil portable 1.0 descrito debajo. Rechazar nodos sin equivalente local y publicar la causa por ID. | Juego | F4 y F5 | Ejecutar los 100 eventos del apartado 9 sin estudio, red, modelos ni plugins externos. Coinciden estados y tiempos musicales. Una dependencia de inferencia en vivo impide la exportación portable. |

**Contrato portable 1.0 para Godot.** El manifiesto declara versión mínima del reproductor, revisión, frecuencia, tempo, recursos con huella y licencia, canales, estado inicial, eventos tipados, rangos, prioridades, semilla y capacidades requeridas. Se admiten audio consolidado, capas, mezcla de ganancias y panorama, bucles, fundidos, curvas calculadas previamente y transiciones cuantizadas. Los resultados MIDI o DSP sin reproductor equivalente se convierten en capas de audio antes de exportar. Excluir inferencia, fuentes ejecutables, accesos externos y dispositivos físicos. El reproductor valida versión, recursos y capacidades antes de sustituir el paquete activo. Ante un fallo conserva el anterior y devuelve el ID y motivo.

## 12. RESUMEN DE DECISIONES TOMADAS EN ESTE DOCUMENTO

**Nota de alcance.** Este resumen corresponde al plan completo del apartado 9. El alcance individual recortado se especifica en el apartado 13.

- Un único escritor de proyecto, revisiones inmutables, comandos idempotentes e historial ramificado.
- Documento SQLite `.nmp`, paquete portable `.nmpack` y definición intercambiable `.nmi`, con inventario verificado.
- Reloj por muestras, resolución musical inicial de 960 ticks por negra y tiempos de imagen racionales.
- Ejecución por demanda con planes preparados, eventos temporizados y cambio de generación al inicio del bloque.
- Un proceso por instancia externa, doble anillo compartido y una demora presupuestada de un bloque por salto.
- Windows x64 y MIDI 1.0 para la primera validación. CLAP como anfitrión en fase 3. Otros sistemas, AU, LV2 y MIDI 2.0 sujetos a sus pruebas.
- Cargas R0 y R1, matriz de diez combinaciones, umbrales medibles y compuerta documental por revisión y destino.
- Publicación de un reproductor de audio integrado en Godot, independiente del estudio y de los modelos usados para componer.
## 13. EQUIPO, ESFUERZO Y ESTRATEGIA DE RECORTE

**Escenario confirmado.** Una persona, tiempo parcial, tres a cinco años, sin financiación. Horas por semana por definir. Se toma TypeScript como disponible según la pauta indicada. Rust en tiempo real, C++ y SDK, Faust e ingeniería de audio quedan **por definir**. Una persona es el mínimo viable para el recorrido recortado. Asume todos los roles, uno por vez.

**Supuestos de planificación.** Se asignan 160 horas efectivas a cada persona-mes (PM). Los rangos son estimaciones iniciales de diseño, construcción y verificación en Windows, sin cifras históricas del equipo. El extremo optimista supone experiencia y equipo de ensayo disponibles. El pesimista incluye integración difícil y repetición de pruebas. No incluye esperas por financiación, aprendizaje desde cero ni los puertos posteriores a macOS y Linux.

La referencia de cuatro personas permite expresar reducciones a la mitad y a un cuarto. Cada columna conserva solo lo indicado dentro de su fase. El resto del alcance del apartado 9 queda pospuesto. En los recortes se mantienen las obligaciones de seguridad y conservación de datos. Los PM completos no se dividen automáticamente al reducir el equipo.

| Fase | PM completos, optimista / pesimista | Mitad, dos personas | Cuarto, una persona en este horizonte |
|---|---:|---|---|
| F0 | 8 / 14 | Windows, WASAPI, captura, tres MIDI y un VST3 aislado. Diferir ASIO y compatibilidad amplia. | Un dispositivo de audio, WASAPI, un controlador inicial, grabar y reabrir. Añadir los otros dos por MIDI genérico si pasan las pruebas. Diferir host, ASIO, luces y pantalla. |
| F1 | 10 / 18 | Secuencia lineal, sampler, mezcla estéreo y automatización básica. Diferir directo y edición vocal avanzada. | Ocho pistas combinadas de audio y MIDI, sampler sencillo, volumen, panorama y salida WAV/MIDI. Diferir escenas, máster avanzado y carga R0. |
| F2 | 8 / 14 | Grafo de audio, MIDI y modulación con Faust. Diferir macros complejas y generación asistida. | Grafo mínimo de entrada, sampler, ganancia y salida. Faust externo solo si queda capacidad y funciona el confinamiento. Diferir programación libre de grafos complejos. |
| F3 | 10 / 18 | Un instrumento y efecto VST3. Diferir CLAP y generalización del constructor. | Diferir alojamiento y exportación de plugins. Conservar instrumento nativo, preset y muestra propia. |
| F4 | 12 / 24 | Video de referencia, marcas, mezcla estéreo y un paquete Godot básico. Diferir enlace en vivo y multicanal. | Diferir video interno, doblaje sincronizado, espacialización y reproductor Godot. Entregar pistas WAV alineadas para uso externo. |
| F5 | 8 / 16 | Un modelo local y propuestas de notas. Diferir voz, imagen y desarrollo asistido. | Diferir inferencia y catálogo operativo. Conservar contrato de propuestas y edición manual. |
| Total | **56 / 104** | Estimar de nuevo al fijar el recorte. | Presupuesto independiente por hito, abajo. |

**Roles y condiciones de contratación.** Los dueños de la sección 11 son funciones. Seguridad, Plugins, Juego e IA se asignan por separado aunque se agrupen abajo. Sin presupuesto, una capacidad ausente aplaza el hito que depende de ella.

| Dueño | Habilidad y prueba de suficiencia | Hito que queda pendiente si falla |
|---|---|---|
| Integración | TypeScript estricto, Rust de control, contratos y SQLite. Guardar, reabrir, recuperar y deshacer. | Persistencia de F0. Resolver mediante aprendizaje antes de ampliar funciones. |
| Audio | Rust RT e ingeniería de audio. Medir plazos, retorno físico, sincronía y cancelación. | F0 y F1. Si no se logra la prueba inicial, priorizar formación o revisión especializada antes de continuar con audio en vivo. |
| Seguridad y plugins | Confinamiento por plataforma, IPC y C++ de SDK. Demostrar denegaciones y recuperación tras caída. | Host de F0 y exportador de F3. Si falta competencia, exigir apoyo especializado antes de distribuir o mantenerlos aplazados. |
| DSP | Faust, polifonía y análisis de señales. Comparar referencias y verificar puertos. | Scripts de F2. Hasta superar la prueba se limita el instrumento al sampler propio. |
| Juego e IA | Sincronía audiovisual, Godot, modelos y derechos. Validar paquete autónomo y propuestas reversibles. | F4 y F5. Requieren capacidad adicional demostrada o futura contratación. |

**Capacidad disponible.** Supuesto de 46 semanas por año y reserva del 25 % para formación, mantenimiento y fallos. PM netos = horas semanales × 46 × años × 0,75 / 160. Reemplazar la hipótesis por la media real tras ocho semanas.

| Horas semanales supuestas | Tres años | Cinco años | Recorte aplicable por el extremo pesimista |
|---|---:|---:|---|
| 8 | 5,18 PM | 8,63 PM | A tres años, H0 y H1. A cinco, hasta H3. |
| 12 | 7,76 PM | 12,94 PM | A tres años, hasta H3. A cinco, H4 y H5 si superan sus puertas. |
| 16 | 10,35 PM | 17,25 PM | A tres años, hasta H3 y H4 parcial. A cinco, H5 y margen de estabilización. |

**Itinerario individual.** Hasta medir la dedicación, comprometer solo H0 y condicionar H1 al resultado. Con 12 h semanales como hipótesis, dedicar el primer año a H0 e iniciar H1, el segundo a cerrar H1 e iniciar H2, el tercero a cerrar H2 y H3. Reservar el cuarto y el quinto para H4 y, si cabe, H5. Los hitos individuales no certifican las fases completas del apartado 9. Los presupuestos siguientes corresponden a trabajo adicional por hito.

| Hito | PM | Demostración que autoriza avanzar |
|---|---:|---|
| H0 · Viabilidad | 0,5–1 | Registrar ocho semanas de disponibilidad. Identificar equipos y permisos. Probar entrada MIDI, salida de audio y captura de 10 min sin pérdidas. Si falta equipo para medir retorno, dejar la latencia sin acreditar. |
| H1 · Sesión recuperable | 2–3 | Conservar una toma de micrófono y una pista MIDI de 30 min, reabrir y rescatar una captura interrumpida. Probar individualmente los controladores disponibles. El sandbox completo por plataforma puede quedar pendiente hasta disponer de apoyo especializado o de una prueba externa. Mientras tanto, H1 exige un directorio privado, red desactivada y límites de tiempo y memoria. Estas medidas no habilitan la ejecución de componentes no confiables. |
| H2 · Composición | 1,5–2 | Reproducir el arreglo de ocho pistas con muestras propias. Exportar WAV y MIDI y reabrir con notas y tiempos conservados. |
| H3 · Instrumento nativo | 0,75–1,5 | Guardar y recuperar un grafo mínimo, su preset y sus muestras. Comparar el audio de dos renderizados. Total acumulado H0–H3 de 4,75 a 7,5 PM. |
| H4 · Uso conjunto | 1,5–3 | Grabar los tres MIDI y micrófono 30 min, distinguir notas idénticas de dos puertos y recuperar una desconexión. Exportar pistas alineadas. Total máximo acumulado de 10,5 PM. |
| H5 · Faust acotado | 1–2 | Solo con dominio y confinamiento acreditados. Compilar un efecto propio y conservar el anterior tras un error. Total máximo acumulado de 12,5 PM. |

Cada ocho semanas, comparar horas consumidas, evidencia y capacidad restante con el coste pesimista del siguiente hito. Si no cabe, estabilizar el último entregable. Si el aprendizaje supera la reserva, retirar H5 primero y H4 después. No financiar ni presuponer contratación, certificados o licencias de prueba. Una prueba externa inaccesible queda pendiente.

## 14. OPERACIÓN, DISTRIBUCIÓN Y CICLO DE VIDA

**Política propuesta.** Uso personal local durante el recorrido individual. Para una publicación futura, licencia propietaria de uso perpetuo por versión mayor, sin cuenta ni suscripción obligatoria. El autor conserva los derechos sobre sus aportes. Las dependencias conservan sus condiciones. Antes de distribuir, publicar términos que distingan programa, proyectos del usuario, plantillas redistribuibles y plugins exportados. Precio, titular legal y gastos de certificación por definir. Ninguna compra forma parte del plan individual.

| Plataforma | Instalación y publicación directa | Prueba de liberación |
|---|---|---|
| Windows | Instalador de escritorio generado con Tauri. Firmar ejecutables propios, auxiliares e instalador mediante [Authenticode con sello de tiempo](https://learn.microsoft.com/en-us/windows/desktop/SecCrypto/time-stamping-authenticode-signatures). | En una instalación limpia verificar firma, editor esperado, arranque, actualización y desinstalación sin pérdida de proyectos. |
| macOS | Firmar componentes y aplicación con [Developer ID](https://v2.tauri.app/distribute/sign/macos/), activar ejecución reforzada y enviar a [notarización](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution). Adjuntar el comprobante al contenedor distribuido. | Verificar firma y comprobante sin conexión y repetir la prueba de confinamiento con los permisos finales. |
| Linux | Paquete autocontenido compatible con Tauri y firma separada verificable con clave pública publicada. | Validar firma, arquitectura, acceso a audio y perfil de confinamiento en la distribución declarada. |

**Canal y actualizaciones.** Tres estados de entrega, local, prueba voluntaria y estable. Distribución directa desde un único sitio oficial por definir. Mantener la rama local cuando falte una credencial de publicación. Los usuarios firman sus propios plugins con sus credenciales. Las claves del producto jamás se entregan al constructor.

El [actualizador de Tauri](https://v2.tauri.app/plugin/updater/) comprobará, a petición del usuario, plataforma, versión, firma y compatibilidad del esquema. No instalar durante grabación, reproducción, compilación ni exportación. Guardar y verificar una copia previa a cualquier migración. Si falla el arranque de prueba, restaurar el binario anterior y reabrir la copia compatible. Ensayar paquete alterado, corte de descarga y reversión en cada versión. No modificar proyectos ni plugins de terceros durante la desinstalación.

**Operación y soporte.** Versionar el producto con mayor, menor y corrección, independientemente de los formatos. Atender la estable vigente y mantener correcciones críticas para la estable anterior durante 90 días tras un cambio mayor, sujeto a capacidad confirmada antes de publicar. Avisar fin de soporte y proporcionar ruta de migración. Mantener el uso local de la versión instalada.

**Privacidad.** Informes de fallos y telemetría tienen consentimientos independientes, revocables y desactivados de origen. Registrar localmente versión, motor, código de error, tiempos y contadores. Eliminar rutas, identificadores personales y nombres de proyectos. Excluir grabaciones, MIDI, fuentes, claves y volcados completos. Mostrar el contenido antes del envío de fallos. Borrar pendientes al revocar y eliminar informes remotos en 30 días. Sin receptor y política publicados, ningún envío. Verificar cero transmisiones de diagnóstico con ambas opciones desactivadas.

**Accesibilidad y localización.** Español inicial. Externalizar mensajes y unidades, conservar números y tiempos canónicos en disco. Verificar que abrir, armar, grabar, detener, guardar, recuperar y exportar funcionan por teclado y con lector de pantalla. Exigir nombres y estados accesibles, ausencia de dependencias exclusivas de color o audio y cero cambios de tiempo o valor al alternar separador decimal.

## 15. GLOSARIO Y DIAGRAMA DE CONJUNTO

| Término | Significado en esta especificación |
|---|---|
| Revisión | Estado confirmado e inmutable de un proyecto o instrumento. La revisión documental y la versión de formato se numeran aparte. |
| Generación | Identificador de una ejecución del plan o proceso. Permite descartar respuestas anteriores tras sustituirlo. |
| Plan preparado | Orden de procesadores, rutas, tiempos y memoria ya validados para ejecutar bloques. |
| Presupuesto | Límite asignado a una ruta o tarea, con unidad y método de medición. |
| Puerto | Extremo tipado de entrada o salida con unidad, dirección y dominio temporal. |
| Adaptador | Conversor explícito de representación, unidad o reloj que declara coste y pérdidas. |
| Capacidad | Permiso limitado a una operación y recurso que entrega el coordinador. |
| Bloque y RT | Conjunto de frames procesado bajo un plazo de tiempo real impuesto por la frecuencia y el dispositivo. |
| IPC y cola lock-free | Canales entre procesos y mecanismo de intercambio sin bloqueos mutuos. En RT se exige además trabajo acotado por operación. |
| PDC | Demora añadida a rutas más rápidas para alinear su llegada con la más lenta. |
| PPQ | Pulsos por negra que determinan la rejilla musical. |
| DSP | Procesamiento digital de señales para síntesis, transformación o medición. |
| Huella | Identificador obtenido del contenido para detectar cambios y verificar el recurso seleccionado. |
| Compuerta | Comprobación con evidencia que habilita o impide una transición concreta. |
| Cuarentena | Estado que impide ejecutar un componente y preserva sus referencias para diagnóstico. |
| Perfil portable | Conjunto versionado de recursos y operaciones que el reproductor de destino puede ejecutar autónomamente. |
| PM | Persona-mes de esfuerzo. En el apartado 13 equivale a 160 horas efectivas. |

**Flujos principales de los 17 motores.** Las flechas continuas representan datos de ejecución. Las discontinuas representan control, planes y resultados diferidos. Una flecha no autoriza una llamada directa. Audio sigue el reloj del dispositivo. Su retorno desde Mixing representa la entrega a salida, sin realimentación de señal.

```mermaid
flowchart TD
    AI["AI"] -.->|propuestas| P["Project"]
    P -.->|selección| AI
    P -.->|fuentes| S["Script"]
    S -.->|solicitud| B["Build"]
    B -.->|artefacto validado| G["Graph"]
    P -.->|revisión| G
    G -.->|plan| A["Audio"]
    P -.->|montaje| Q["Sequencer"]
    M["MIDI"] -->|eventos| Q
    Q -->|agenda| A
    A -->|captura| R["Recording"]
    R -.->|tomas| P
    A -->|bloques| D["DSP"]
    A -->|notas| T["Sampling"]
    T -->|voces| D
    D -->|señal| H["Plugin"]
    D -->|ruta directa| X["Mixing"]
    H -->|retorno| X
    P -.->|reglas| J["Game Audio"]
    J -->|eventos| Q
    J -->|posiciones| Z["Spatial"]
    D -->|fuentes| Z
    Z -->|canales| X
    X -->|salidas| A
    Q -->|posición| V["Video"]
    V -->|imagen| E["Export"]
    X -->|mezcla| E
    B -.->|plugins| E
    J -.->|paquete| E
```
