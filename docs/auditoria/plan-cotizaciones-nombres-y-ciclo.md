# Plan — Cotizaciones: Cliente, Atiende y Referencia; vencidas, archivadas y eliminación

> **Documento de ejecución para un agente de IA.** Cada tarea dice qué tocar, cómo probarla y cuándo pasar a la siguiente. Se ejecuta en orden. Al cerrar cada tarea: `cargo test` + `npm run build` en verde, commit y push.
>
> **Línea base:** commit `52ffb74` (rama `main`) · esquema SQLite v14 · 196 pruebas aprobadas y 1 ignorada en `cargo test` (confirmarlo en la primera corrida). Al terminar: **210 aprobadas** y esquema **v15**. Este plan suma 14 pruebas: si otro plan ya corrió, parte del conteo que marque `cargo test`.
> **Origen:** petición del usuario del 11 de diciembre de 2026: una propuesta visual para organizar las cotizaciones vencidas, su archivado y su eliminación, y corregir el campo «Nombre», «dado que normalmente ahí va el nombre de la persona a la que se dirige la cotización y no quien atiende». Diagnóstico en `docs/auditoria/auditoria-2026-12-11.md`, §4 y §5. La propuesta visual está en `docs/propuestas/cotizaciones.html` (se abre en el navegador; cada pantalla se elige con `?vista=selector`, `vencidas`, `archivadas`, `eliminar`, `nueva`, `nueva-pre`, `cotizacion` o `promociones`). **APROBADA por el usuario el 11 de diciembre de 2026:** los textos y la organización de las pantallas de la propuesta son los que este plan construye.
>
> **Qué NO cambia:**
> - Las reglas de vigencia: personalizado 15 días después del alta, preensamble el día 1 del mes siguiente, «En fabricación» no vence.
> - El folio (formato y contador compartido), la confirmación, la nota de venta y sus reglas.
> - El flujo de ventas individual: nacen, se cotizan y se venden igual; solo ganan archivado, restauración y la confirmación al borrar.
> - Los precios, la hoja y sus textos (eso va en `plan-msi-y-modulos.md`).
>
> **Compatibilidad.** La migración v15 sale de este plan y ninguna otra la lleva. Comparte archivos con los otros dos planes del 11 de diciembre (`src/views/assembly.ts`, `quote.ts`, `settings.ts`, `direct_cart.ts`, `src/main.ts`, `src/mock.ts`, `src/types.ts`, `README.md`): si alguno ya se ejecutó, las líneas de este documento se movieron — ubica cada punto por el símbolo, no por el número de renglón.
>
> **Orden recomendado entre los tres:** rendimiento → meses y módulos → este. Este plan es el que más interfaz rehace y conviene que el usuario apruebe antes la propuesta visual.

---

## 0. Reglas de operación

1. **Grafo primero.** Ubicar cada módulo con `graphify query "..."` sobre `graphify-out/graph.json`. `grep` solo para verificaciones puntuales.
2. **Compilar una vez por tarea, al final.** `cd src-tauri && cargo test` y `npm run build`. Con rojo no se avanza.
3. **Un commit por tarea** y push inmediato. Mensajes estilo senior: `feat:` / `fix:` / `perf:` / `docs:` más una frase corta en minúsculas.
4. **Nada de red en las pruebas.** Todo se prueba con funciones puras y datos sintéticos.
5. **No tocar la base del usuario.** No abrir ni modificar `presupuestos.db`. Nunca `cargo test -- --ignored`. Las migraciones se prueban sobre bases en memoria o temporales, como las anteriores (helpers `conn_v12` y `conn_v13` de `src-tauri/src/db.rs:2838-2856`).
6. **El simulador a la par.** Cada cambio de contrato se repite en `src/mock.ts` con un comentario `// Misma regla que…`.
7. **Argumentos de comandos en camelCase.** Tauri los lee así (`ArgumentCase::Camel`, búsqueda exacta). Los parámetros nuevos van en camelCase en `src/api.ts` (`includeArchived`, `attendedBy`, `assemblyId`, `archived`).
8. **Sin cambios de comportamiento no pedidos.** No renombrar comandos existentes de `src/api.ts`. En `styles.css` solo lo que indica la tarea 5, con los tokens y radios existentes.
9. **Mensajes nuevos en «cotización», no «ensamble».** Los mensajes anteriores no se reescriben.
10. **Detenerse y preguntar** solo si hace falta cambiar una regla de negocio (precios, vigencias, folios, confirmación). Las decisiones ya tomadas están en la sección 2.
11. **Smoke de escritorio lo hace el usuario** al final (sección 4). Antes respaldará su base: la app migra a v15 al arrancar.

```bash
cd src-tauri && cargo test      # 196 passed, 1 ignored hoy; debe llegar a 210 passed
cd .. && npm run build          # tsc + vite build
git rev-parse --short HEAD
```

---

## 1. Resumen de tareas

| # | Tarea | Tipo | Riesgo | Archivos principales |
|---|---|---|---|---|
| 1 | Migración v15: quién atiende y fecha de archivado | Backend | Medio | `src-tauri/src/db.rs`, `domain/assembly.rs`, `domain/direct_quote.rs` |
| 2 | Nombres en el backend | Backend | Bajo | `store.rs`, `commands.rs`, `lib.rs` |
| 3 | Ciclo de vida en el backend: archivar, bloquear y borrar | Backend | Medio | `store.rs`, `commands.rs`, `lib.rs`, `db.rs` |
| 4 | Tipos, API y simulador | Frontend | Bajo | `src/types.ts`, `src/api.ts`, `src/mock.ts` |
| 5 | Lista de cotizaciones con pestañas Vigentes · Vencidas · Archivadas | Frontend | Medio | `src/views/quote_list.ts` (nuevo), `assembly.ts`, `direct_cart.ts`, `src/styles.css` |
| 6 | Alta, «Nueva desde aquí» y Referencia | Frontend | Medio | `assembly.ts`, `src/main.ts`, `src/views/profit.ts`, `src/ui.ts` |
| 7 | Cliente y Atiende en las hojas | Frontend | Bajo | `src/views/quote.ts`, `direct_quote_view.ts`, `direct_cart.ts`, `settings.ts` |
| 8 | Eliminar con confirmación y avisos de estado | Frontend | Bajo | `src/ui.ts`, `assembly.ts`, `direct_cart.ts`, `src/views/quote.ts`, `direct_quote_view.ts` |
| 9 | Cierre: README y esquema | Docs | — | `README.md`, `docs/esquema.mmd` |

---

## 2. Decisiones ya tomadas (no re-abrir)

| # | Decisión | Valor |
|---|---|---|
| A | Tres conceptos, tres nombres | **Cliente**: a quién va; se imprime bajo «Para:». **Atiende**: quién vende; se imprime bajo «Atiende:». **Referencia**: cómo encontrarla en la lista; **no se imprime**. En las plantillas la referencia es el «Nombre de la plantilla». |
| B | Qué se pide al crear | **Personalizado:** Cliente (obligatorio, como hoy), Atiende (prellenado con el valor de Ajustes, editable) y Referencia (opcional). **Preensamble:** Nombre de la plantilla (obligatorio) y Atiende. |
| C | Qué muestran las listas | Personalizado: el cliente; si no tiene, la referencia. Plantilla: su nombre. Barra de pasos y Ganancias, igual. |
| D | Cotizaciones viejas | **No se renombran solas.** En la base del usuario 26 de 46 traen un nombre de persona y 30 no tienen cliente. En el paso Cotización, una personalizada sin cliente ofrece: «Nombre anterior: «X» · Usarlo como cliente». Al usarlo, el nombre pasa a Cliente y la referencia queda vacía. |
| E | «Atiende» vacío | La hoja imprime «—», como hoy. Al crear se copia el valor de Ajustes → Cotización. La migración copia ese valor a las cotizaciones existentes. |
| F | «Nueva desde aquí» (hoy «Duplicar») | Copia partidas y marcas de usado. Nace sin folio, sin confirmar y sin archivar. Si el origen es un **personalizado**, hereda cliente y atiende (es el mismo cliente). Si es una **plantilla**, nace sin cliente y su referencia es «{nombre de la plantilla} (personalizado)». |
| G | Estados | Vigente, En fabricación y Caducada (como hoy, se calculan) más **Archivada** (nuevo: fecha de archivado). |
| H | Archivar | Cualquier cotización, de cualquier estado. Las archivadas no salen en la lista principal, no se eligen al abrir la app y no cuentan en los avisos de agotados. **No se borra nada**: se restauran con un clic y quedan como estaban (hasta su folio y su confirmación). |
| I | «Archivar todas las vencidas» | Solo personalizadas caducadas. Las plantillas caducadas no se tocan (se renuevan con «Actualizar»). Pide confirmación con el número. |
| J | Archivada: qué se puede | Ver, exportar, editar partidas, cambiar Cliente, Atiende y Referencia, restaurar y eliminar. **No:** confirmar, asignar folio, marcar «En fabricación» ni emitir nota de venta. |
| K | Caducada: qué se puede | Editar y marcar «En fabricación» (hoy revive la cotización), igual que siempre. **No:** confirmar, asignar folio ni exportar (hoy sí se puede; la hoja imprimiría una fecha de vencimiento fresca sobre precios que ya no se honran). Emitir nota ya estaba bloqueado. El aviso en todos los casos: «La cotización X está vencida (desde el D): genera una nueva desde aquí para venderla.» |
| L | Eliminar | Pide confirmación con folio, cliente y fecha de alta. Borra la cotización con sus partidas. **No se puede deshacer** (para eso existe archivar). Las que tienen nota de venta emitida no se pueden borrar: misma regla que ya tenían las individuales. |
| M | Buscador | Folio, cliente o referencia; sin distinguir mayúsculas ni acentos. |
| N | Lista | Tres pestañas con conteo: **Vigentes** (vigentes y en fabricación), **Vencidas**, **Archivadas**. Más recientes primero. Las ventas individuales no vencen: solo traen Vigentes y Archivadas. |
| O | Al borrar o al abrir la app | Se elige la primera cotización no archivada. |

**Las que puedes cambiar sin afectar a las demás:** K (que las vencidas sigan pudiendo confirmarse y exportarse: se quita una condición), I (incluir plantillas caducadas) y F (que la copia no herede el cliente). Las demás son la forma más simple de cumplir lo pedido.

---

## 3. Tareas

### Tarea 1 — Migración v15: quién atiende y fecha de archivado

**Qué.** Tres columnas nuevas y sus campos. Nadie las usa todavía.

**`src-tauri/src/db.rs`:**

1. Función nueva `migrate_v15_cotizaciones(conn)`:

   ```sql
   ALTER TABLE assemblies    ADD COLUMN attended_by TEXT;
   ALTER TABLE assemblies    ADD COLUMN archived_at TEXT;
   ALTER TABLE direct_quotes ADD COLUMN archived_at TEXT;

   -- Quién atiende en las cotizaciones existentes: el valor de Ajustes.
   UPDATE assemblies
      SET attended_by = (SELECT NULLIF(TRIM(value), '')
                           FROM settings WHERE key = 'empresa_atiende')
    WHERE attended_by IS NULL;
   ```

   La llave va con la constante `quote::KEY_ATIENDE`, no escrita a mano.
2. Compuerta en `migrate_to` (119-174): después del bloque de v14 (169-171), `if version < 15 && 15 <= tope { migrate_v15_cotizaciones(conn)?; }`, y `target.unwrap_or(15)` (línea 172).
3. `upsert_assembly` (2385-2415): `attended_by` y `archived_at` en el `INSERT` y en el `DO UPDATE`. Sin esto, cada guardar los perdería.
4. `load_assemblies` (2444 en adelante): leer las dos columnas. `archived_at` en RFC 3339; ilegible → `None`.
5. `write_direct_quote` (el upsert que usa `upsert_direct_quote`, líneas 2567-2572) y `load_direct_quotes` (2579 en adelante): `archived_at`.
6. Helper de pruebas `conn_v14()` junto a `conn_v12` y `conn_v13` (2838-2856), con `migrate_to(&c, Some(14))`.
7. **Cuidado con las pruebas viejas:** desde esta tarea `upsert_assembly` escribe columnas que una base detenida en v13 o v14 no tiene. Si alguna prueba escribía cotizaciones sobre `conn_v13()` (o sobre una base v14), migra esa conexión a la versión actual antes de escribir.

**Dominio:**

- `Assembly` (`src-tauri/src/domain/assembly.rs:190-218`): `#[serde(default)] pub attended_by: Option<String>` y `#[serde(default)] pub archived_at: Option<DateTime<Utc>>`, cada uno con su comentario. `Assembly::new` (225-244) los inicia en `None`. Método nuevo `set_attended_by(&mut self, Option<String>)`, igual que `set_client_name` (338-343): recorta; vacío → `None`.
- `DirectQuote` (`src-tauri/src/domain/direct_quote.rs:24-44`): `archived_at`. El comentario de `attended_by` (línea 33: «los ensambles usan su nombre; aquí no lo hay») deja de ser cierto en la tarea 2: reescribirlo.

**Pruebas nuevas** (en `mod tests` de `db.rs`):

| Nombre | Qué prueba |
|---|---|
| `migracion_v15_agrega_atiende_y_archivado` | Conexión detenida en v14 con una cotización insertada a mano (SQL directo, sin `upsert_assembly`) y `empresa_atiende` = «Haru»: tras `migrate_to(&c, None)`, `user_version` es 15, las tres columnas existen, la cotización trae `attended_by = "Haru"` y conserva sus partidas. Con `empresa_atiende` vacía o ausente, queda `None` |
| `assemblies_roundtrip_con_atiende_y_archivado` | Guardar y leer devuelve `attended_by` y `archived_at`; al guardar la misma cotización con `archived_at = None`, la fecha se quita |
| `direct_quotes_roundtrip_con_archivado` | Lo mismo para una cotización individual |

**Verificación.** `cargo test`: 199 passed, 1 ignored. `npm run build` verde (no toca TypeScript).
**Commit.** `feat: migración v15 con quien atiende y la fecha de archivado de las cotizaciones`

---

### Tarea 2 — Nombres en el backend

**Qué.** El alta y la copia guardan quién atiende, la referencia admite reglas por tipo y el resumen de la lista lleva cliente, atiende y archivado. Con esto la interfaz vieja sigue funcionando: los parámetros nuevos son opcionales.

**`src-tauri/src/store.rs`:**

1. `create_assembly_for` (770-781) gana `attended_by: Option<String>` y devuelve `Result<Assembly, String>`:
   - `name` recortado. Si es vacío y el tipo es `Preensamble` → `Err("La plantilla necesita un nombre.")`; si es `Personalizado`, se guarda vacío.
   - `attended_by` pasa por `set_attended_by`.
   - El error de `persist_assembly` se propaga en vez de `expect`.
   - El helper de pruebas `create_assembly` (762-765, `#[allow(dead_code)]`) sigue devolviendo `Assembly` (hace `expect` y pasa `None, None`).
2. `duplicate_assembly` (783-807), decisión F:

   ```rust
   copy.name = if source.quote_type == QuoteType::Preensamble {
       format!("{} (personalizado)", source.name)   // ya no se apila: solo desde plantilla
   } else {
       source.name.clone()
   };
   // Un personalizado se duplica para el mismo cliente; una plantilla nace sin cliente.
   copy.client_name = if source.quote_type == QuoteType::Personalizado { source.client_name.clone() } else { None };
   copy.attended_by = source.attended_by.clone();
   copy.archived_at = None;
   ```

   `based_on` (800-803) no cambia.
3. `rename_assembly` (1014-1020) devuelve `Result<Assembly, String>`: recorta; vacío solo si es `Personalizado`; si no, `Err("La plantilla necesita un nombre.")`; no existe → `Err("Cotización no encontrada.")`; el error de base se propaga en vez de `expect`.
4. Nuevo `set_assembly_attended_by(id, attended_by: Option<String>) -> Result<Assembly, String>`, gemelo de `set_assembly_client` (1023-1036).

**`src-tauri/src/commands.rs`:**

- `AssemblySummary` (343-357) gana `client_name: Option<String>`, `attended_by: Option<String>` y `archived_at: Option<DateTime<Utc>>`; `summarize` (359-381) los llena.
- `create_assembly` (392-405): parámetro nuevo `attended_by: Option<String>`; `?` en vez de `Ok(...)`.
- `rename_assembly` (471-479): adaptar al `Result` (ya no hay `.ok_or_else`).
- Comando nuevo `set_assembly_attended_by(assembly_id: String, attended_by: Option<String>) -> CmdResult<Assembly>`; registrarlo en `src-tauri/src/lib.rs:60-128`.

**Pruebas nuevas** (en `mod tests` de `store.rs`):

| Nombre | Qué prueba |
|---|---|
| `create_assembly_guarda_quien_atiende_y_rechaza_plantilla_sin_nombre` | Personalizado con cliente y atiende vacío («  ») los guarda; preensamble sin nombre da «La plantilla necesita un nombre.» |
| `duplicate_desde_preensamble_nace_sin_cliente` | Referencia «{nombre} (personalizado)», sin cliente, con el atiende de la plantilla, sin folio ni confirmación; y al volver a duplicar esa copia, la referencia no lleva dos veces «(personalizado)» |
| `duplicate_de_un_personalizado_hereda_cliente_y_atiende` | Misma cliente y atiende, misma referencia, `archived_at = None` |
| `rename_permite_referencia_vacia_solo_en_personalizados` | Vacío en un personalizado deja `""`; en una plantilla da error; los espacios se recortan |
| `set_assembly_attended_by_recorta_y_vacio_limpia` | « Haru » → «Haru»; `None` o vacío → `None` |

La prueba `duplicate_from_preensamble_records_origin` (2155-2183) debe seguir pasando sin cambios.

**Verificación.** `cargo test`: 204 passed, 1 ignored. `npm run build` verde.
**Commit.** `feat: las cotizaciones guardan quien atiende y la referencia sigue reglas por tipo`

---

### Tarea 3 — Ciclo de vida en el backend: archivar, bloquear y borrar

**Qué.** Archivar y restaurar, archivar todas las vencidas, los bloqueos de las decisiones J y K, y el borrado protegido.

**`src-tauri/src/store.rs`:**

1. **Avisos de agotados:** `snapshot_live_items` (519-527) también salta las archivadas.
2. **`archive_assembly(id, archived: bool) -> Result<Assembly, String>`:** pone `archived_at = now` o `None`. **No toca `updated_at`** (al restaurar no debe saltar al inicio de la lista). Persiste.
3. **`archive_expired_assemblies() -> Result<usize, String>`** (decisión I): con el `today` local, junta las que tienen `archived_at = None`, son `Personalizado` y están `Caducada`; las archiva **en una sola transacción** con una función nueva de `db.rs` (`archive_many(conn, ids, at)`), y actualiza la memoria solo si la transacción commitó. Devuelve cuántas.
4. **`delete_assembly(id) -> Result<bool, String>`** (1038-1044): si `db::has_sale_note_for_assembly(conn, id)` (función nueva: `EXISTS` sobre `sale_notes.assembly_id`) → `Err("Esta cotización ya tiene nota de venta emitida y no se puede borrar.")`. El error de base se propaga en vez de `expect`.
5. **Guardián común** (función privada junto a los métodos):

   ```rust
   /// Una cotización archivada no vende; una vencida tampoco: se genera una nueva.
   fn ensure_sellable(asm: &Assembly, today: chrono::NaiveDate) -> Result<(), String>
   ```

   - archivada → `Err("La cotización {folio o "sin folio"} está archivada: restáurala para usarla.")`;
   - caducada → `Err("La cotización {folio} está vencida (desde el {dd/mm/aaaa}): genera una nueva desde aquí para venderla.")`.

   Se aplica en `confirm_assembly` (1312), `assign_quote_number` (1002-1012) y `record_sale_note` (1234, junto al bloque de caducada que ya existe en 1243-1251). En `assign_quote_number`, **validar antes de sacar número** (hoy la línea 1003 quema el folio y después busca la cotización).
6. **`set_fabrication` (809-819):** rechaza solo las archivadas (decisión K: una vencida sí se puede).
7. **Ventas individuales:** `DirectQuoteSummary` (160-173) gana `archived_at`; `direct_quotes(&self, include_archived: bool)` (1055-1071); nuevo `archive_direct_quote(id, archived) -> Result<DirectQuote, String>` (misma regla: no toca `updated_at`); `assign_direct_quote_number` (1186-1196) y la rama individual de `record_sale_note` rechazan las archivadas con el mismo mensaje.

**`src-tauri/src/commands.rs`** (registrar lo nuevo en `lib.rs`):

| Comando | Firma |
|---|---|
| `list_assemblies` (384-387) | gana `include_archived: Option<bool>`; las archivadas solo entran si es `Some(true)` |
| `archive_assembly` | `(assembly_id: String, archived: bool) -> CmdResult<Assembly>` |
| `archive_expired_assemblies` | `() -> CmdResult<usize>` |
| `delete_assembly` (482-486) | `CmdResult<bool>` con `?` |
| `list_direct_quotes` (833-836) | gana `include_archived: Option<bool>` |
| `archive_direct_quote` | `(quote_id: String, archived: bool) -> CmdResult<DirectQuote>` |

**Pruebas nuevas** (en `mod tests` de `store.rs`):

| Nombre | Qué prueba |
|---|---|
| `archived_assemblies_leave_the_main_list_and_reports` | `list_assemblies` sin archivadas no la trae; con `Some(true)` sí; `snapshot_live_items` no la cuenta; restaurar limpia la fecha y conserva folio y confirmación |
| `archive_expired_only_takes_caducados_personales` | Con una personalizada vencida, una plantilla vencida, una vigente y una en fabricación vieja: archiva solo la primera y devuelve 1 |
| `delete_rejects_assembly_with_sale_note` | Con nota emitida da error y la cotización sigue; sin nota se borra con sus partidas |
| `archived_and_caducada_block_confirm_folio_and_note` | Archivada y vencida: `confirm_assembly`, `assign_quote_number` y `record_sale_note` dan su mensaje, y el contador de folios no avanza |
| `archived_blocks_fabrication_but_caducada_does_not` | `set_fabrication` en archivada da error; en vencida la marca y deja de estar vencida |
| `archived_direct_quotes_leave_the_list_and_block_their_note` | Lista con y sin archivadas; restaurar; folio y nota rechazados en archivada |

La prueba `renew_assembly_redates_caducado` (3425) y las demás de vigencia siguen igual: **renovar una plantilla no se bloquea**.

**Verificación.** `cargo test`: 210 passed, 1 ignored. `npm run build` verde (la interfaz vieja sigue compilando: los parámetros nuevos son opcionales).
**Commit.** `feat: cotizaciones archivables, vencidas que ya no se confirman ni exportan, y borrado protegido por nota`

---

### Tarea 4 — Tipos, API y simulador

**Qué.** El frontend conoce los contratos nuevos. Sin cambiar pantallas todavía.

1. **`src/types.ts`:** `Assembly` gana `attended_by: string | null` y `archived_at: string | null`; `AssemblySummary` gana `client_name`, `attended_by` y `archived_at`; `DirectQuote` y `DirectQuoteSummary` ganan `archived_at`.
2. **`src/api.ts`** (camelCase):
   - `listAssemblies(includeArchived?: boolean)` → `{ includeArchived: includeArchived ?? false }`;
   - `createAssembly(name, quoteType, clientName, attendedBy?)`;
   - `listDirectQuotes(includeArchived?)`;
   - nuevas `setAssemblyAttendedBy(assemblyId, attendedBy)`, `archiveAssembly(assemblyId, archived)`, `archiveExpiredAssemblies()`, `archiveDirectQuote(quoteId, archived)`.
3. **`src/mock.ts`, las mismas reglas** (comentario `// Misma regla que…`): los campos nuevos en los resúmenes; al crear copia «Atiende por defecto»; duplicar con la decisión F; referencia vacía solo en personalizados; archivar, restaurar y archivar vencidas; los tres bloqueos (archivada, vencida, nota emitida) con los mismos mensajes; folio no quemado al rechazar.

**Verificación.** `npm run build` verde. `cargo test` sigue en 210. Si existe en esta máquina, correr el auditor de argumentos: `python3 -I "data/raw/cva-feed-2026-12-05/clasificador-v2/auditar_argumentos.py" "<raíz del repo>"` → 0 discrepancias.
**Commit.** `feat: la interfaz conoce quien atiende, el archivado y los bloqueos de las cotizaciones`

---

### Tarea 5 — Lista de cotizaciones con pestañas Vigentes · Vencidas · Archivadas

**Qué.** El menú desplegable nativo se cambia por una lista con pestañas, buscador ampliado y acciones por renglón. Es el mismo componente en los dos flujos. Referencia visual: `docs/propuestas/cotizaciones.html?vista=selector`, `?vista=vencidas` y `?vista=archivadas` (imágenes `cotizaciones-selector.png`, `-vencidas.png`, `-archivadas.png`). Los textos son los de la propuesta.

**Archivo nuevo `src/views/quote_list.ts`:**

```ts
export type EstadoCotizacion = 'vigente' | 'fabricacion' | 'caducada' | 'archivada';

export interface QuoteRow {
  id: string;
  folio: string | null;
  tipo: 'preensamble' | 'personalizado' | 'individual';
  titulo: string;            // cliente o referencia
  subtitulo: string | null;  // «Ref. «PC diseño i7» · Atiende: Haru»
  estado: EstadoCotizacion;
  detalle: string;           // «Vigente · vence el 25 de dic»
  acciones?: { texto: string; alHacerClic: () => void; peligro?: boolean }[];
}

export interface QuoteListOptions {
  rows: QuoteRow[];          // TODAS, archivadas incluidas
  selectedId: string | null;
  tabs: Array<'vigentes' | 'vencidas' | 'archivadas'>;
  onSelect: (id: string) => void;
  onNueva: () => void;
  /** Solo cuando «vencidas» está en tabs: botón «Archivar todas (n)». */
  onArchivarVencidas?: (n: number) => void;
}

export function createQuoteList(opts: QuoteListOptions): {
  node: HTMLElement;
  /** Repinta con filas nuevas conservando pestaña, búsqueda y foco. */
  repintar(rows: QuoteRow[], selectedId: string | null): void;
};
```

**Comportamiento:**

1. **Pestañas con conteo:** Vigentes (vigentes y en fabricación) · Vencidas · Archivadas. Al pie, como renglones plegados, las otras dos pestañas con su conteo: al pulsarlas se cambia de pestaña.
2. **Buscador** («Buscar por folio, cliente o referencia…») con botón de limpiar. Busca en folio, título y subtítulo sin mayúsculas ni acentos (`normalize('NFD')` + quitar diacríticos + mayúsculas). Filtra dentro de la pestaña activa.
3. **Renglones:** folio (o «—»), chip de tipo, título, subtítulo y estado a la derecha. Selección con banda y barra laterales del color de acento.
4. **Avisos por pestaña:** en Vencidas, «Las cotizaciones vencidas ya no se pueden vender. Genera una nueva a partir de una vieja, o archívala para quitarla de esta lista. / Archivar no borra nada: puedes restaurarla cuando quieras.» En Archivadas, «Las cotizaciones archivadas se conservan por si un cliente regresa. Se restauran con un clic y siguen pudiendo exportarse.»
5. **Teclado:** contenedor con `role="listbox"` y `tabindex="0"`; renglones con `role="option"` y `aria-selected`. Flechas arriba y abajo mueven la selección, Enter o espacio eligen. El buscador conserva el foco al repintar.
6. **Vacíos:** «No hay cotizaciones vigentes. Crea una con «Nueva cotización».», «No hay cotizaciones vencidas.», «No hay cotizaciones archivadas.»; con búsqueda: «Nada coincide con «X» en esta pestaña.»
7. **El componente vive fuera del repintado de la vista:** la vista lo crea una vez y llama `repintar(...)` tras cada carga. Hoy `render()` reconstruye el encabezado completo (`src/views/assembly.ts:1182-1200`, `942-1156`); cambiar a: arriba la lista, abajo la barra de la cotización elegida (chips + acciones).

**`src/views/assembly.ts`:**

- Estado nuevo `tab` (inicial: vigentes). Fuera `searchNumber`, `SELECTOR_GROUPS`, `applyFilters`, el `select` y su `fillSelector`/`refreshSelector` (683-694, 946-998).
- `loadAssemblies` (51-66) y `mutate` (95-101) piden `api.listAssemblies(true)`; la selección por defecto es la primera **no archivada** (decisión O).
- Filas: título con la regla de la decisión C (cliente, o referencia si no hay); subtítulo «Ref. «…» · Atiende: …» solo con lo que exista; `detalle` con fecha corta («vence el 25 de dic», «Vencida el 16 de nov · hace 25 días», «Archivada el 20 de nov»).
- Acciones por renglón: en Vencidas, «Nueva desde aquí» y «Archivar»; en Archivadas, «Restaurar» y «Eliminar». Los otros botones llegan en las tareas 6 y 8; aquí «Archivar» y «Restaurar» llaman `api.archiveAssembly(id, true | false)` y recargan; «Archivar todas (n)» llama `api.archiveExpiredAssemblies()` después de confirmar (el diálogo de confirmación se crea en la tarea 8; aquí basta `window.confirm` y la tarea 8 lo reemplaza).
- Barra de la cotización elegida: chips de tipo, título, folio, estado, quién atiende y las acciones de siempre.

**`src/views/direct_cart.ts`:** `renderSelector` (140-237) usa el mismo componente con `tabs = ['vigentes', 'archivadas']` (no vencen). Se van `GRUPOS` y el `select` (125-128, 157-182). Filas: cliente (o «sin cliente»), «N productos», nota; acciones en Archivadas: «Restaurar» y «Eliminar».

**`src/styles.css`:** estilos de la lista (`.ql-*`) y de la barra (`.selbar`) con los tokens y radios existentes, como en la propuesta.

**Verificación.** `npm run build` verde. En el navegador: las tres pestañas cuentan bien; el buscador encuentra «jose» con «José» y por referencia; archivar una cotización la quita de Vigentes y aparece en Archivadas; restaurar la regresa con su folio; «Archivar todas» no toca plantillas vencidas ni las que están en fabricación. `cargo test` sigue en 210.
**Commit.** `feat: lista de cotizaciones con pestañas vigentes, vencidas y archivadas`

---

### Tarea 6 — Alta, «Nueva desde aquí» y Referencia

**Qué.** Las pantallas donde el nombre se cruzaba. Referencia visual: `docs/propuestas/cotizaciones.html?vista=nueva` y `?vista=nueva-pre`.

1. **Ayudantes en `src/ui.ts`:** `etiquetaCotizacion(a: { quote_type; name; client_name })` (decisión C) y `fechaCorta(fechaIso: string)` («25 dic»).
2. **Alta «Nueva cotización»** (`src/views/assembly.ts:1015-1081`). Tarjetas de tipo con el mismo texto. Campos según la decisión B:

   | Tipo | Campo | Obligatorio | Ayuda |
   |---|---|---|---|
   | Personalizado | **Cliente** | sí | «Es lo único que se imprime bajo «Para:». Necesitas capturarlo para exportar.» |
   | Personalizado | **Atiende** | no (prellenado) | «Se imprime bajo «Atiende:». Viene de Ajustes y lo puedes cambiar por cotización.» |
   | Personalizado | **Referencia** | no | «Para encontrarla en la lista. Si la dejas vacía, la lista muestra el nombre del cliente.» |
   | Preensamble | **Nombre de la plantilla** | sí | «Las plantillas no llevan cliente: se lo pones al generar una cotización.» |
   | Preensamble | **Atiende** | no (prellenado) | igual |

   - «Atiende» se prellena con el valor de Ajustes: la vista lo lee al arrancar con `api.getQuoteSettings()` (en paralelo con la primera carga; si falla, vacío).
   - Botón: «Selecciona un tipo…», «Escribe el nombre del cliente…», «Escribe el nombre de la plantilla…», «Crear cotización» o «Crear plantilla».
   - Al crear: `api.createAssembly(referencia, tipo, cliente, atiende)` dentro de `try/catch`; el error se muestra como los de `mutate` (78-87); y una bandera evita el doble alta por Enter más clic.
3. **«Nueva desde aquí»** reemplaza a «Duplicar» / «Generar personalizado desde este preensamble» (1084-1096). Un solo rótulo para los dos tipos. Con errores a la vista.
4. **«Referencia»** reemplaza a «Renombrar» (1121-1136): título del diálogo «Referencia de la cotización»; en plantilla, rótulo «Nombre de la plantilla»; en personalizado, «Referencia (opcional; no se imprime)». Los errores del backend se muestran en el diálogo, no se pierden.
5. **Dónde aparecía el nombre:**
   - Banda de la cotización (`renderTypeBanner`, 726-754): título con `etiquetaCotizacion`; el origen dice «basada en: {based_on}» (hoy dice «basado en el preensamble» aunque el origen sea un personalizado); «vence el …» con `fechaCorta`; chip «Archivada» cuando corresponde.
   - Barra de pasos (`src/main.ts:162-166`): `etiquetaCotizacion`.
   - Ganancias (`src/views/profit.ts:223`): `Ganancias — ${etiquetaCotizacion(asm)}`.
6. **Asistente «Actualizar»:** la renovación de una plantilla se decide al pulsar «Actualizar ahora», no al abrir el asistente. Lo hace `plan-rendimiento-y-respuesta.md` (tarea 2). Si ese plan todavía no se ejecutó, hacerlo aquí: `caducada` (`openRefreshWizard`, línea 782) se calcula dentro de `run()` con una lista fresca (`api.listAssemblies()`).

**Verificación.** `npm run build` verde. En el navegador: las dos variantes del alta; una plantilla sin nombre no se crea y avisa; «Nueva desde aquí» desde una personalizada hereda cliente y atiende, y desde una plantilla no; la referencia vacía en una personalizada hace que la lista muestre el cliente; el doble clic no crea dos.
**Commit.** `feat: alta con cliente, atiende y referencia claros; nueva desde aqui y referencia por tipo`

---

### Tarea 7 — Cliente y Atiende en las hojas

**Qué.** La hoja imprime quien atiende de verdad, y los dos datos se capturan con rótulo en el paso Cotización. Referencia visual: `docs/propuestas/cotizaciones.html?vista=cotizacion`.

1. **`src/views/hoja.ts:29-30`:** `atiende` ya no es el nombre del ensamble; actualizar el comentario. **`src/views/quote.ts:146-154`:** `atiende: asm.attended_by`.
2. **Paso Cotización** (`src/views/quote.ts:181-197`): dos campos con rótulo, lado a lado:
   - **Cliente** — «se imprime como «Para:»». En una plantilla: «Cliente para esta hoja».
   - **Atiende** — «se imprime como «Atiende:»».
   - Cada uno se guarda al cambiar (`api.setAssemblyClient`, `api.setAssemblyAttendedBy`) solo si el valor cambió, y después `deps.onChanged?.()` y `load()` como hoy.
   - Decisión D: si la cotización es personalizada, no tiene cliente y su referencia no está vacía, una línea bajo los campos: «Nombre anterior: «{referencia}» · **Usarlo como cliente**». Al pulsarlo: cliente = referencia y referencia vacía.
3. **Ajustes** (`src/views/settings.ts:648-654` y `:828`): rótulo «Atiende por defecto (todas las cotizaciones)», texto de ayuda «Se copia a cada cotización al crearla; puedes cambiarlo en el paso Cotización.» y comentario actualizado.
4. **Venta individual:**
   - Paso Cotización (`src/views/direct_quote_view.ts:115-144`): rótulos «Cliente» y «Atiende» con las mismas ayudas; se guarda solo si cambió (hoy manda en cada `change`).
   - Alta (`src/views/direct_cart.ts:184-211`): campo «Atiende» prellenado con el valor de Ajustes; se envía a `api.createDirectQuote(cliente, atiende)`.

**Verificación.** `npm run build` verde. En el navegador: la hoja imprime «Para: cliente» y «Atiende: quien atiende»; una cotización vieja sin cliente ofrece «Usarlo como cliente» y al pulsarlo la lista muestra ese nombre.
**Commit.** `fix: la hoja imprime quien atiende y no el nombre de la cotizacion; cliente y atiende con rotulo`

---

### Tarea 8 — Eliminar con confirmación y avisos de estado

**Qué.** Ningún borrado ocurre sin confirmación; los errores se ven; y la interfaz avisa antes de las acciones que el backend va a rechazar.

1. **`src/ui.ts`:**
   - `modal()` (59-73): Escape cierra; al abrir, el foco va al primer campo o botón del diálogo.
   - Nueva `confirmar({ titulo, detalle?, aviso?, accion }): Promise<boolean>`: diálogo con `role="alertdialog"`, foco en «Cancelar», Escape o clic fuera responden `false`; botones «Cancelar» y la acción en `btn-danger`. Usa el mismo `closeModal()` para que no se apilen.
2. **Eliminar en ensambles** (`src/views/assembly.ts:1138-1143`) y en individuales (`src/views/direct_cart.ts:213-227`): `confirmar({ titulo: '¿Eliminar esta cotización?', detalle: '{folio} · {título} · creada el {fecha}', aviso: 'Se borra la cotización con sus componentes y ya no se puede recuperar. Si solo quieres quitarla de la lista, archívala: se puede restaurar.', accion: 'Eliminar cotización' })`; la llamada al backend dentro de `try/catch` con el error a la vista. En individuales, después de borrar: primero `loadQuotes()` y **después** `deps.onChanged?.()` (hoy va al revés y avisa con un id que ya no existe).
   - «Archivar todas (n)» pasa a usar `confirmar` con el número.
3. **Avisos de estado** (el backend es la autoridad; esto solo anticipa). El estado llega del resumen: en el paso Cotización, `load()` (`src/views/quote.ts:66-88`) lee también `api.listAssemblies()` y busca el de la cotización; en el individual, `api.listDirectQuotes()`.

   | Botón | Dónde | Deshabilitado con `title` cuando |
   |---|---|---|
   | Confirmar | `assembly.ts:1001-1013` | vencida o archivada |
   | En fabricación | `assembly.ts:1099-1106` | archivada |
   | # Asignar número | `src/views/quote.ts:203-219`, `direct_quote_view.ts:146-160` | vencida (solo ensambles) o archivada |
   | Exportar PDF / PNG | `src/views/quote.ts:237-242` | vencida (decisión K) o sin cliente; las archivadas sí se exportan |

   Texto para vencida: «Está vencida: genera una nueva desde aquí para venderla». Para archivada: «Está archivada: restáurala para usarla».

**Verificación.** `npm run build` verde. En el navegador: Eliminar pide confirmación y Cancelar no borra; una cotización con nota emitida da el aviso y sigue ahí; los botones se deshabilitan en vencidas y archivadas; Escape cierra los diálogos.
**Commit.** `fix: borrar pide confirmacion, los errores se ven y la interfaz avisa antes de accionar una cotizacion vencida o archivada`

---

### Tarea 9 — Cierre: README y esquema

1. Insignia de pruebas (`README.md:13`): 196 → 210.
2. Sección de cotizaciones: los tres campos (Cliente, Atiende, Referencia), los estados, archivar y restaurar, «Archivar todas las vencidas», qué no se puede hacer con una vencida o una archivada, y la confirmación al borrar.
3. `docs/esquema.mmd`: `assemblies.attended_by`, `assemblies.archived_at`, `direct_quotes.archived_at` y la versión 15. Aprovechar para corregir que dibuja `sale_notes.assembly_id` como llave foránea: no lo es.

**Verificación.** `cargo test` y `npm run build` en verde; los números del README coinciden.
**Commit.** `docs: cliente, atiende y referencia; cotizaciones vencidas, archivadas y borrado con confirmacion`

---

## 4. Smoke de escritorio (lo hace el usuario)

**Antes:** respaldar `presupuestos.db`. La app migra a v15 al arrancar (si todavía no habías abierto una compilación con el catálogo unificado, migrará también a v14).

1. La app abre con la primera cotización no archivada seleccionada. La lista tiene las pestañas Vigentes, Vencidas y Archivadas con conteo: deben ser 20, 26 y 0 con la base del 11 de diciembre.
2. **Nombres:** una personalizada muestra el cliente; las que no tienen cliente muestran el nombre que tenía. La barra de pasos y Ganancias muestran lo mismo que la lista.
3. Buscar «jose» encuentra «José»; buscar por referencia o por folio también.
4. Una personalizada sin cliente: en el paso Cotización aparece «Nombre anterior: «X» · Usarlo como cliente». Al pulsarlo, la hoja dice «Para: X» y la lista muestra X.
5. La hoja de una cotización dice «Atiende:» con quien atiende de verdad. Se puede cambiar desde el paso Cotización.
6. **Nueva cotización → Personalizado:** pide Cliente, Atiende (prellenado con lo de Ajustes) y Referencia. La hoja sale con esos datos. **→ Preensamble:** pide Nombre de la plantilla y Atiende; sin nombre no se crea.
7. «Referencia»: en una plantilla es obligatoria; en una personalizada se puede dejar vacía.
8. **Vencidas:** están separadas de las vigentes. Una vencida no se puede confirmar, asignar folio ni exportar: los botones están deshabilitados y dicen por qué.
9. «Nueva desde aquí» sobre una vencida: nace una cotización vigente con las mismas piezas, el mismo cliente y quien atiende; sin folio.
10. **Archivar** una cotización: desaparece de Vigentes, suma en Archivadas y deja de salir en los avisos de agotados. **Restaurar**: regresa con su folio y su confirmación.
11. Una archivada no se puede confirmar ni poner «En fabricación», pero sí se exporta y se edita.
12. **Archivar todas las vencidas**: pide confirmación con el número y solo toma personalizadas vencidas. Las plantillas vencidas siguen en su lugar.
13. **Eliminar** pide confirmación con folio y cliente. Cancelar no borra. Una cotización con nota de venta emitida da el aviso y sigue ahí.
14. En Ventas (carrito): la lista tiene Vigentes y Archivadas; archivar, restaurar y eliminar funcionan igual.
15. Una vencida marcada «En fabricación» deja de estar vencida y vuelve a poder confirmarse.
16. Ningún mensaje dice «ensamble» donde antes decía «cotización» en las pantallas nuevas.

---

## 5. Fuera de alcance

- **Borrar todas las archivadas de una vez** o vaciar la papelera. Cada eliminación pide confirmación.
- **Deshacer un borrado.** Para eso existe archivar.
- **Las ventas individuales con vigencia.** Siguen sin vencer.
- **Vigencias impresas por tipo** en la hoja: sigue «15 días» para todas.
- **Reescribir los mensajes anteriores** que dicen «ensamble».
- **El asistente «Actualizar»** más allá de decidir la renovación al pulsar. Su aviso de horario de CVA y la recarga del catálogo van en `plan-rendimiento-y-respuesta.md`, tarea 2 y 3.
- **Que una plantilla caducada se archive sola.**
