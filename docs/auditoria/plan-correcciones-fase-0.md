# Plan de correcciones — Fase 0 de saneamiento y flujo «Actualizar cotización»

> **Documento de ejecución para un agente de IA.** Cada tarea dice qué tocar, cómo probarla y cuándo pasar a la siguiente. Se ejecuta en orden. Al cerrar cada tarea: `cargo test` + `npm run build` en verde, commit y push.
>
> **Línea base:** commit `12c5237` (rama `main`) · esquema SQLite v12 · 99 pruebas en `cargo test`.
> **Origen:** Reporte 1 (`docs/auditoria/reporte-1-auditoria-arquitectonica-bd.pdf`) más la corrección de flujo pedida por el usuario (sección de la Tarea 8).
> **Fecha:** 1 de diciembre de 2026.

---

## 0. Reglas de operación

1. **Grafo primero.** Antes de tocar un módulo, ubicarlo con `graphify query "..."` sobre `graphify-out/graph.json`. `grep` solo para verificaciones puntuales. Si el grafo está atrasado respecto de `git rev-parse HEAD`, ejecutar `graphify update .` (sin costo de API).
2. **Compilar una vez por tarea, al final.** `cd src-tauri && cargo test` y `npm run build`. Con rojo no se avanza.
3. **Un commit por tarea** (dos si la tarea lo indica) y push inmediato. Mensajes estilo senior: `fix:` / `feat:` / `perf:` / `docs:` seguidos de una frase corta en minúsculas con el cambio y su motivo.
4. **Sin cambios de comportamiento no pedidos.** No renombrar comandos de `src/api.ts`, no tocar `styles.css` salvo donde el plan lo indica, no refactorizar fuera del alcance.
5. **Errores visibles.** Donde hoy hay `unwrap()`/`expect()` sobre resultados de base de datos en rutas que ya devuelven `Result`, propagar un `String` en español que la GUI pueda mostrar. Las rutas de prueba y el arranque (`AppState::load`) se dejan como están.
6. **Prueba obligatoria por bug.** Cada corrección trae una prueba que falla antes del arreglo y pasa después. Cada migración trae prueba de preservación de datos e idempotencia.
7. **Detenerse y preguntar** solo si hace falta cambiar una regla de negocio (precios, IVA, vigencias, folios, confirmación). Las decisiones ya tomadas están en la sección 2: no re-abrirlas.
8. **Smoke GUI de escritorio lo hace el usuario** al final (sección 4). El agente deja el checklist listo.

```bash
cd src-tauri && cargo test      # 99 passed hoy; debe seguir en 0 failed
cd .. && npm run build          # tsc + vite build
git rev-parse --short HEAD      # para citar el commit en cada entrega
```

---

## 1. Resumen de tareas

| # | Tarea | Tipo | Riesgo | Archivos principales |
|---|---|---|---|---|
| 1 | Elegir la mejor oferta comparando en pesos | Bug crítico | Medio | `src-tauri/src/db.rs`, `src-tauri/src/store.rs` |
| 2 | Escribir cada documento en una sola transacción | Bug crítico | Bajo | `src-tauri/src/db.rs`, `src-tauri/src/store.rs` |
| 3 | Migración v13: claves foráneas, folio único e índices | Migración | Medio | `src-tauri/src/db.rs`, `src-tauri/src/store.rs` |
| 4 | `find_by_sku` con consulta puntual | Perf | Bajo | `src-tauri/src/db.rs`, `src-tauri/src/store.rs` |
| 5 | Dejar de enviar `zai_api_key` al frontend | Seguridad | Bajo | `commands.rs`, `lib.rs`, `src/types.ts`, `src/api.ts`, `src/views/settings.ts`, `src/mock.ts` |
| 6 | Subtotal e IVA calculados en el dominio | Precisión | Medio | `src-tauri/src/domain/*`, `commands.rs`, `src/types.ts`, `src/views/sale.ts`, `src/views/direct_note.ts`, `src/views/hoja.ts`, `src/mock.ts` |
| 7 | Registrar cuándo se cargó la lista de arroba | Feature (base del flujo) | Bajo | `src-tauri/src/db.rs`, `src-tauri/src/store.rs`, `commands.rs`, `lib.rs`, `src/types.ts`, `src/api.ts`, `src/mock.ts` |
| 8 | «Actualizar» en personalizados + arroba solo si no está la lista del día | Feature (flujo) | Medio | `src/views/assembly.ts`, `src-tauri/src/store.rs` |
| 9 | Cierre: documentación y checklist | Docs | — | `README.md`, `docs/esquema.mmd` |

**Orden:** 1 → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9. La 3 aprovecha las transacciones de la 2. La 8 depende de la 7. Las tareas 5 y 6 son independientes del resto: si una se atranca, se puede seguir con las otras y volver.

---

## 2. Decisiones ya tomadas (no re-abrir)

| # | Decisión | Valor por defecto |
|---|---|---|
| A | Qué significa «la lista de arroba del día ya está cargada» | La última carga completa de arroba ocurrió **hoy** (hora local). Se guarda también la fecha propia de la lista por si el usuario cambia la regla. |
| B | ¿«Actualizar» deja la cotización sin confirmar? | **No.** Hoy un preensamble vigente refresca precios sin tocar `confirmed_at`; los personalizados se comportan igual. Cambiarlo es regla de negocio y queda fuera de este plan. |
| C | Claves foráneas de partidas hacia `products` | **Diferidas.** Un producto manual/PCH dado de baja puede dejar partidas huérfanas y la migración corre al arrancar, sin poder preguntar. En su lugar se agrega un resguardo en la aplicación (Tarea 3, paso 7). |
| D | Personalizado caducado | Se actualizan precios, **no** se renueva y sigue sin poder venderse (regla actual de `renew_assembly`). |
| E | CVA en «Actualizar» | **Siempre por SKU** vía feed XML (`fetch_items(..., Some(sku))`). Nunca exportar la lista completa en este flujo. Es el comportamiento actual y se conserva. |

---

## 3. Tareas

### Tarea 1 — Elegir la mejor oferta comparando en pesos

**Problema.** `db::load_products` elige la oferta ganadora con `min_by_key(|o| (o.price.amount, o.supplier.clone()))` (`db.rs` ~1096-1100). Una oferta de **USD 150** (~MXN 2,850) le gana a una de **MXN 2,400** porque `150 < 2400`. La consulta de ofertas además ordena por `ORDER BY o.sku, o.price_amount` (`db.rs` ~978) sobre una columna `TEXT`.

**Objetivo.** La mejor oferta es la más barata **en pesos**, con el tipo de cambio vigente (incluido el override del usuario).

**Cambios**

1. `db::load_products` recibe `rate: &ExchangeRate`. Actualizar sus llamadores en `store.rs`: `load` (~218), `apply_import` (~627), `ai_normalize_titles_with` (~685), `reload_catalog` (~1560), y `db::find_by_sku` (~1464).
2. En `AppState::load` el catálogo todavía no existe cuando se cargan los productos: leer `list_rate` y `rate_override` de `settings` **antes** de llamar a `load_products` y pasar la tasa efectiva resultante. Conservar el `catalog.set_exchange_rate` actual.
3. Comparador nuevo: `min_by_key` sobre `o.price.to_mxp(rate).amount`, con `o.supplier.clone()` como desempate (mantiene `arroba` antes que `cva`).
4. Conservar la regla: primero ofertas con `stock_individual > 0`; si ninguna tiene, elegir entre todas.
5. Cambiar el orden de la consulta de ofertas a `ORDER BY o.sku, o.supplier`. El agrupador de `load_products` exige que las filas de cada `(sku, supplier)` sean contiguas; este orden lo garantiza.

**Pruebas** (módulo `tests` de `db.rs`)

- Mismo SKU con oferta `arroba` en USD 150 y `cva` en MXP 2400, T.C. 19 → gana `cva`.
- Mismo caso con T.C. 15 → gana `arroba` (150 × 15 = 2,250).
- Empate exacto en pesos → gana `arroba`.

**Verificación.** `grep -nE "o\.price\.amount, o\.supplier" src-tauri/src/db.rs` no devuelve nada.

**Commit.** `fix: la mejor oferta se elige comparando en pesos, no por importe crudo`

---

### Tarea 2 — Escribir cada documento en una sola transacción

**Problema.** `upsert_assembly` (`db.rs` ~1514), `upsert_direct_quote` (~1648) e `insert_sale_note` (~1760) ejecutan UPSERT del padre + `DELETE` de los hijos + N `INSERT` en autocommit: un fallo intermedio deja la cotización sin partidas. `record_sale_note` (`store.rs` ~1204) inserta la nota y luego actualiza `direct_quotes.note_number` en dos escrituras separadas.

**Objetivo.** Ensamble, cotización individual y nota de venta se escriben atómicos.

**Cambios**

1. En las tres funciones de `db.rs`: abrir `let tx = conn.unchecked_transaction()?;` al inicio, usar `&tx` en todas las sentencias internas y `tx.commit()?` al final (misma variante que ya usa `apply_import`, `store.rs` ~572).
2. `record_sale_note`: nota + `note_number` de la cotización individual en una sola transacción. Agregar en `db.rs` una función que reciba el `SaleNoteRecord` y el `&DirectQuote` ya actualizado y haga ambas escrituras sobre el mismo `tx`.
3. `persist_assembly` y `persist_direct_quote` usan `.expect(...)`. Devolver `Result` y propagar con `?` en las rutas que ya devuelven `Result`.

**Pruebas**

- Insertar un ensamble con 3 partidas, recargar con `load_assemblies` y encontrar las 3.
- `record_sale_note` con `direct_quote_id`: `load_direct_quotes` muestra `note_number` en la cotización y `load_sale_notes` trae la nota con sus renglones.
- La prueba de atomicidad (fallo a mitad y el documento anterior queda intacto) se agrega en la Tarea 3, cuando existan las claves foráneas que permiten provocar el fallo.

**Verificación.** `grep -c "unchecked_transaction" src-tauri/src/db.rs` ≥ 3.

**Commit.** `fix: ensambles, cotizaciones y notas se escriben en una sola transacción`

---

### Tarea 3 — Migración v13: claves foráneas, folio único e índices

**Problema.**
- `idx_assemblies_quote_number_unique` se creó en v3 y se perdió en v5 al hacer `DROP TABLE assemblies` (`db.rs` ~653). Hoy nada impide dos cotizaciones con el mismo folio.
- `assembly_items` y `sale_note_lines` no tienen claves foráneas: borrar un ensamble deja partidas huérfanas.
- No existe ningún índice secundario en la base.

**Alcance exacto de claves foráneas.** Solo estas dos tablas se recrean:

| Tabla recreada | Clave foránea nueva |
|---|---|
| `assembly_items` | `assembly_id → assemblies(id) ON DELETE CASCADE` |
| `sale_note_lines` | `note_number → sale_notes(number) ON DELETE CASCADE` |

`sale_notes.direct_quote_id` y `direct_quote_items.quote_id` **ya tienen** clave foránea desde v12 (`db.rs` ~181 y ~199): no tocarlas. Las referencias a `products` y `sale_notes.assembly_id` quedan diferidas (decisión C y nota final de esta tarea).

**Pasos**

1. Agregar `migrate_v13_integrity(conn)` y llamarla desde `migrate()` cuando `version < 13`. `PRAGMA user_version` pasa a `13`.
2. Limpiar huérfanos **antes** de recrear (son filas muertas: este es el bug):
   `DELETE FROM assembly_items WHERE assembly_id NOT IN (SELECT id FROM assemblies)` y
   `DELETE FROM sale_note_lines WHERE note_number NOT IN (SELECT number FROM sale_notes)`.
   Contar y registrar con `eprintln!` cuántas se borraron.
3. Folios duplicados: `SELECT quote_number, COUNT(*) FROM assemblies WHERE quote_number IS NOT NULL GROUP BY quote_number HAVING COUNT(*) > 1`. Si hay, conservar el folio en el registro con `created_at` más antiguo y poner `NULL` en los demás, registrando cada caso.
4. Recrear `assembly_items` y `sale_note_lines` (crear `_v13`, copiar, `DROP`, `RENAME`) dentro de una transacción, con el patrón de `migrate_v5_normalized`. Conservar columnas y claves primarias actuales (`used` en `assembly_items`; `line_no` en `sale_note_lines`).
5. `CREATE UNIQUE INDEX IF NOT EXISTS idx_assemblies_quote_number_unique ON assemblies(quote_number) WHERE quote_number IS NOT NULL;`. No hace falta recrear `assemblies`.
6. Índices secundarios (todos `IF NOT EXISTS`): `products(brand_id)`, `products(department_id)`, `products(kind)`, `products(title_source)`, `product_offers(supplier)`, `assembly_items(component_id)`, `assembly_items(assembly_id)`, `direct_quote_items(component_id)`, `sale_notes(assembly_id)`, `sale_notes(direct_quote_id)`, `sale_notes(created_at)`.
7. Resguardo en aplicación (sustituye a las claves foráneas diferidas): `AppState::remove_manual_component` (ya devuelve `Result<bool, String>`) rechaza la baja si el producto está en `assembly_items` o `direct_quote_items`, con mensaje «Este producto está en N cotización(es); quítalo de ellas antes de eliminarlo». El comando `remove_manual_component` y `src/api.ts` no cambian de firma: el error ya viaja como `String`.
8. Para probar la migración desde v12 hace falta una base que se detenga en 12. Partir el cuerpo de `migrate` en `migrate_to(conn, target: Option<i64>)` (misma secuencia, mismo comportamiento; `migrate` llama `migrate_to(conn, None)`).

**Nota.** `delete_product` (`db.rs` ~847) borra `products`, `product_offers` y `offer_stock`; no toca `assembly_items`. Por eso un producto manual usado en una cotización puede dejar partidas huérfanas hoy. El resguardo del paso 7 cierra la fuente. Una futura migración puede agregar `REFERENCES products(id)` una vez que el usuario confirme que su base no tiene partidas de productos eliminados.

**Pruebas**

- Base en v12 con ensambles, partidas, notas y una partida huérfana → tras migrar, la huérfana desaparece y el resto sigue íntegro.
- Dos ensambles con el mismo folio en v12 → tras migrar, solo uno conserva el folio.
- Idempotencia: migrar dos veces no cambia nada ni falla.
- `PRAGMA foreign_key_check` devuelve vacío.
- Borrar un ensamble ya no deja filas en `assembly_items`.
- `sqlite_master` contiene todos los índices `idx_*` nuevos.
- Atomicidad (cierra lo pendiente de la Tarea 2): tras insertar una nota con renglones, repetir la operación provocando un fallo en un renglón (dato que viole la clave foránea nueva de `sale_note_lines`) → la función devuelve error y la nota anterior queda intacta con todos sus renglones.
- `remove_manual_component` de un producto usado en un ensamble devuelve `Err` y el producto sigue en el catálogo.

**Verificación.** `cargo test` verde; en una base nueva `PRAGMA user_version` = 13.

**Commit.** `feat: migración v13 — claves foráneas, folio único e índices`

---

### Tarea 4 — `find_by_sku` con consulta puntual

**Problema.** `db::find_by_sku` (`db.rs` ~1463) llama `load_products(conn)` y recorre el resultado: reconstruye toda la base para responder un SKU. Peor: `apply_import` (`store.rs` ~577) lo llama **por cada SKU importado** dentro de la transacción, así que importar N artículos cuesta N cargas completas.

**Cambios**

1. `load_products` pasa a delegar en una función privada con filtro `only_sku: Option<&str>` que se aplica a las tres consultas (maestros, ofertas con existencias, `offer_overrides`). `load_products` público pasa `None`; `find_by_sku` pasa `Some(sku)`.
2. En `apply_import`, sustituir `db::find_by_sku(&tx, &c.sku).ok().flatten().is_some()` por una consulta de existencia `db::sku_exists(&tx, sku) -> bool` (`SELECT 1 FROM products WHERE sku = ?1`).

**Pruebas**

- `find_by_sku` de un SKU existente devuelve el mismo `Component` (id, precio, ofertas) que ese SKU dentro de `load_products`.
- SKU inexistente → `Ok(None)`.
- Respeta `offer_overrides` del SKU consultado.

**Verificación.** `grep -n "find_by_sku" src-tauri/src/store.rs` solo muestra consultas puntuales (ninguna dentro de `apply_import`).

**Commit.** `perf: find_by_sku consulta solo el SKU pedido y el import deja de cargar el catálogo por artículo`

---

### Tarea 5 — Dejar de enviar `zai_api_key` al frontend

**Problema.** `get_rate` y `set_rate` devuelven `RateInfo { zai_key, ... }` con la clave en texto plano (`commands.rs` ~224-272), y `get_zai_key` la devuelve sin restricción. `src/views/settings.ts:669` la precarga en el input y `:705` muestra sus últimos cuatro caracteres.

**Objetivo.** El frontend sabe **si hay clave guardada** y puede reemplazarla o borrarla, pero nunca la recibe.

**Cambios**

1. `commands.rs`: reemplazar `zai_key: String` por `zai_configured: bool` (verdadero si `zai_api_key` no está vacía) en `get_rate` y `set_rate`.
2. Eliminar el comando `get_zai_key` y su registro en `lib.rs` (~113). Mantener `set_zai_key`.
3. `src/types.ts:226`: `zai_configured: boolean`. `src/api.ts:96`: eliminar `getZaiKey`.
4. `src/views/settings.ts`: input `type="password"` vacío; `placeholder` «Clave guardada» si `zai_configured`, «Pega tu clave» si no. Botón «Guardar» → `setZaiKey(valor)`. Botón nuevo «Borrar clave» → `setZaiKey('')`, visible solo con `zai_configured`. Quitar el mensaje con los últimos cuatro caracteres.
5. `src/mock.ts` (~853, ~1030-1032): `zai_configured` en `get_rate`/`set_rate`, eliminar `get_zai_key`.

**Pruebas**

- Rust: serializar el `RateInfo` de `get_rate` con una clave guardada y verificar que el texto de la clave no aparece.
- `npm run build` verde (TypeScript marca cualquier uso restante de `zai_key`).

**Verificación.** `grep -rnE "zai_key|get_zai_key|getZaiKey" src/ src-tauri/src/` solo devuelve `zai_configured`, `set_zai_key`, `setZaiKey` y `zai_api_key`.

**Commit.** `fix: la clave de Z.ai deja de viajar al frontend; solo se expone si está configurada`

---

### Tarea 6 — Subtotal e IVA calculados en el dominio

**Problema.** Tres vistas recalculan el subtotal con punto flotante: `src/views/sale.ts:164-168` y `src/views/direct_note.ts:126-130` (`round2(totalR / 1.16)`) y `src/views/hoja.ts:173-177` (`Math.round(parseFloat(total) / 1.16 * 100) / 100`). El dominio ya calcula IVA con `rust_decimal` (`IVA_RATE` y `round2` en `domain/profit.rs`), pero el desglose del total no viaja al frontend.

**Objetivo.** El navegador nunca divide entre 1.16: solo muestra lo que calcula Rust.

**Cambios**

1. `domain/profit.rs`: struct serializable `DesgloseIva { subtotal, iva, total }` y función pura `desglose_iva(total: Decimal)` con `subtotal = round2(total / (Decimal::ONE + IVA_RATE))` e `iva = round2(total - subtotal)`. Usar el `round2` existente.
2. `domain/quote.rs`: `PrecioLista` gana `subtotal_lista` e `iva_lista` calculados con `desglose_iva(total_lista)`.
3. Comando nuevo `iva_breakdown(total: String) -> DesgloseIva` en `commands.rs`, registrado en `lib.rs`, con `src/types.ts`, `src/api.ts` y `src/mock.ts` (el mock calcula en centavos enteros, nunca `/1.16` en flotante).
4. `src/views/hoja.ts`: leer `precio.subtotal_lista` / `precio.iva_lista`.
5. `src/views/sale.ts` y `src/views/direct_note.ts`: llamar a `iva_breakdown` en la ruta asíncrona donde ya se arman los renglones, guardar el resultado en una variable del closure y usarla en `noteSheet()`.
6. Comprobar que los totales mostrados no cambian: comparar una hoja de cotización y una nota con un carrito de ejemplo antes y después.

**Pruebas** (`domain/profit.rs`)

- 1160.00 → subtotal 1000.00, IVA 160.00.
- 2499.90 → subtotal 2155.09, IVA 344.81.
- Invariante `subtotal + iva == total` para importes de 0.01 a 500.00 en pasos de 0.01.

**Verificación.** `grep -rn "1\.16" src/views/` no devuelve nada.

**Commit.** `fix: subtotal e IVA los calcula el dominio con decimal exacto; el navegador solo los muestra`

---

### Tarea 7 — Registrar cuándo se cargó la lista de arroba

**Problema.** Existe una sola clave `list_date` en `settings`, que se sobrescribe con cada import sea de arroba o de CVA y que guarda la fecha propia de la lista, no el momento de la carga. No hay forma de saber si la lista de arroba de hoy ya se cargó.

**Objetivo.** Guardar el momento de la última carga completa de arroba y exponerlo a la GUI.

**Cambios**

1. `apply_import` (`store.rs` ~563): `sweep_supplier` solo vale `Some("arroba")` en listas completas de arroba. Dentro de la misma transacción, cuando sea `Some("arroba")`, guardar `list_loaded_arroba` = `chrono::Local::now().to_rfc3339()` y `list_arroba_fecha` = `list_date` recibido. Un import parcial y el refresh por SKU pasan `None`: no registran nada.
2. `store.rs`: struct serializable `ListLoadStatus { arroba_loaded_today: bool, arroba_loaded_at: Option<String>, arroba_list_date: Option<String> }` y método `AppState::list_load_status()`. «Hoy» = `parse_from_rfc3339` → `with_timezone(&Local)` → `date_naive()` igual a `chrono::Local::now().date_naive()`.
3. Comando `list_load_status` en `commands.rs` y registro en `lib.rs`.
4. `src/types.ts` (`ListLoadStatus`), `src/api.ts` (`listLoadStatus`), `src/mock.ts` (`arroba_loaded_today: false`, el resto `null`).

Con esto, una lista cargada desde Ajustes → «Importar Excel» cuenta igual que una cargada desde el asistente.

**Pruebas**

- Antes de importar: `arroba_loaded_today == false`.
- Tras `import_xlsx_catalog` con `tests/fixtures/lista_nykniu.xlsx`: `true`, con `arroba_loaded_at` e `arroba_list_date` presentes.
- Tras importar `tests/fixtures/lista_cva.xlsx`: sigue sin registrar arroba.

**Verificación.** `cargo test` y `npm run build` en verde.

**Commit.** `feat: registra cuándo se cargó la última lista completa de arroba`

---

### Tarea 8 — «Actualizar» en personalizados y arroba solo si no está la lista del día

**Problema (flujo pedido por el usuario).**
1. El botón «Actualizar» solo existe para preensambles: `refreshBtn` se crea únicamente si `current?.quote_type === 'preensamble'` (`src/views/assembly.ts:1002-1005`). Un personalizado no se puede actualizar.
2. El asistente `openRefreshWizard` (`assembly.ts:675-833`) pide el XLSX de arroba siempre que hay piezas arroba (`if (buckets.arroba.length > 0)`, ~736), aunque la lista del día ya esté cargada.
3. CVA ya se consulta por SKU (`refresh_assembly_feed`, `store.rs:822-925` → `fetch_items(..., Some(sku))`). Se conserva. Único ajuste: si el ensamble no tiene SKUs de CVA, el backend devuelve el error «…no tiene componentes de CVA que actualizar» (~836); el frontend dejará de invocarlo en ese caso.

**Comportamiento objetivo**

- El botón «Actualizar» aparece en preensambles y en personalizados.
- Al pulsarlo, el asistente muestra el conteo por proveedor (CVA / arroba / PCH-manual) y luego:
  - **Arroba:** si hay piezas arroba y `arroba_loaded_today` es `true`, **no pide el archivo** y muestra «lista del día ya cargada (HH:MM)». Si es `false`, pide el XLSX como hoy; si el usuario cancela, sigue con el aviso actual.
  - **CVA:** siempre por SKU vía feed XML. Sin SKUs de CVA se omite, sin error.
  - **PCH / manual:** aprobación manual obligatoria, igual que hoy.
  - **Renovación:** solo preensambles caducados (`renewAssembly`). En un personalizado caducado se muestra el aviso de la decisión D y no se intenta renovar.
- La cotización conserva su estado de confirmación (decisión B).

**Cambios en `src/views/assembly.ts`**

1. ~1002: crear `refreshBtn` para `quote_type === 'preensamble'` y `'personalizado'`. `title`: «Actualiza precios y existencias (CVA por SKU vía feed XML, arroba con el XLSX solo si no está la lista del día, PCH con tu aprobación)».
2. `openRefreshWizard` pasa a ser `async`: consulta `api.listLoadStatus()` al inicio y guarda `const arrobaAlDia = status.arroba_loaded_today;`. El botón ya la llama desde un `click`.
3. Fila «Arroba» del resumen (~819-821): con `arrobaAlDia`, texto derecho «lista del día ya cargada (HH:MM)» en lugar del conteo. Formatear HH:MM desde `arroba_loaded_at` en hora local.
4. En `run()`: el bloque de arroba se ejecuta con `if (buckets.arroba.length > 0 && !arrobaAlDia)`. Si `arrobaAlDia` y hay piezas arroba, agregar al array `avisos`: «arroba: se usó la lista cargada a las HH:MM».
5. En `run()`: `api.renewAssembly(id)` solo si `caducada && current.quote_type === 'preensamble'`. Si es personalizado caducado, aviso: «Este personalizado está caducado: se actualizan precios, pero no se puede vender. Genera uno nuevo.»
6. En `run()`: `api.refreshAssemblyFeed(id)` solo si `buckets.cva.length > 0`; si no, construir `{ items: [], skipped: 0, not_found: 0, out_of_stock: [] }` para que `renderReport` reciba lo mismo. El estado «Consultando el feed de CVA (N SKU)…» también queda condicionado.
7. Textos: título del modal «Actualizar cotización» (~833); cuerpo (~811-814) con «cotización» en vez de «preensamble» y el caso de personalizado caducado.

**Cambios en backend.** Ninguno de comportamiento. Solo comentarios y mensajes de `store.rs` que digan «preensamble» donde ya aplica a ambos tipos (~76, ~789-791, ~818-821). No renombrar `refresh_assembly_feed` ni `renew_assembly`: `src/api.ts` depende de esos nombres.

**Pruebas**

- Rust: no se agregan (el backend no cambia). Las de la Tarea 7 cubren la regla.
- `npm run build` verde y smoke con mock en navegador (sección 4).

**Verificación.** `grep -n "Actualizar preensamble" src/` no devuelve nada; en `src/views/assembly.ts` el botón ya no depende solo de `'preensamble'`.

**Commits.**
- `feat: los personalizados también tienen «Actualizar»; CVA por SKU y renovación solo en preensambles`
- `feat: el asistente pide la lista de arroba solo si no está cargada la del día`

---

## 4. Cierre (Tarea 9)

### Documentación

- `README.md`: badge de tests con el número real; quitar LibreOffice de los requisitos (los `.xls` los lee `calamine`, `suppliers.rs` ~686); reescribir «Actualizar preensamble» con el flujo nuevo; «Persistencia» a esquema v13.
- `docs/esquema.mmd`: encabezado «versión 13»; claves foráneas de `ASSEMBLY_ITEMS` y `SALE_NOTE_LINES`; nota sobre `idx_assemblies_quote_number_unique` y los índices secundarios; claves `list_loaded_arroba` y `list_arroba_fecha` en `SETTINGS`.
- Incluir `docs/auditoria/` (reportes y este plan) en este commit, salvo indicación contraria del usuario.

**Commit.** `docs: esquema v13, flujo de actualización y requisitos al día`

### Checklist de smoke en escritorio (lo hace el usuario)

- [ ] `npm run tauri dev` arranca y migra la base existente a v13 (`PRAGMA user_version` = 13 en `presupuestos.db`).
- [ ] Catálogo: un SKU con ofertas en USD y en MXP muestra como mejor la más barata en pesos.
- [ ] Ajustes → tipo de cambio: la clave de Z.ai no aparece escrita; solo «Clave guardada» y el botón «Borrar clave».
- [ ] Hoja de cotización y notas de venta: Subtotal + IVA = Total con los importes del backend.
- [ ] Preensamble → «Actualizar» sin la lista de arroba del día: pide el XLSX. Tras cargarla, un segundo «Actualizar» ya no lo pide y muestra «lista del día ya cargada».
- [ ] Lista de arroba cargada desde Ajustes por la mañana: «Actualizar» ya no la pide.
- [ ] Personalizado: el botón «Actualizar» aparece, consulta CVA solo por sus SKUs y conserva su estado de confirmación.
- [ ] Personalizado caducado: «Actualizar» muestra el aviso y no intenta renovar.
- [ ] Ensamble con solo PCH/manual: sigue pidiendo la aprobación.
- [ ] Eliminar un producto manual que está en una cotización: la app lo rechaza con el mensaje y el producto sigue en el catálogo.

### Reporte final del agente

Entregar en el chat: commits (hash + mensaje), resultado de `cargo test` (passed / failed), resultado de `npm run build`, conteo de huérfanos y folios duplicados corregidos por la migración en la base del usuario si llegó a verse, y toda desviación respecto de este plan con su motivo.

---

## 5. Lo que no se toca

- Regla del tipo de cambio redondeado hacia arriba al entero (`ExchangeRate::effective`).
- IVA 16% y la fórmula del precio cargado `P ÷ (1 − c)`.
- Vigencias (preensamble: día 1 del mes siguiente; personalizado: 15 días), estados de cotización y la regla «caducada no vende».
- Inventario elegible por flujo (arroba CEN + AVE-2 + CEDIS; CVA `Disp` para ensamble, `Disp + Disp CD` para venta).
- Los adaptadores de proveedor y su orden en `adapters()`.
- Nombres de comandos en `src/api.ts`.
- El feed de CVA **siempre por SKU** en «Actualizar».
