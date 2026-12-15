Generado por `scripts/docs/verificar_docs.py`. No editar.

Fecha: 2026-12-15

## Resumen

| Tipo | Total | Con regla | Con caso de uso | Con componente | Con contrato | Con prueba | Sin cubrir |
|---|---|---|---|---|---|---|---|
| RF | 137 | 73 | 133 | 0 | 0 | 0 | 137 |
| RNF | 49 | 6 | 0 | 0 | 0 | 0 | 49 |

«Sin cubrir» = sin ningún caso de prueba que lo verifique.

## Matriz

### Requisitos funcionales

| Identificador | Título | Reglas | Casos de uso | Componentes | Contratos | Pruebas |
|---|---|---|---|---|---|---|
| RF-001 | Identidad del SKU de CVA | RN-052 | CU-002 | — | — | — |
| RF-002 | Códigos repetidos con la misma descripción | RN-053 | CU-004 | — | — | — |
| RF-003 | Código repetido con varias descripciones | RN-054 | CU-004 | — | — | — |
| RF-004 | Una sola regla de existencia de CVA | RN-028 | CU-002, CU-004 | — | — | — |
| RF-005 | Taxonomía única del catálogo | — | CU-002, CU-004, CU-007, CU-011 | — | — | — |
| RF-006 | Motor de reglas de clasificación | — | CU-001, CU-002, CU-004 | — | — | — |
| RF-007 | Cada lista clasifica con su propio dato | — | CU-001, CU-003 | — | — | — |
| RF-008 | CVA manda en la clasificación de un SKU compartido | RN-055 | CU-002 | — | — | — |
| RF-009 | Especificaciones a partir de la subcategoría y del texto | — | CU-001, CU-002, CU-004, CU-006 | — | — | — |
| RF-010 | Fusionar SKU duplicados, con simulación y respaldo | — | CU-009 | — | — | — |
| RF-011 | Reclasificar el catálogo, con simulación y respaldo | — | CU-009 | — | — | — |
| RF-012 | Sugerencia de clasificación al capturar | — | CU-006 | — | — | — |
| RF-013 | Captura PCH sobre un SKU existente | RN-058 | CU-006 | — | — | — |
| RF-014 | La subcategoría se corrige a mano y queda protegida | RN-056 | CU-007 | — | — | — |
| RF-015 | Catálogo con filtros de categoría y subcategoría | — | CU-011 | — | — | — |
| RF-016 | La subcategoría elegida fija el tipo de ensamble | — | CU-006 | — | — | — |
| RF-017 | Actualizar una cotización localiza la publicación de CVA por su clave | — | CU-015 | — | — | — |
| RF-018 | Los productos tipo «otro» llegan al carrito y a los extras | — | CU-013, CU-021 | — | — | — |
| RF-019 | El README describe las reglas del catálogo | — | — | — | — | — |
| RF-020 | Importar el Excel de un proveedor | — | CU-001, CU-002, CU-003 | — | — | — |
| RF-021 | Importar del feed XML de CVA por grupos | — | CU-004 | — | — | — |
| RF-022 | El catálogo completo del feed de CVA depende del horario | — | CU-004 | — | — | — |
| RF-023 | Informe de piezas agotadas tras importar | — | CU-001, CU-002, CU-004 | — | — | — |
| RF-024 | El catálogo muestra la mejor oferta y el inventario por proveedor | RN-030 | CU-011 | — | — | — |
| RF-025 | Alta manual o PCH desde el catálogo | — | CU-006 | — | — | — |
| RF-026 | Editar un producto con sus correcciones protegidas | RN-056 | CU-007 | — | — | — |
| RF-027 | Corregir a mano el precio o la existencia de una oferta de lista | RN-057 | CU-007 | — | — | — |
| RF-028 | Borrar un producto manual usado en cotizaciones se rechaza | — | — | — | — | — |
| RF-029 | Catálogos de valores normalizados | — | CU-010 | — | — | — |
| RF-030 | Normalizar títulos con IA, sin tocar la clasificación | — | CU-008 | — | — | — |
| RF-031 | Importar un catálogo en JSON | — | CU-005 | — | — | — |
| RF-032 | Crear una cotización de ensamble con su tipo | RN-012, RN-013 | CU-012 | — | — | — |
| RF-033 | Elegir una cotización de la lista | — | CU-012 | — | — | — |
| RF-034 | Selector de componentes por slot | RN-016, RN-023 | CU-013 | — | — | — |
| RF-035 | El selector solo ofrece productos utilizables | RN-026, RN-027 | CU-013, CU-014 | — | — | — |
| RF-036 | Fijar el proveedor de una partida desde el selector | RN-026 | CU-014 | — | — | — |
| RF-037 | Reemplazar una pieza que ya no sirve | — | CU-014 | — | — | — |
| RF-038 | Cantidades, quitar partidas y vaciar slots | RN-029 | CU-013 | — | — | — |
| RF-039 | Marcar una partida como usada o reacondicionada | RN-020 | CU-013 | — | — | — |
| RF-040 | Avisar de una partida por encima de la existencia | RN-029 | CU-013 | — | — | — |
| RF-041 | Agregar un producto nuevo desde el selector | — | CU-006, CU-013 | — | — | — |
| RF-042 | Validación del ensamble en vivo | RN-017, RN-024, RN-025 | CU-013 | — | — | — |
| RF-043 | Compatibilidad entre piezas en la validación | RN-021, RN-022 | CU-013 | — | — | — |
| RF-044 | Costo del ensamble en vivo | RN-031, RN-032 | CU-013 | — | — | — |
| RF-045 | Los slots muestran su obligatoriedad y la cobertura de la fuente | RN-024 | CU-013 | — | — | — |
| RF-046 | Selector de extras | RN-019 | CU-013 | — | — | — |
| RF-047 | Las partidas se guardan al cambiarlas | — | CU-013 | — | — | — |
| RF-048 | Ganancias solo con un ensamble confirmado | — | CU-016 | — | — | — |
| RF-049 | Ganancia por porcentaje | RN-033 | CU-016 | — | — | — |
| RF-050 | Precio objetivo | RN-034 | CU-016 | — | — | — |
| RF-051 | Ganancias y hoja comparten el porcentaje y el objetivo | — | CU-016 | — | — | — |
| RF-052 | Confirmar un ensamble | — | CU-017 | — | — | — |
| RF-053 | Aviso para verificar la existencia de PCH en fabricación | — | CU-018 | — | — | — |
| RF-054 | Actualizar una cotización | RN-006, RN-060 | CU-015 | — | — | — |
| RF-055 | Cambiar la referencia de una cotización | RN-012 | CU-025 | — | — | — |
| RF-056 | La barra de la cotización muestra su situación | — | CU-018, CU-024 | — | — | — |
| RF-057 | Cambiar el cliente de una cotización | RN-013 | CU-025 | — | — | — |
| RF-058 | Crear una cotización individual | RN-013 | CU-021 | — | — | — |
| RF-059 | Una cotización individual no vence ni se confirma | RN-003 | CU-021, CU-024 | — | — | — |
| RF-060 | Lista de cotizaciones individuales | RN-004 | CU-021, CU-024 | — | — | — |
| RF-061 | Buscar productos para el carrito | — | CU-021 | — | — | — |
| RF-062 | Cantidad limitada por la existencia de venta | RN-027, RN-029 | CU-021 | — | — | — |
| RF-063 | Operaciones del carrito | — | CU-021 | — | — | — |
| RF-064 | Orden de las partidas del carrito | RN-020 | CU-021 | — | — | — |
| RF-065 | Marca de usado en el carrito | RN-020 | CU-021 | — | — | — |
| RF-066 | Ganancia del carrito por porcentaje | RN-033 | CU-021 | — | — | — |
| RF-067 | Precio objetivo del carrito | RN-034 | CU-021 | — | — | — |
| RF-068 | Recálculo del carrito con los parámetros vigentes | — | CU-021 | — | — | — |
| RF-069 | Folio de la cotización individual | RN-008, RN-010 | CU-022 | — | — | — |
| RF-070 | Archivar y restaurar una cotización individual | RN-004 | CU-024 | — | — | — |
| RF-071 | Eliminar una cotización individual | RN-015 | CU-024 | — | — | — |
| RF-072 | Cliente y atiende de la cotización individual | RN-011, RN-013 | CU-022, CU-025 | — | — | — |
| RF-073 | Cambios después de la nota de venta | RN-015, RN-048 | CU-023 | — | — | — |
| RF-074 | Condiciones para generar la hoja | — | CU-022 | — | — | — |
| RF-075 | Encabezado de la hoja | — | CU-019 | — | — | — |
| RF-076 | Vencimiento impreso | — | CU-019 | — | — | — |
| RF-077 | Tabla de componentes | — | CU-019, CU-022 | — | — | — |
| RF-078 | Fila del sistema operativo | — | CU-019 | — | — | — |
| RF-079 | Renglones sin costo | — | CU-019 | — | — | — |
| RF-080 | Marca de piezas usadas | RN-020 | CU-019 | — | — | — |
| RF-081 | Totales y nota del IVA | RN-032 | CU-019 | — | — | — |
| RF-082 | Precio cargado con la comisión | RN-035, RN-036 | CU-019 | — | — | — |
| RF-083 | Plan de pagos | RN-037 | CU-019 | — | — | — |
| RF-084 | Hoja sin meses sin intereses | RN-038 | CU-019 | — | — | — |
| RF-085 | Redondeo a la centena superior | RN-041 | CU-019 | — | — | — |
| RF-086 | Alcance del redondeo | RN-042, RN-043 | CU-022 | — | — | — |
| RF-087 | Descripción final por módulos | RN-044 | CU-019, CU-022 | — | — | — |
| RF-088 | Garantía impresa | RN-046 | CU-019 | — | — | — |
| RF-089 | Despedida y trato | — | CU-019 | — | — | — |
| RF-090 | Vista compacta | — | CU-019 | — | — | — |
| RF-091 | Exportar a PDF | — | CU-019 | — | — | — |
| RF-092 | Exportar a PNG | — | CU-019 | — | — | — |
| RF-093 | Guardado del archivo exportado | — | CU-019, CU-022 | — | — | — |
| RF-094 | Reglas para exportar | RN-011 | CU-019, CU-022 | — | — | — |
| RF-095 | Asignar folio desde la hoja | RN-008, RN-010 | CU-017 | — | — | — |
| RF-096 | Resumen del precio en la vista | — | CU-019 | — | — | — |
| RF-097 | Condiciones para generar la nota | — | CU-020 | — | — | — |
| RF-098 | Un renglón por unidad | RN-049 | CU-020 | — | — | — |
| RF-099 | Números de serie del equipo obligatorios | RN-050 | CU-020 | — | — | — |
| RF-100 | Números de serie opcionales en la venta individual | RN-050 | CU-023 | — | — | — |
| RF-101 | Importe de la nota: de contado o a meses | RN-051 | CU-020, CU-023 | — | — | — |
| RF-102 | Número de la nota de venta | RN-009, RN-051 | CU-020, CU-023 | — | — | — |
| RF-103 | Emitir la nota de un ensamble | RN-047 | CU-020 | — | — | — |
| RF-104 | Emitir la nota de una venta individual | RN-048 | CU-023 | — | — | — |
| RF-105 | Contenido de la nota | — | CU-020 | — | — | — |
| RF-106 | Leyendas de garantía de la nota | — | CU-020 | — | — | — |
| RF-107 | Exportar la nota | — | CU-020, CU-023 | — | — | — |
| RF-108 | Consultar las notas emitidas | — | — | — | — | — |
| RF-109 | La nota usa los parámetros de ganancia de la hoja | — | CU-020, CU-023 | — | — | — |
| RF-110 | Apartados de Ajustes | — | CU-026 | — | — | — |
| RF-111 | Guardar los ajustes de cotización con validación | RN-040 | CU-026 | — | — | — |
| RF-112 | Interruptor de meses sin intereses | RN-039 | CU-026 | — | — | — |
| RF-113 | Vista previa de la cotización en Ajustes | — | CU-026 | — | — | — |
| RF-114 | Un solo botón Guardar: módulos y después pagos | — | CU-026 | — | — | — |
| RF-115 | Editor de módulos | RN-044, RN-045 | CU-026 | — | — | — |
| RF-116 | Vista previa de los módulos | — | CU-026 | — | — | — |
| RF-117 | Promoción de 2 años de garantía | RN-046 | CU-026 | — | — | — |
| RF-118 | Tipo de cambio capturado | RN-031 | CU-027 | — | — | — |
| RF-119 | Número de cliente del feed de CVA | — | CU-004 | — | — | — |
| RF-120 | Importar solo desde la aplicación de escritorio | — | CU-001 | — | — | — |
| RF-121 | Herramientas de mantenimiento con simulación | — | CU-009 | — | — | — |
| RF-122 | Clave de la IA | — | CU-008 | — | — | — |
| RF-123 | Diagnóstico de rendimiento | — | CU-028 | — | — | — |
| RF-124 | Valores de fábrica y persistencia de los ajustes de cotización | — | CU-026 | — | — | — |
| RF-125 | Quien atiende por defecto | RN-013 | CU-025, CU-026 | — | — | — |
| RF-126 | Estado y vencimiento calculados | RN-001, RN-002, RN-003 | CU-018, CU-024 | — | — | — |
| RF-127 | Lista de cotizaciones de ensamble con pestañas | RN-004, RN-012 | CU-024 | — | — | — |
| RF-128 | Buscar en la lista | — | CU-024, CU-025 | — | — | — |
| RF-129 | Archivar y restaurar una cotización de ensamble | RN-004 | CU-024 | — | — | — |
| RF-130 | «Archivar todas» las vencidas | RN-005 | CU-024 | — | — | — |
| RF-131 | «Nueva desde aquí» | RN-014 | CU-012 | — | — | — |
| RF-132 | Marcar en fabricación | RN-007 | CU-018 | — | — | — |
| RF-133 | Renovar una plantilla vencida | RN-006 | CU-015 | — | — | — |
| RF-134 | Eliminar una cotización de ensamble | RN-015 | CU-024 | — | — | — |
| RF-135 | Botones deshabilitados según el estado | — | CU-017 | — | — | — |
| RF-136 | «Usarlo como cliente» | RN-013 | CU-025 | — | — | — |
| RF-137 | Hoja de una cotización de ensamble con solo periféricos | — | — | — | — | — |

### Requisitos no funcionales

| Identificador | Título | Reglas | Casos de uso | Componentes | Contratos | Pruebas |
|---|---|---|---|---|---|---|
| RNF-001 | La lista de productos pesa a lo sumo 650 bytes por producto | — | — | — | — | — |
| RNF-002 | Un clic en una cotización son dos viajes | — | — | — | — | — |
| RNF-003 | El buscador espera antes de filtrar | — | — | — | — | — |
| RNF-004 | Listas paginadas | — | — | — | — | — |
| RNF-005 | Las descargas no sostienen el candado del estado | — | — | — | — | — |
| RNF-006 | Toda llamada de red tiene tope de tiempo | — | — | — | — | — |
| RNF-007 | Todos los comandos corren fuera del hilo principal | — | — | — | — | — |
| RNF-008 | Registro de rendimiento de 200 muestras | — | — | — | — | — |
| RNF-009 | La base se abre con la configuración de rendimiento local | — | — | — | — | — |
| RNF-010 | Los dos flujos van por pasos | — | — | — | — | — |
| RNF-011 | Borrar pide confirmación | RN-005, RN-015 | — | — | — | — |
| RNF-012 | Un botón deshabilitado explica el motivo | — | — | — | — | — |
| RNF-013 | Los diálogos toman el foco y se cierran con Escape | — | — | — | — | — |
| RNF-014 | Los errores se ven | — | — | — | — | — |
| RNF-015 | El buscador de cotizaciones no distingue acentos | — | — | — | — | — |
| RNF-016 | Fuentes de los documentos exportados | — | — | — | — | — |
| RNF-017 | Tamaño de la ventana | — | — | — | — | — |
| RNF-018 | Una nota de venta individual se guarda en una sola transacción | RN-048 | — | — | — | — |
| RNF-019 | Subtotal más IVA es igual al total, al centavo | RN-032 | — | — | — | — |
| RNF-020 | Un rechazo no quema folio ni número de nota | RN-010, RN-047 | — | — | — | — |
| RNF-021 | Respaldo antes del mantenimiento | — | — | — | — | — |
| RNF-022 | Migrar dos veces da el mismo resultado | — | — | — | — | — |
| RNF-023 | Llaves foráneas activas | — | — | — | — | — |
| RNF-024 | Una importación se aplica entera o no se aplica | RN-059 | — | — | — | — |
| RNF-025 | La clave de Z.ai nunca viaja a la interfaz | — | — | — | — | — |
| RNF-026 | El número de cliente de CVA sale por un solo comando | — | — | — | — | — |
| RNF-027 | Permisos de la puerta de Rust limitados a tres | — | — | — | — | — |
| RNF-028 | Los datos de proveedores no entran al repositorio | — | — | — | — | — |
| RNF-029 | Dos salidas de red | — | — | — | — | — |
| RNF-030 | Política de seguridad de contenido | — | — | — | — | — |
| RNF-031 | La API de Tauri no se publica en la ventana | — | — | — | — | — |
| RNF-032 | La clave de Z.ai se guarda sin protección | — | — | — | — | — |
| RNF-033 | El dominio no importa infraestructura | — | — | — | — | — |
| RNF-034 | La interfaz llama a Rust por una sola puerta | — | — | — | — | — |
| RNF-035 | Pruebas en verde en la línea base | — | — | — | — | — |
| RNF-036 | El compilador sin avisos | — | — | — | — | — |
| RNF-037 | La compuerta de la documentación en verde | — | — | — | — | — |
| RNF-038 | Plataforma objetivo: macOS | — | — | — | — | — |
| RNF-039 | Los datos viven en la carpeta de datos de la aplicación | — | — | — | — | — |
| RNF-040 | Los ajustes nuevos son opcionales | — | — | — | — | — |
| RNF-041 | Exportación en formatos estándar | RN-011 | — | — | — | — |
| RNF-042 | Requisitos previos | — | — | — | — | — |
| RNF-043 | Comandos de instalación | — | — | — | — | — |
| RNF-044 | La primera corrida crea la base y arranca sin catálogo | — | — | — | — | — |
| RNF-045 | Paquete de instalación | — | — | — | — | — |
| RNF-046 | Versión del esquema | — | — | — | — | — |
| RNF-047 | Migrar al arrancar desde cualquier versión anterior | — | — | — | — | — |
| RNF-048 | Respaldo antes de migrar | — | — | — | — | — |
| RNF-049 | El estado de las primeras versiones se importa una sola vez | — | — | — | — | — |

## Hallazgos

| Identificador | Tipo | A qué afecta |
|---|---|---|
| HAL-001 | Deuda_tecnica | RNF-030 |
| HAL-002 | Deuda_tecnica | RNF-031 |
| HAL-003 | Riesgo | RNF-048 |
| HAL-004 | Riesgo | RF-122, RNF-032 |
| HAL-005 | Pendiente_del_usuario | RNF-038 |
| HAL-006 | Pendiente_del_usuario | RNF-045 |
| HAL-007 | Pendiente_del_usuario | RNF-041 |
| HAL-008 | Riesgo | RNF-026 |
