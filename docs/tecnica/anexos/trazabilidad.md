Generado por `scripts/docs/verificar_docs.py`. No editar.

Fecha: 2026-12-15

## Resumen

| Tipo | Total | Con regla | Con caso de uso | Con componente | Con contrato | Con prueba | Sin cubrir |
|---|---|---|---|---|---|---|---|
| RF | 137 | 73 | 0 | 0 | 0 | 0 | 137 |
| RNF | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

«Sin cubrir» = sin ningún caso de prueba que lo verifique.

## Matriz

### Requisitos funcionales

| Identificador | Título | Reglas | Casos de uso | Componentes | Contratos | Pruebas |
|---|---|---|---|---|---|---|
| RF-001 | Identidad del SKU de CVA | RN-052 | — | — | — | — |
| RF-002 | Códigos repetidos con la misma descripción | RN-053 | — | — | — | — |
| RF-003 | Código repetido con varias descripciones | RN-054 | — | — | — | — |
| RF-004 | Una sola regla de existencia de CVA | RN-028 | — | — | — | — |
| RF-005 | Taxonomía única del catálogo | — | — | — | — | — |
| RF-006 | Motor de reglas de clasificación | — | — | — | — | — |
| RF-007 | Cada lista clasifica con su propio dato | — | — | — | — | — |
| RF-008 | CVA manda en la clasificación de un SKU compartido | RN-055 | — | — | — | — |
| RF-009 | Especificaciones a partir de la subcategoría y del texto | — | — | — | — | — |
| RF-010 | Fusionar SKU duplicados, con simulación y respaldo | — | — | — | — | — |
| RF-011 | Reclasificar el catálogo, con simulación y respaldo | — | — | — | — | — |
| RF-012 | Sugerencia de clasificación al capturar | — | — | — | — | — |
| RF-013 | Captura PCH sobre un SKU existente | RN-058 | — | — | — | — |
| RF-014 | La subcategoría se corrige a mano y queda protegida | RN-056 | — | — | — | — |
| RF-015 | Catálogo con filtros de categoría y subcategoría | — | — | — | — | — |
| RF-016 | La subcategoría elegida fija el tipo de ensamble | — | — | — | — | — |
| RF-017 | Actualizar una cotización localiza la publicación de CVA por su clave | — | — | — | — | — |
| RF-018 | Los productos tipo «otro» llegan al carrito y a los extras | — | — | — | — | — |
| RF-019 | El README describe las reglas del catálogo | — | — | — | — | — |
| RF-020 | Importar el Excel de un proveedor | — | — | — | — | — |
| RF-021 | Importar del feed XML de CVA por grupos | — | — | — | — | — |
| RF-022 | El catálogo completo del feed de CVA depende del horario | — | — | — | — | — |
| RF-023 | Informe de piezas agotadas tras importar | — | — | — | — | — |
| RF-024 | El catálogo muestra la mejor oferta y el inventario por proveedor | RN-030 | — | — | — | — |
| RF-025 | Alta manual o PCH desde el catálogo | — | — | — | — | — |
| RF-026 | Editar un producto con sus correcciones protegidas | RN-056 | — | — | — | — |
| RF-027 | Corregir a mano el precio o la existencia de una oferta de lista | RN-057 | — | — | — | — |
| RF-028 | Borrar un producto manual usado en cotizaciones se rechaza | — | — | — | — | — |
| RF-029 | Catálogos de valores normalizados | — | — | — | — | — |
| RF-030 | Normalizar títulos con IA, sin tocar la clasificación | — | — | — | — | — |
| RF-031 | Importar un catálogo en JSON | — | — | — | — | — |
| RF-032 | Crear una cotización de ensamble con su tipo | RN-012, RN-013 | — | — | — | — |
| RF-033 | Elegir una cotización de la lista | — | — | — | — | — |
| RF-034 | Selector de componentes por slot | RN-016, RN-023 | — | — | — | — |
| RF-035 | El selector solo ofrece productos utilizables | RN-026, RN-027 | — | — | — | — |
| RF-036 | Fijar el proveedor de una partida desde el selector | RN-026 | — | — | — | — |
| RF-037 | Reemplazar una pieza que ya no sirve | — | — | — | — | — |
| RF-038 | Cantidades, quitar partidas y vaciar slots | RN-029 | — | — | — | — |
| RF-039 | Marcar una partida como usada o reacondicionada | RN-020 | — | — | — | — |
| RF-040 | Avisar de una partida por encima de la existencia | RN-029 | — | — | — | — |
| RF-041 | Agregar un producto nuevo desde el selector | — | — | — | — | — |
| RF-042 | Validación del ensamble en vivo | RN-017, RN-024, RN-025 | — | — | — | — |
| RF-043 | Compatibilidad entre piezas en la validación | RN-021, RN-022 | — | — | — | — |
| RF-044 | Costo del ensamble en vivo | RN-031, RN-032 | — | — | — | — |
| RF-045 | Los slots muestran su obligatoriedad y la cobertura de la fuente | RN-024 | — | — | — | — |
| RF-046 | Selector de extras | RN-019 | — | — | — | — |
| RF-047 | Las partidas se guardan al cambiarlas | — | — | — | — | — |
| RF-048 | Ganancias solo con un ensamble confirmado | — | — | — | — | — |
| RF-049 | Ganancia por porcentaje | RN-033 | — | — | — | — |
| RF-050 | Precio objetivo | RN-034 | — | — | — | — |
| RF-051 | Ganancias y hoja comparten el porcentaje y el objetivo | — | — | — | — | — |
| RF-052 | Confirmar un ensamble | — | — | — | — | — |
| RF-053 | Aviso para verificar la existencia de PCH en fabricación | — | — | — | — | — |
| RF-054 | Actualizar una cotización | RN-006, RN-060 | — | — | — | — |
| RF-055 | Cambiar la referencia de una cotización | RN-012 | — | — | — | — |
| RF-056 | La barra de la cotización muestra su situación | — | — | — | — | — |
| RF-057 | Cambiar el cliente de una cotización | RN-013 | — | — | — | — |
| RF-058 | Crear una cotización individual | RN-013 | — | — | — | — |
| RF-059 | Una cotización individual no vence ni se confirma | RN-003 | — | — | — | — |
| RF-060 | Lista de cotizaciones individuales | RN-004 | — | — | — | — |
| RF-061 | Buscar productos para el carrito | — | — | — | — | — |
| RF-062 | Cantidad limitada por la existencia de venta | RN-027, RN-029 | — | — | — | — |
| RF-063 | Operaciones del carrito | — | — | — | — | — |
| RF-064 | Orden de las partidas del carrito | RN-020 | — | — | — | — |
| RF-065 | Marca de usado en el carrito | RN-020 | — | — | — | — |
| RF-066 | Ganancia del carrito por porcentaje | RN-033 | — | — | — | — |
| RF-067 | Precio objetivo del carrito | RN-034 | — | — | — | — |
| RF-068 | Recálculo del carrito con los parámetros vigentes | — | — | — | — | — |
| RF-069 | Folio de la cotización individual | RN-008, RN-010 | — | — | — | — |
| RF-070 | Archivar y restaurar una cotización individual | RN-004 | — | — | — | — |
| RF-071 | Eliminar una cotización individual | RN-015 | — | — | — | — |
| RF-072 | Cliente y atiende de la cotización individual | RN-011, RN-013 | — | — | — | — |
| RF-073 | Cambios después de la nota de venta | RN-015, RN-048 | — | — | — | — |
| RF-074 | Condiciones para generar la hoja | — | — | — | — | — |
| RF-075 | Encabezado de la hoja | — | — | — | — | — |
| RF-076 | Vencimiento impreso | — | — | — | — | — |
| RF-077 | Tabla de componentes | — | — | — | — | — |
| RF-078 | Fila del sistema operativo | — | — | — | — | — |
| RF-079 | Renglones sin costo | — | — | — | — | — |
| RF-080 | Marca de piezas usadas | RN-020 | — | — | — | — |
| RF-081 | Totales y nota del IVA | RN-032 | — | — | — | — |
| RF-082 | Precio cargado con la comisión | RN-035, RN-036 | — | — | — | — |
| RF-083 | Plan de pagos | RN-037 | — | — | — | — |
| RF-084 | Hoja sin meses sin intereses | RN-038 | — | — | — | — |
| RF-085 | Redondeo a la centena superior | RN-041 | — | — | — | — |
| RF-086 | Alcance del redondeo | RN-042, RN-043 | — | — | — | — |
| RF-087 | Descripción final por módulos | RN-044 | — | — | — | — |
| RF-088 | Garantía impresa | RN-046 | — | — | — | — |
| RF-089 | Despedida y trato | — | — | — | — | — |
| RF-090 | Vista compacta | — | — | — | — | — |
| RF-091 | Exportar a PDF | — | — | — | — | — |
| RF-092 | Exportar a PNG | — | — | — | — | — |
| RF-093 | Guardado del archivo exportado | — | — | — | — | — |
| RF-094 | Reglas para exportar | RN-011 | — | — | — | — |
| RF-095 | Asignar folio desde la hoja | RN-008, RN-010 | — | — | — | — |
| RF-096 | Resumen del precio en la vista | — | — | — | — | — |
| RF-097 | Condiciones para generar la nota | — | — | — | — | — |
| RF-098 | Un renglón por unidad | RN-049 | — | — | — | — |
| RF-099 | Números de serie del equipo obligatorios | RN-050 | — | — | — | — |
| RF-100 | Números de serie opcionales en la venta individual | RN-050 | — | — | — | — |
| RF-101 | Importe de la nota: de contado o a meses | RN-051 | — | — | — | — |
| RF-102 | Número de la nota de venta | RN-009, RN-051 | — | — | — | — |
| RF-103 | Emitir la nota de un ensamble | RN-047 | — | — | — | — |
| RF-104 | Emitir la nota de una venta individual | RN-048 | — | — | — | — |
| RF-105 | Contenido de la nota | — | — | — | — | — |
| RF-106 | Leyendas de garantía de la nota | — | — | — | — | — |
| RF-107 | Exportar la nota | — | — | — | — | — |
| RF-108 | Consultar las notas emitidas | — | — | — | — | — |
| RF-109 | La nota usa los parámetros de ganancia de la hoja | — | — | — | — | — |
| RF-110 | Apartados de Ajustes | — | — | — | — | — |
| RF-111 | Guardar los ajustes de cotización con validación | RN-040 | — | — | — | — |
| RF-112 | Interruptor de meses sin intereses | RN-039 | — | — | — | — |
| RF-113 | Vista previa de la cotización en Ajustes | — | — | — | — | — |
| RF-114 | Un solo botón Guardar: módulos y después pagos | — | — | — | — | — |
| RF-115 | Editor de módulos | RN-044, RN-045 | — | — | — | — |
| RF-116 | Vista previa de los módulos | — | — | — | — | — |
| RF-117 | Promoción de 2 años de garantía | RN-046 | — | — | — | — |
| RF-118 | Tipo de cambio capturado | RN-031 | — | — | — | — |
| RF-119 | Número de cliente del feed de CVA | — | — | — | — | — |
| RF-120 | Importar solo desde la aplicación de escritorio | — | — | — | — | — |
| RF-121 | Herramientas de mantenimiento con simulación | — | — | — | — | — |
| RF-122 | Clave de la IA | — | — | — | — | — |
| RF-123 | Diagnóstico de rendimiento | — | — | — | — | — |
| RF-124 | Valores de fábrica y persistencia de los ajustes de cotización | — | — | — | — | — |
| RF-125 | Quien atiende por defecto | RN-013 | — | — | — | — |
| RF-126 | Estado y vencimiento calculados | RN-001, RN-002, RN-003 | — | — | — | — |
| RF-127 | Lista de cotizaciones de ensamble con pestañas | RN-004, RN-012 | — | — | — | — |
| RF-128 | Buscar en la lista | — | — | — | — | — |
| RF-129 | Archivar y restaurar una cotización de ensamble | RN-004 | — | — | — | — |
| RF-130 | «Archivar todas» las vencidas | RN-005 | — | — | — | — |
| RF-131 | «Nueva desde aquí» | RN-014 | — | — | — | — |
| RF-132 | Marcar en fabricación | RN-007 | — | — | — | — |
| RF-133 | Renovar una plantilla vencida | RN-006 | — | — | — | — |
| RF-134 | Eliminar una cotización de ensamble | RN-015 | — | — | — | — |
| RF-135 | Botones deshabilitados según el estado | — | — | — | — | — |
| RF-136 | «Usarlo como cliente» | RN-013 | — | — | — | — |
| RF-137 | Hoja de una cotización de ensamble con solo periféricos | — | — | — | — | — |

### Requisitos no funcionales

| Identificador | Título | Reglas | Casos de uso | Componentes | Contratos | Pruebas |
|---|---|---|---|---|---|---|

## Hallazgos

| Identificador | Tipo | A qué afecta |
|---|---|---|
