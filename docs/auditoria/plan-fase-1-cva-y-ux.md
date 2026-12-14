# Plan de correcciones — Fase 1: error de CVA en «Actualizar» y hallazgos de la reauditoría

> **ABSORBIDO el 11 de diciembre de 2026. No lanzar este plan.** Fue escrito sobre `e2656e8` con 112 pruebas; hoy la base es `52ffb74` con 196. Lo que seguía pendiente vive en los planes del 11 de diciembre (diagnóstico: `docs/auditoria/auditoria-2026-12-11.md`, §8):
>
> | Tarea de Fase 1 | Estado | A dónde va |
> |---|---|---|
> | A1 · `fetch_items` deja de culpar al horario | Pendiente | `plan-rendimiento-y-respuesta.md`, tarea 3 |
> | A2 · SKUs con coma: consultar por la base | Hecha (el catálogo unificado trajo `query_code`) | — |
> | A3 · Un SKU no encontrado no tumba la actualización | Hecha (ya cuenta «no encontrados» y sigue) | — |
> | A4 · Asistente «Actualizar»: estado al momento | Pendiente | `plan-rendimiento-y-respuesta.md`, tarea 2 |
> | A5 · Consultas de CVA fuera del candado | Pendiente | `plan-rendimiento-y-respuesta.md`, tarea 3 |
> | A6 · Corregir la afirmación del horario | Pendiente | `plan-rendimiento-y-respuesta.md`, tarea 3 |
> | B7 · Confirmación antes de eliminar | Pendiente | `plan-cotizaciones-nombres-y-ciclo.md`, tarea 8 |
> | B8 · Diálogos accesibles | Pendiente | `plan-cotizaciones-nombres-y-ciclo.md`, tarea 8 (Escape y foco) y `plan-rendimiento-y-respuesta.md`, tarea 8 (errores visibles) |
> | B9 · Catálogo con paginación y pausa | Pendiente | `plan-rendimiento-y-respuesta.md`, tarea 6 |
> | C10 · Errores visibles | Pendiente | `plan-rendimiento-y-respuesta.md`, tarea 8 |
> | 11 · Cierre | — | Cada plan trae el suyo |

> **Documento de ejecución para un agente de IA.** (Lo que sigue es el texto original, conservado como referencia.) Cada tarea dice qué tocar, cómo probarla y cuándo pasar a la siguiente. Se ejecuta en orden. Al cerrar cada tarea: `cargo test` + `npm run build` en verde, commit y push.
>
> **Línea base:** commit `e2656e8` (rama `main`) · esquema SQLite v13 · 112 pruebas en `cargo test` según la sesión que ejecutó la Fase 0 (confirmarlo en la primera corrida).
> **Origen:** reauditoría del 1 de diciembre de 2026 sobre `e2656e8`. El bloque A corrige el error que el usuario reportó; los bloques B y C son el resto de la auditoría y pueden quedarse para después.
> **Alcance de los bloques:** A (tareas 1–6) es obligatorio. Si el usuario pidió solo la corrección de CVA, parar al terminar la tarea 6.

---

## 0. Reglas de operación

1. **Grafo primero.** Ubicar cada módulo con `graphify query "..."` sobre `graphify-out/graph.json`. `grep` solo para verificaciones puntuales.
2. **Compilar una vez por tarea, al final.** `cd src-tauri && cargo test` y `npm run build`. Con rojo no se avanza.
3. **Un commit por tarea** y push inmediato. Mensajes estilo senior: `fix:` / `feat:` / `perf:` / `docs:` más una frase corta en minúsculas.
4. **Sin cambios de comportamiento no pedidos.** No renombrar comandos de `src/api.ts`. No tocar `styles.css` salvo donde el plan lo indica.
5. **Prueba obligatoria por bug.** Cada corrección trae una prueba que falla antes y pasa después.
6. **Nada de red en las pruebas.** El feed de CVA se prueba con funciones puras y con un capturador inyectado. No consultar el servicio real desde `cargo test`.
7. **No tocar la base del usuario.** No abrir ni modificar `presupuestos.db`. Los SKUs guardados no cambian (215 de ellos traen coma y se quedan así).
8. **Detenerse y preguntar** solo si hace falta cambiar una regla de negocio (precios, IVA, vigencias, folios, confirmación). Las decisiones ya tomadas están en la sección 2.
9. **Smoke de escritorio lo hace el usuario** al final (sección 4).

```bash
cd src-tauri && cargo test      # 112 passed hoy; debe seguir en 0 failed
cd .. && npm run build          # tsc + vite build
git rev-parse --short HEAD
```

---

## 1. Resumen de tareas

| Bloque | # | Tarea | Tipo | Riesgo | Archivos principales |
|---|---|---|---|---|---|
| A | 1 | `fetch_items` deja de culpar al horario | Bug | Bajo | `src-tauri/src/cva_feed.rs`, `src-tauri/src/store.rs` |
| A | 2 | SKUs con coma: consultar por la base | Bug | Bajo | `src-tauri/src/cva_feed.rs`, `src-tauri/src/store.rs` |
| A | 3 | Un SKU no encontrado no tumba la actualización | Bug | Medio | `src-tauri/src/store.rs` |
| A | 4 | Asistente «Actualizar»: estado al momento y resultado claro | Bug / UX | Bajo | `src/views/assembly.ts`, `src/mock.ts` |
| A | 5 | Consultas de CVA fuera del bloqueo global | Arquitectura | Medio | `src-tauri/src/commands.rs`, `src-tauri/src/store.rs`, `src-tauri/src/cva_feed.rs` |
| A | 6 | Corregir la afirmación falsa sobre el horario | Docs | Bajo | `README.md`, `src/views/settings.ts`, `cva_feed.rs`, `commands.rs` |
| B | 7 | Confirmación antes de eliminar | UX | Bajo | `src/ui.ts`, `src/views/assembly.ts`, `src/views/direct_cart.ts` |
| B | 8 | Diálogos accesibles, tarjetas con teclado, nombres accesibles | Accesibilidad | Bajo | `src/ui.ts`, `src/views/assembly.ts`, `src/main.ts`, `src/views/catalog.ts`, `src/styles.css` |
| B | 9 | Catálogo: paginación, aviso arriba, búsqueda con pausa, acciones visibles | UX / Perf | Bajo | `src/views/catalog.ts`, `src/styles.css` |
| C | 10 | Errores visibles en el arranque y en los flujos | Robustez | Bajo | `src/main.ts`, `src/ui.ts`, `src/views/hoja.ts`, `src/views/assembly.ts` |
| — | 11 | Cierre: documentación y checklist | Docs | — | `README.md` |

**Orden:** 1 → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9 → 10 → 11. La 2 va antes que la 3 porque cambia lo que devuelve el bucle del refresh. La 5 reorganiza el código de la 3: hacerla cuando la 3 ya esté verde.

---

## 2. Decisiones ya tomadas (no re-abrir)

| # | Decisión | Valor |
|---|---|---|
| A | Qué hace CVA de día | Comprobado el 1 de diciembre entre las 16:52 y las 17:00: la consulta **por SKU** y las **por grupo** responden; solo el **catálogo completo** (`grupo=%` y `codigo=%`) devuelve el cuerpo vacío fuera de 19:01–08:59. El aviso de horario solo se muestra para el catálogo completo. |
| B | SKU que el feed no devuelve | Se marca «no encontrado», **conserva su último precio y su existencia**, y la actualización sigue con los demás. Nunca se pone en cero (el refresh es parcial por diseño). |
| C | SKU con coma | Se consulta a CVA con la parte anterior a la primera coma y se acepta el artículo cuyo `codigo_fabricante` sea igual al SKU completo o empiece por esa base seguida de coma. Los SKUs guardados no se modifican. |
| D | Orden del asistente | Se conserva: renovación → arroba → CVA. Así el informe de faltantes incluye al preensamble recién renovado. Lo que cambia es que el estado se recalcula al pulsar y el resultado dice qué se hizo. |
| E | Diálogos encadenados | Se mantiene que abrir uno cierra el anterior (el alta de producto desde el selector auto-selecciona al guardar). No se agrega pila. |
| F | Paginación del Catálogo | 50 filas por página. La búsqueda y el filtro siguen aplicando sobre todo el catálogo. |
| G | Medidas de marca | Tipografía de 10–11 px y botones de 28–30 px **no se tocan**: salen del manual de marca y son decisión del usuario. |

---

## 3. Tareas

### Bloque A — Error de CVA en «Actualizar»

#### Tarea 1 — `fetch_items` deja de culpar al horario

**Problema.** `cva_feed::fetch_items` (`cva_feed.rs` ~244-271) devuelve el error «CVA devolvió 0 artículos y son las HH:MM — fuera del horario 19:01–08:59 el servicio siempre devuelve la lista vacía» siempre que una consulta viene vacía entre las 09:00 y las 19:00. Es falso para las consultas por SKU y por grupo, que sí responden de día. Es el texto que el usuario lee como «intenta importar la lista completa».

**Cambios**

1. En `fetch_items`, quitar el bloque que convierte el vacío en error de horario. La función devuelve `Ok(items)`, venga llena o vacía.
2. Agregar una función pura:
   `pub fn explain_empty(grupo: Option<&str>, clave: Option<&str>, codigo: Option<&str>, now: chrono::DateTime<chrono::Local>) -> Option<String>`.
   Devuelve `Some(mensaje)` solo si los tres filtros son `None` y `!within_service_hours(now)`. Mensaje: «CVA entrega el catálogo completo solo de 19:01 a 08:59 (ahora son las HH:MM). Las consultas por grupo y por SKU sí responden el resto del día.»
3. `store.rs::import_catalog_cva` (el cierre `collect`, ~436-461): tras `fetch_items`, si vino vacío y `grupo` es `None`, devolver `Err(explain_empty(...).unwrap_or_else(|| "CVA devolvió 0 artículos del catálogo completo.".into()))`. Un grupo que devuelve 0 no es error (hoy tampoco): sigue contándose en `groups`.
4. `cva_feed::query` (~536-564, consulta puntual desde Ajustes) ya no falla por horario: devuelve el vector vacío.
5. Actualizar el comentario del módulo (`cva_feed.rs` 1-12) y el del comando `import_catalog_cva` (`commands.rs` ~201-205) a la decisión A.

**Pruebas** (`cva_feed.rs`)

- `explain_empty` con los tres filtros en `None` a las 14:00 → `Some`.
- `explain_empty` con los tres en `None` a las 21:00 → `None`.
- `explain_empty` con `Some(sku)` a las 14:00 → `None`.
- `explain_empty` con `Some("%procesadores%")` en `grupo` a las 14:00 → `None`.

**Verificación.** `grep -n "fuera del horario" src-tauri/src/` solo devuelve el texto nuevo dentro de `explain_empty`.

**Commit.** `fix: el feed de CVA ya no culpa al horario cuando una consulta por SKU o por grupo viene vacía`

---

#### Tarea 2 — SKUs con coma: consultar por la base

**Problema.** CVA lista algunos artículos con el código de fabricante más el UPC, por ejemplo `BX8071512100,735858503877`. Es el SKU que la app guarda. Su filtro `codigo` no los encuentra con la coma, pero sí con la base (`codigo=BX8071512100` devuelve el artículo).

**Cambios** (`cva_feed.rs`)

1. `pub fn query_code(sku: &str) -> &str`: la parte anterior a la primera coma, sin espacios en los extremos.
2. `pub fn find_item<'a>(items: &'a [CvaItem], sku: &str) -> Option<&'a CvaItem>`:
   primero igualdad exacta de `codigo_fabricante` ignorando mayúsculas; si no, los artículos cuyo `codigo_fabricante` empiece por `query_code(sku) + ","`; si hay exactamente uno, ese; si hay más, `None`.
3. Las dos consultas por SKU usan ambas: en `store.rs::refresh_assembly_feed` (~876-880) pasar `Some(query_code(sku))` a `fetch_items` y resolver con `find_item`; lo mismo en `cva_feed::query`.

**Pruebas** (`cva_feed.rs`, con un XML armado en la prueba)

- Artículo con `codigo_fabricante` `BX8071512100,735858503877`: `find_item` lo encuentra con el SKU completo y también con `BX8071512100`.
- `query_code("BX8071512100,735858503877") == "BX8071512100"` y `query_code("100-100001590BOX") == "100-100001590BOX"`.
- Dos artículos con la misma base y ninguno igual al SKU → `None`.

**Commit.** `fix: los SKUs de CVA con coma se consultan por la base del código de fabricante`

---

#### Tarea 3 — Un SKU no encontrado no tumba la actualización

**Problema.** `refresh_assembly_feed` (`store.rs` ~852-955) hace `return Err(e)` en el primer SKU problemático. Con la Tarea 1 un SKU ausente ya no es error: llega `Ok(vec![])`. Hoy esa ruta lleva a `not_found`, pero nunca se ejercitaba de día. Además el refresh no tiene ninguna prueba: depende de la red.

**Cambios** (`store.rs`)

1. `refresh_assembly_feed(id, marca)` pasa a delegar en una versión con el capturador inyectado (mismo patrón que `ai_normalize_titles_with`, ~677):
   `fn refresh_assembly_feed_with(&mut self, id, marca, fetch: impl FnMut(&str, &str) -> Result<Vec<CvaItem>, String>)`, donde el cierre recibe `(cliente, código a consultar)`.
2. En el bucle: error de red del cierre → `return Err(e)` (se conserva); SKU que `find_item` no resuelve → `not_found += 1`, `RefreshItem { found: false, .. }` y continuar.
3. Para los no encontrados, llenar `description` del `RefreshItem` con la descripción que el catálogo tiene para ese SKU (`find_by_sku`, ya es puntual), para que la tabla del asistente no muestre solo el código.

**Pruebas** (`store.rs`): armar el estado con semilla, un componente con oferta CVA dentro de un ensamble y `cva_feed_cliente` configurado; guiarse de las pruebas existentes de import del feed. Los `CvaItem` salen de `parse_xml` sobre un XML de prueba.

- El cierre devuelve un artículo para el SKU A y `Ok(vec![])` para el B → `Ok(report)` con `not_found == 1`, dos `items`, precio de A actualizado en el catálogo y B sin cambio.
- El cierre devuelve `Err` → la función devuelve `Err` y el catálogo no cambia.
- Sin número de cliente configurado → `Err` con el mensaje actual.

**Verificación.** `grep -n "return Err(e)" src-tauri/src/store.rs` dentro del refresh solo aparece en la rama de error de red.

**Commit.** `fix: un SKU que el feed ya no devuelve se marca como no encontrado y la actualización continúa`

---

#### Tarea 4 — Asistente «Actualizar»: estado al momento y resultado claro

**Problema** (`src/views/assembly.ts`, `openRefreshWizard`, ~684-870).

1. `caducada` se calcula al abrir el diálogo (~707) y no vuelve a leerse. Si la primera corrida renueva y luego falla CVA, al reintentar se llama `renewAssembly` otra vez y sale «El preensamble sigue vigente: no hace falta renovarlo.»
2. El resultado no explica los «no encontrados»: la fila dice «no encontrado» y nada más.

**Cambios**

1. Al inicio de `run()`, volver a leer el estado: `const fresco = (await api.listAssemblies()).find((a) => a.id === id); caducada = fresco?.status === 'caducada';` (`caducada` pasa de `const` a `let`).
2. Tras renovar con éxito: `caducada = false;` y agregar al array `avisos`: «Se renovó la vigencia: vuelve a confirmar la cotización.»
3. En `renderReport`: cuando `report.not_found > 0`, agregar una línea «N SKU no están en el feed de CVA y conservan su último precio. Si CVA ya no los lista, reemplázalos.» Agregar también un resumen arriba del resultado: «Actualizados X · No encontrados Y · Omitidos Z».
4. Texto de espera de CVA: «Consultando el feed de CVA (N SKU)… unos 3 segundos por SKU.»
5. `src/mock.ts`: hacer que el `refresh_assembly_feed` simulado devuelva al menos un `found: false` cuando el ensamble tiene dos o más SKUs de CVA, para poder ver la línea nueva en el navegador.

**Verificación.** `npm run build` verde; en navegador con el simulador, «Actualizar» muestra el resumen y la línea de no encontrados.

**Commit.** `fix: el asistente de actualización recalcula el estado al pulsar y explica los SKU no encontrados`

---

#### Tarea 5 — Consultas de CVA fuera del bloqueo global

**Problema.** El comando `refresh_assembly_feed` (`commands.rs` ~895-904) toma el `Mutex` y lo sostiene durante las N llamadas HTTP en serie (unos 3 s cada una, 120 s de espera máxima por llamada). Mientras tanto, cualquier otra operación que requiera el backend espera.

**Cambios**

1. `cva_feed.rs`: `pub fn fetch_sku(cliente: &str, marca: Option<&str>, sku: &str) -> Result<Vec<CvaItem>, String>` = `fetch_items(cliente, marca, None, None, Some(query_code(sku)))`.
2. `store.rs`, partir la función en tres:
   - `pub fn assembly_refresh_request(&self, id) -> Result<(String, Vec<String>), String>`: número de cliente y SKUs (los mismos errores de hoy si falta la configuración o no hay SKUs de CVA).
   - `pub fn apply_assembly_refresh(&mut self, id, marca: Option<&str>, fetched: Vec<(String, Result<Option<CvaItem>, String>)>) -> Result<AssemblyRefreshReport, String>`: el cuerpo actual a partir del bucle.
   - `refresh_assembly_feed_with` queda como `request` + cierre + `apply`, para conservar las pruebas de la Tarea 3.
3. `commands.rs::refresh_assembly_feed`: bloqueo corto para `assembly_refresh_request`, descarga **sin bloqueo** (`fetch_sku` + `find_item` por SKU), bloqueo corto para `apply_assembly_refresh`. Un error de red en cualquier SKU se pasa tal cual dentro de `fetched` y `apply` lo devuelve como `Err`.

**Por qué es seguro.** Entre los dos bloqueos la cotización puede cambiar; `apply` recalcula el informe de faltantes con el estado del momento y aplicar precio a un SKU que ya salió de la cotización es inofensivo.

**Pruebas.** Las de la Tarea 3 siguen pasando por `refresh_assembly_feed_with`. Agregar: `assembly_refresh_request` sin configuración → `Err`.

**Verificación.** `cargo test` verde. En el smoke de escritorio, durante una actualización con varios SKU, cambiar de pestaña y abrir el selector: debe responder.

**Commit.** `perf: las consultas al feed de CVA ya no sostienen el bloqueo global`

---

#### Tarea 6 — Corregir la afirmación falsa sobre el horario

**Problema.** README («El servicio solo responde de 19:01 a 08:59») y Ajustes (`settings.ts` ~259 y ~332: «el servicio solo responde de 19:01 a 08:59 h.») afirman que todo el servicio es nocturno.

**Cambios**

- `settings.ts`: «Catálogo completo solo de 19:01 a 08:59; por grupo responde también de día.»
- `README.md`, sección «Feed XML de CVA»: lo mismo, y aclarar que «Actualizar cotización» consulta por SKU y funciona a cualquier hora.
- `README.md`, viñeta «Actualizar preensamble»: describir que los SKU que el feed ya no devuelve se marcan como no encontrados y conservan su precio.

**Commit.** `docs: el horario de CVA aplica solo al catálogo completo`

**Fin del bloque A.** Si el usuario pidió solo la corrección de CVA, entregar aquí el reporte de la sección 4.

---

### Bloque B — UI y accesibilidad

#### Tarea 7 — Confirmación antes de eliminar

**Problema.** «Eliminar» (`assembly.ts` ~1064-1068) borra la cotización y sus partidas al instante, sin confirmación, y está junto a «Renombrar». Lo mismo `deleteDirectQuote` (`direct_cart.ts` ~219). No hay un solo `confirm` en el frontend.

**Cambios**

1. `src/ui.ts`: `export function confirmDialog(opts: { title: string; message: string; confirmLabel: string }): Promise<boolean>`, sobre `modal()`, con dos botones: «Cancelar» (`btn-outline`) y el de confirmación (`btn-danger`). Resuelve `true` al confirmar y `false` al cancelar, al cerrar con la X o con Escape.
2. Para poder resolver `false` al cerrar, agregar a `modal()` un parámetro opcional `onClose?: () => void` que `closeModal()` invoca una sola vez.
3. `assembly.ts`: antes de `api.deleteAssembly`, `if (!(await confirmDialog({ title: 'Eliminar cotización', message: 'Se eliminará «nombre» con sus N partidas. No se puede deshacer.', confirmLabel: 'Eliminar' }))) return;`.
4. `direct_cart.ts`: lo mismo antes de `api.deleteDirectQuote`.

**Verificación.** `grep -nE "api\.delete(Assembly|DirectQuote)" src/views/*.ts` — cada uso está precedido de `confirmDialog`.

**Commit.** `feat: eliminar una cotización pide confirmación`

---

#### Tarea 8 — Diálogos accesibles, tarjetas con teclado, nombres accesibles

**Problema (medido en la app).**
- `modal()` (`ui.ts` 59-74) no tiene `role` ni `aria-modal`, no lleva el foco adentro, **Escape no cierra**, y con Tab el foco recorre la página de atrás.
- Las tarjetas «Preensamble» y «Personalizado» del alta (`assembly.ts` ~956-970) son `div` con clic: no se alcanzan con Tab.
- El `select` de cotizaciones no tiene nombre accesible; hay dos botones «Cotización» y dos «Nota de venta» con el mismo nombre en la barra lateral; ninguna vista tiene título.

**Cambios**

1. `modal()`: `role="dialog"`, `aria-modal="true"`, `aria-labelledby` hacia el `h3` (darle un id). Guardar `document.activeElement` al abrir. Al abrir, enfocar el primer control de dentro (`button, input, select, textarea, [href]`) o la caja con `tabindex="-1"`. Escuchar `keydown` en el overlay: Escape cierra; Tab y Shift+Tab se mantienen dentro. `closeModal()` devuelve el foco al elemento guardado si sigue en el documento.
2. Tarjetas de tipo: convertir cada `div.quote-card` en `button` con `type="button"` y `aria-pressed` según la selección. En `styles.css`, `.quote-card` gana `appearance: none; font: inherit; color: inherit; text-align: left; cursor: pointer;` y conserva el resto.
3. Nombres accesibles:
   - `assembly.ts`: el `select` de cotizaciones lleva `aria-label="Cotización seleccionada"`.
   - `direct_cart.ts`: el suyo, `aria-label="Cotización individual seleccionada"`.
   - `catalog.ts`: el `select` de tipo, `aria-label="Filtrar por tipo"`; la búsqueda, `aria-label` igual a su marcador de posición.
   - `main.ts` (~95-102): los botones repetidos de la barra lateral llevan `aria-label` con el flujo: «Cotización (flujo de ensambles)», «Cotización (venta individual)» y lo mismo para «Nota de venta».
4. Título por vista: en `main.ts::renderContent`, anteponer al `<main>` un `h2` con la clase `sr-only` y ponerle a `<main>` `aria-labelledby`. Agregar `.sr-only` a `styles.css` (posición absoluta, 1px, recorte).

**Verificación en navegador con el simulador**
- Tab llega a las tarjetas de tipo y Enter las selecciona.
- Abrir un diálogo: el foco queda dentro; Escape lo cierra y el foco regresa al botón que lo abrió; Tab no sale del diálogo.
- Ningún control visible queda sin nombre accesible.

**Commit.** `feat: diálogos con foco y Escape, tarjetas de tipo al teclado y nombres accesibles`

---

#### Tarea 9 — Catálogo: paginación, aviso arriba, búsqueda con pausa, acciones visibles

**Problema** (`src/views/catalog.ts`).
1. `renderTable` corta en `rows.slice(0, 400)` (~120). El aviso «Mostrando X de Y componentes» va **después** de la tabla (~151-154): con el catálogo real (9,465 productos) hay que bajar 400 filas para enterarse.
2. La búsqueda re-pinta las 400 filas en cada tecla (`oninput` ~163, y además `onchange` ~167 hace lo mismo).
3. A 1280 px de ancho (el tamaño por defecto de la ventana) la tabla mide más que el área disponible y la columna de acciones, con el botón de editar, queda fuera de lo visible.

**Cambios**

1. Estado: `page`. Constante `PAGE_SIZE = 50`. `renderTable` pinta `rows.slice(page * 50, (page + 1) * 50)`.
2. Encima de la tabla: «Mostrando 1–50 de 9,465 componentes» y un paginador «‹ Anterior · Página 1 de 190 · Siguiente ›». Reutilizar las clases del paginador del selector (`.picker-pager`, `styles.css` ~739); si están acotadas al selector, renombrarlas a `.pager`.
3. Al cambiar la búsqueda o el filtro, `page = 0`.
4. Búsqueda con una pausa de 200 ms antes de filtrar (hay el patrón en `direct_cart.ts` ~311). Quitar el `onchange` duplicado.
5. Columna de acciones fija: en `styles.css`, la última columna de `.catalog-table` con `position: sticky; right: 0` y un fondo igual al de su fila (revisar `row-used` y `row-out`, que tiñen la fila).

**Verificación.** `npm run build` verde; en el simulador (400 productos) el Catálogo muestra 8 páginas, el contador arriba y el lápiz de editar visible sin desplazamiento horizontal a 1280 px.

**Commit.** `feat: catálogo paginado de 50 en 50, contador arriba y acciones siempre visibles`

---

### Bloque C — Robustez

#### Tarea 10 — Errores visibles en el arranque y en los flujos

**Problema.** `main.ts` tiene 8 funciones asíncronas y ningún `try`: si el backend falla en `boot()` queda la pantalla en blanco, y los `onChanged` (~201-206, 229-234, 243-248, 257-262) fallan en silencio. `hoja.ts` tiene 4 y ningún `try`: si falla una exportación no pasa nada visible.

**Cambios**

1. `src/ui.ts`: `export function showError(message: string)`: una barra al inicio de `.app-main` con `role="alert"`, estilo de `.form-error`, botón para cerrar y auto-cierre a los 8 segundos.
2. `boot()`: con `try/catch`; si falla, pintar en `#app` un aviso «No se pudo cargar la aplicación», el mensaje y un botón «Reintentar».
3. Los cuatro `onChanged`, `refreshComponents` y `refreshOverview`: `try/catch` con `showError(String(e))`.
4. `hoja.ts`: envolver las exportaciones a PDF y PNG; el error va a `showError`.
5. `assembly.ts` y `catalog.ts`: revisar los manejadores con `await api.` que no pasen por el ayudante con manejo de errores y envolverlos igual.

**Verificación.** `grep -cE "try \{" src/main.ts` ≥ 6; ningún `await api.` dentro de un manejador de eventos sin `try` en esos archivos.

**Commit.** `fix: los errores del arranque y de los flujos se muestran en lugar de perderse`

---

#### Tarea 11 — Cierre

- `README.md`: badge de tests con el número real.
- Entregar en el chat: commits (hash + mensaje), resultado de `cargo test` y `npm run build`, y toda desviación respecto de este plan con su motivo.

**Commit.** `docs: README al día con la Fase 1`

---

## 4. Checklist de smoke en escritorio (lo hace el usuario)

**CVA (de día, entre las 09:00 y las 19:00)**

- [ ] «Actualizar» en una cotización con un SKU que CVA ya no lista: termina sin error; la tabla lo marca «no encontrado» y dice que conserva su último precio.
- [ ] «Actualizar» en una cotización con un SKU de código con coma (procesador Intel de CVA): aparece como actualizado con precio.
- [ ] «Actualizar» dos veces seguidas en un preensamble caducado: la segunda vez no sale «El preensamble sigue vigente».
- [ ] Con varios SKUs de CVA, durante la consulta cambiar de pestaña y abrir el selector: responde.
- [ ] Ajustes → importar de CVA por grupos de día: funciona y el texto ya no dice que el servicio solo responde de noche.

**UI**

- [ ] «Eliminar» pide confirmación, en ensambles y en carritos.
- [ ] Con Tab se llega a «Preensamble» y «Personalizado» y Enter los elige.
- [ ] Un diálogo abre con el foco dentro, cierra con Escape y el foco regresa al botón que lo abrió.
- [ ] Catálogo: contador arriba, 50 por página, el lápiz de editar visible a 1280 px, y la búsqueda no se traba al teclear.

---

## 5. Fuera de este plan (decisiones del usuario)

- Tipografía de 10–11 px y botones de 28–30 px: vienen del manual de marca.
- PDF y PNG de cotizaciones generados como imagen (`html2canvas` + `jsPDF`): el texto no es seleccionable.
- Pruebas automatizadas de frontend: hoy no hay ninguna.
- El backend simulado (`src/mock.ts`) duplica reglas de negocio y no simula la red.
- Barra lateral fija de 232 px en tabletas.
