# Plan — Rendimiento y respuesta de la aplicación

> **Documento de ejecución para un agente de IA.** Cada tarea dice qué tocar, cómo probarla y cuándo pasar a la siguiente. Se ejecuta en orden. Al cerrar cada tarea: `cargo test` + `npm run build` en verde, commit y push.
>
> **Línea base:** commit `52ffb74` (rama `main`) · esquema SQLite v14 · 196 pruebas aprobadas y 1 ignorada en `cargo test` (confirmarlo en la primera corrida). Al terminar: **201 aprobadas**. Este plan suma 5 pruebas: si otro plan ya corrió, parte del conteo que marque `cargo test` (tras el plan de cotizaciones: 210 → 215).
> **Origen:** petición del usuario del 11 de diciembre de 2026 («plan para optimizar el rendimiento de la aplicación dado que en ciertos momentos se siente lenta, que no reacciona correctamente»). Diagnóstico en `docs/auditoria/auditoria-2026-12-11.md`, §7.
> **Esquema:** no hay migración.
>
> **Qué NO cambia:**
> - Ninguna regla de negocio: precios, comisiones, redondeo, vigencias, folios, existencias.
> - Lo que ven las pantallas: mismos datos, mismos textos, salvo donde la tarea indica un aviso o un paginador.
> - Los comandos existentes de `src/api.ts` y sus nombres.
>
> **Compatibilidad.** Rehace bastante `src/views/assembly.ts` y `src/main.ts`. **Se recomienda ejecutarlo primero** de los tres planes del 11 de diciembre; si va después de otro, ubica cada punto por el símbolo (nombre de función), no por el número de renglón.
>
> **Absorbe** el plan de Fase 1 (`plan-fase-1-cva-y-ux.md`), que quedó desfasado: sus tareas A1, A4, A5, A6, B8, B9 y C10 están aquí (auditoría, §8). No lanzar aquel.

---

## 0. Reglas de operación

1. **Grafo primero.** Ubicar cada módulo con `graphify query "..."` sobre `graphify-out/graph.json`. `grep` solo para verificaciones puntuales.
2. **Compilar una vez por tarea, al final.** `cd src-tauri && cargo test` y `npm run build`. Con rojo no se avanza.
3. **Un commit por tarea** y push inmediato. Mensajes estilo senior: `fix:` / `feat:` / `perf:` / `docs:` más una frase corta en minúsculas.
4. **Nada de red en las pruebas.** El feed de CVA y la IA se prueban con funciones puras y con el llamador inyectado que ya existe. No consultar los servicios reales desde `cargo test`.
5. **No tocar la base del usuario.** No abrir ni modificar `presupuestos.db`. Nunca `cargo test -- --ignored`.
6. **Las correcciones de interfaz no tienen prueba automática**: el paquete no trae marco de pruebas de TypeScript. Su compuerta es `tsc` (dentro de `npm run build`) y el humo en el navegador con el simulador. Dilo así en el mensaje de commit; no finjas cobertura que no existe.
7. **El simulador a la par.** Cada contrato que cambie se repite en `src/mock.ts` con un comentario `// Misma regla que…`.
8. **Argumentos de comandos en camelCase.** Tauri los lee así (`ArgumentCase::Camel`, búsqueda exacta). Los nuevos de este plan (`assembly_tick`, `get_component_row`, `perf_snapshot`) se llaman con una sola palabra en `src/api.ts`.
9. **Sin cambios de comportamiento no pedidos.** No renombrar comandos existentes. En `styles.css` solo lo de las tareas 6 y 8, con los tokens existentes.
10. **Detenerse y preguntar** solo si una corrección obliga a cambiar una regla de negocio. Las decisiones ya tomadas están en la sección 2.
11. **Smoke de escritorio lo hace el usuario** al final (sección 4). Antes respaldará su base.

```bash
cd src-tauri && cargo test      # 196 passed, 1 ignored hoy; debe llegar a 201 passed
cd .. && npm run build          # tsc + vite build
git rev-parse --short HEAD
```

---

## 1. Resumen de tareas

| # | Tarea | Tipo | Riesgo | Archivos principales |
|---|---|---|---|---|
| 1 | El carrito no se rompe con un agotado | Bug de interfaz | Bajo | `src/views/direct_cart.ts`, `src/types.ts`, `src/mock.ts` |
| 2 | Catálogo fresco tras «Actualizar» y estado al momento | Bug de interfaz | Bajo | `src/views/assembly.ts` |
| 3 | Descargas fuera del candado, tope de tiempo a la IA y mensajes ciertos | Arquitectura | Medio | `src-tauri/src/commands.rs`, `store.rs`, `cva_feed.rs`, `ai.rs`, `src/views/settings.ts`, `README.md` |
| 4 | Botones que no se repiten y exportación con aviso | Interfaz | Bajo | `src/ui.ts`, `hoja.ts`, y las vistas con botones asíncronos |
| 5 | Un clic, dos viajes; respuestas en orden; ± sin cantidad vieja | Backend + interfaz | Medio | `commands.rs`, `store.rs`, `lib.rs`, `src/api.ts`, `src/mock.ts`, `assembly.ts`, `direct_cart.ts` |
| 6 | Catálogo: 50 por página, pausa al teclear y un solo pintado | Interfaz | Medio | `src/views/catalog.ts`, `src/styles.css` |
| 7 | Lista ligera y recarga puntual | Backend + interfaz | Alto | `commands.rs`, `lib.rs`, `src/types.ts`, `api.ts`, `main.ts`, `mock.ts`, vistas |
| 8 | Errores visibles y panel «Rendimiento» | Interfaz + backend | Medio | `src/ui.ts`, `main.ts`, `src/perf.ts` (nuevo), `settings.ts`, `store.rs`, `commands.rs` |
| 9 | Cierre: README | Docs | — | `README.md` |

---

## 2. Decisiones ya tomadas (no re-abrir)

| # | Decisión | Valor |
|---|---|---|
| A | Existencia vendible en el carrito | Es `stock_individual_total`, que calcula Rust. El campo `stock` desaparece del tipo de la interfaz. |
| B | «Actualizar cotización» | Si el asistente importó la lista de arroba o actualizó SKUs de CVA, recarga la lista compartida al terminar. Si la cotización está vencida se decide **al pulsar «Actualizar ahora»**, no al abrir el asistente. |
| C | El candado | Ninguna consulta de red se hace con el candado puesto. Patrón: **preparar** (con candado) → **descargar** (sin candado) → **aplicar** (con candado). Si el catálogo cambió entre una y otra, gana lo descargado. |
| D | Topes de tiempo | CVA conserva 120 s por consulta. La IA gana un tope de **90 s por llamada** (hoy no tiene: puede colgar hasta reiniciar). |
| E | Mensajes de CVA | Solo el **catálogo completo** depende del horario (19:01 a 08:59). Por grupo y por SKU responde todo el día (comprobado el 1 de diciembre). Un resultado vacío en esas consultas ya no se atribuye al horario. |
| F | Botones | Mientras corre una acción, su botón queda deshabilitado. Exportar dice «Generando…». |
| G | Un clic en una cantidad | Una orden nueva, `assembly_tick`, devuelve en un solo viaje lo que hoy tarda cuatro: la cotización, su validación, su costo y la lista. Un clic pasa de 5 viajes a 2. |
| H | Respuestas cruzadas | Si dos lecturas se pisan, gana la última que se pidió (número de secuencia), no la última que llegó. |
| I | Catálogo | 50 renglones por página con paginador, pausa de 150 ms al teclear y el conteo arriba de la tabla. La búsqueda y los filtros siguen aplicando sobre todo el catálogo. |
| J | Lista ligera | `list_components` manda **un renglón por producto** con lo que leen las listas. El detalle completo se pide al abrir el formulario de producto (`get_component`). |
| K | Recarga puntual | Guardar o editar **un** producto actualiza solo ese renglón en la lista. Los importes, el cambio de T.C., los lotes de IA y el mantenimiento siguen recargando todo. |
| L | Qué trae el renglón | Identificador, tipo, subcategoría, SKU, descripción, marca, condición, origen, proveedor, precio, precio en pesos, promoción, existencias de ensamble y de venta, «solo CD», especificaciones **solo con valores**, correcciones manuales y las ofertas **solo cuando hay más de una**. |
| M | Errores | Un error que nadie atrapa se muestra en pantalla y no se pierde. |
| N | Panel «Rendimiento» | En Ajustes, pestaña plegada al final. Guarda las últimas 200 operaciones con su duración, de la app y de la interfaz. |

**Las que puedes cambiar sin afectar a las demás:** D (el tope de la IA), I (50 renglones), L (si una lista necesita un campo más) y N (el panel se puede omitir completo). Las demás son la forma más simple de corregir lo medido.

---

## 3. Tareas

### Tarea 1 — El carrito no se rompe con un agotado

**Qué.** `sellableStock` (`src/views/direct_cart.ts:116-120`) lee `c.stock`, que Rust ya no envía. Con existencia 0 la expresión lanza y los resultados de búsqueda o el carrito dejan de pintarse. El simulador sigue mandando `stock`, por eso en el navegador nunca se vio.

1. `sellableStock(c)` devuelve `c.stock_individual_total`. Comentario: la regla por sucursal vive en Rust.
2. `src/types.ts:174`: quitar `stock: Stock` del tipo de producto. Si `Stock` (`types.ts:42`) deja de usarse, quitarlo también. `tsc` marcará cualquier otro uso: corrígelo por el mismo camino.
3. `src/mock.ts`: lo que el simulador **devuelve a las vistas** ya no trae `stock` (hoy lo arma con `stock: { a_cen: … }` cerca de la línea 1016). Su modelo interno de la semilla puede conservarlo (`mock.ts:45`, `545-551`, `840`, `1053`, `1068`), siempre que lo que devuelva coincida con Rust.
4. `direct_cart.ts:216-227`: después de borrar, primero `await loadQuotes()` y **después** `deps.onChanged?.()`. Hoy va al revés: avisa al resto de la app con un identificador que ya no existe y la promesa se rechaza sin que nadie la atienda.

**Verificación.** `npm run build` verde. En el navegador: busca en el Carrito un término que coincida con un producto sin existencia (pon uno en 0 desde el simulador): los resultados se pintan y dicen «vendible: 0». `cargo test` sigue igual.
**Commit.** `fix: el carrito ya no se rompe con un producto agotado entre los resultados`

---

### Tarea 2 — Catálogo fresco tras «Actualizar» y estado al momento

**Qué.** El asistente «Actualizar cotización» (`src/views/assembly.ts:759` en adelante) cambia precios y existencias en la base, pero solo recarga la cotización (línea 860): la lista compartida queda vieja en todos los apartados.

1. **Recarga:** una bandera `cambioCatalogo` se enciende si se importó la lista de arroba o si la actualización de CVA trajo artículos. Antes de `loadAssemblies(id)`: si está encendida, `statusLine.textContent = 'Recargando el catálogo…'` y `await deps.refreshComponents()`. Los renglones de la vista leen esa lista (`byId`, `assembly.ts:38-42` y `1192`).
2. **Estado al momento:** `caducada` (línea 782) se decide hoy con la lista que había al abrir el asistente. Pasarlo dentro de `run()`: `const lista = await api.listAssemblies();` y de ahí el estado. (Si el plan de cotizaciones ya se ejecutó, la llamada es `api.listAssemblies(true)`.)

**Verificación.** `npm run build` verde. En el navegador: «Actualizar» una cotización y comprobar que el precio del renglón y la existencia del selector de componentes cambian a los nuevos sin salir del apartado.
**Commit.** `fix: actualizar cotizacion recarga el catalogo y decide la renovacion al pulsar`

---

### Tarea 3 — Descargas fuera del candado, tope de tiempo a la IA y mensajes ciertos

**Qué.** Toda la app pasa por un único candado (`src-tauri/src/store.rs:1753`) y hoy se sostiene durante cada descarga. Mientras corren, cada otra orden espera: esa es la principal causa de los momentos de «se siente lenta». Decisión C: preparar → descargar → aplicar.

**A. IA** (`src-tauri/src/store.rs:693-748`, `src-tauri/src/ai.rs:35`):

- `ai.rs:35`: agregar `.timeout(std::time::Duration::from_secs(90))` al `ureq::post(...)`.
- Partir `ai_normalize_titles_with` en dos pasos: `ai_candidates(&self, limit) -> Result<(String, Vec<(String, String)>), String>` (llave y pendientes) y `ai_apply(&mut self, titulos) -> Result<(usize, usize), String>` (lo de 713-747). Conservar `ai_normalize_titles_with` como la composición de ambos con el llamador inyectado: las pruebas la usan.
- Comando `ai_normalize_titles` (`commands.rs:655-663`): candado para los candidatos; **sin candado** para `crate::ai::normalize_titles_batch`; candado para aplicar.

**B. Importación de CVA** (`store.rs:423-515`, `commands.rs:277-292`):

- `cva_import_plan(&self, grupos, marca) -> Result<CvaImportPlan, String>`: la configuración y los filtros de grupo (423-442).
- En `src-tauri/src/cva_feed.rs`, función libre `download_cva(plan: &CvaImportPlan) -> Result<CvaImportDownload, String>`: el bucle de descarga (446-465) y `resolve_repeated`.
- `apply_cva_download(&mut self, plan, download) -> Result<CvaImportResult, String>`: lo de 466-515.
- El comando: candado para el plan; descarga **sin candado**; candado para aplicar.

**C. Actualización por SKU** (`store.rs:886` en adelante, `commands.rs:985-993`): mismo patrón. `refresh_plan(&self, id, marca)` (configuración y `assembly_cva_skus`), `download_refresh(plan)` (el bucle de 909 en adelante) y `apply_refresh(&mut self, id, download)`. Si alguna prueba llama a los métodos viejos, déjalos como composición de los tres.

**D. Excel antes del candado:** `import_catalog_xlsx` (`commands.rs:605-620`) toma el candado y después lee y parsea el archivo. Parsear primero, y tomar el candado solo para aplicar.

**E. Guardar exportación sin candado:** `save_export` (`commands.rs:551-563`) no necesita el estado: solo escribe el archivo (`store.rs:1304-1310`). Quitar el candado.

**F. Mensajes ciertos** (decisión E):

- `fetch_items` (`cva_feed.rs:243-268`): el error «CVA devolvió 0 artículos y son las HH:MM — fuera del horario…» solo cuando la consulta es del **catálogo completo** (`grupo`, `clave` y `codigo` en `None`). En una consulta por grupo o por SKU, un vacío se devuelve como lista vacía: quien llama ya lo cuenta como «no encontrado».
- Decir lo mismo en todos lados: `cva_feed.rs:5-7`, el comentario de `src/views/settings.ts:313`, el aviso de la línea 387 («Consultando el feed de CVA…», sin la frase del horario), la ayuda de la línea 460 («El catálogo completo solo responde de 19:01 a 08:59; por grupo o por SKU responde todo el día.») y `README.md:98-99`.

**Prueba nueva** (en `mod tests` de `store.rs`): `cva_import_plan_lleva_lo_que_la_descarga_necesita` — sin red: con configuración y una cotización con un SKU de CVA, el plan trae el número de cliente y los SKUs con su clave; sin configurar da el aviso. Las pruebas de importación que ya existen deben seguir pasando sin cambios.

**Verificación.** `cargo test`: 197 passed, 1 ignored (o 211 si el plan de cotizaciones ya corrió). `npm run build` verde.
**Commit.** `perf: las descargas de cva y de la ia no retienen el candado; la ia tiene tope de tiempo`

---

### Tarea 4 — Botones que no se repiten y exportación con aviso

**Qué.** Un doble clic crea dos cotizaciones, quema dos folios o paga dos tandas de la IA. Y exportar congela la ventana sin avisar.

1. **`src/ui.ts`:** ayudante nuevo

   ```ts
   /** Corre una acción asíncrona con el botón deshabilitado: evita el doble
    *  clic. Conserva el ícono; solo cambia el último texto. El error lo
    *  maneja quien llama. */
   export async function runBusy(btn: HTMLButtonElement, accion: () => Promise<void>, texto = 'Un momento…'): Promise<void>
   ```

   Deshabilita, pone el texto, corre la acción y en `finally` restituye todo. **No traga errores**: el `try/catch` se queda dentro de la función que se le pasa.
2. **Usarlo** en: «Nueva cotización» (`src/views/assembly.ts:1061-1074`: Enter más clic), «Duplicar» (`:1092-1096`), «Nueva cotización» del carrito (`src/views/direct_cart.ts:198-206`), «# Asignar número» (`src/views/quote.ts:203-219`, `src/views/direct_quote_view.ts:146-160` y su equivalente en `sale.ts` y `direct_note.ts`), «Guardar» del formulario de producto (`product_form.ts`), el lote de IA (`settings.ts:966-982`) y los botones de importar XLSX y JSON de `settings.ts`.
3. **Exportar** (`src/views/quote.ts:237-242`, `direct_quote_view.ts:179-184`, y las notas en `sale.ts` y `direct_note.ts`): `runBusy(btn, () => exportar('pdf'), 'Generando…')`. En `captureSheet` (`src/views/hoja.ts:276-279`), ceder un instante antes de la captura (`await new Promise((r) => setTimeout(r, 30))`) para que el «Generando…» alcance a pintarse: `html2canvas` es síncrono y congela lo que haya.

**Verificación.** `npm run build` verde. En el navegador: doble clic rápido en «Nueva cotización» y en «# Asignar número» crea uno solo; durante una exportación el botón dice «Generando…» y vuelve.
**Commit.** `fix: los botones no se repiten con doble clic y exportar avisa mientras trabaja`

---

### Tarea 5 — Un clic, dos viajes; respuestas en orden; ± sin cantidad vieja

**Qué.** Cada clic en una cantidad dispara cinco viajes (`src/views/assembly.ts:78-113`), sin estado de ocupado y con el botón de ± leyendo una cantidad capturada antes del clic.

**Backend:**

```rust
// src-tauri/src/store.rs
#[derive(Debug, Clone, Serialize)]
pub struct AssemblyTick {
    pub assembly: Assembly,
    pub report: assembly::ValidationReport,
    pub cost: crate::domain::cost::CostBreakdown,
    pub summaries: Vec<AssemblySummary>,
}

pub fn tick(&self, id: Uuid) -> Result<AssemblyTick, String>;   // no existe → "Ensamble no encontrado"
```

- `summarize` (`commands.rs:359-381`) se muda a `store.rs` como `pub fn summarize(asm, state) -> AssemblySummary`; `commands.rs` la reutiliza.
- Comando nuevo `assembly_tick(assembly_id: String) -> CmdResult<AssemblyTick>`; registrarlo en `src-tauri/src/lib.rs`. Si el plan de cotizaciones ya corrió, `summaries` incluye las archivadas (equivalente a `include_archived == Some(true)`).

**Frontend:**

1. `src/api.ts`: `assemblyTick(assemblyId)`; `src/mock.ts`: el comando.
2. `select(id)` (`assembly.ts:68-76`) y el cierre de `mutate` (`:93-112`): un solo viaje a `assemblyTick` en lugar de `Promise.all([listAssemblies, getAssembly, validateAssembly, assemblyCost])`. `loadAssemblies` (`:51-66`) conserva su lista.
3. **Número de secuencia** (decisión H) en `loadAssemblies`, `select` y `mutate`: `const n = ++secuencia;` al empezar; si al volver `n !== secuencia`, el resultado se descarta. Lo mismo en `src/views/direct_cart.ts` (`select` y `mutate`, `:50-114`).
4. **Botones de ±** (`assembly.ts:518-523`, `direct_cart.ts:364-371`): la siguiente cantidad se calcula con lo que hay en `current` **al hacer clic**, no con la del renglón capturado.

**Prueba nueva** (en `mod tests` de `store.rs`): `assembly_tick_reune_la_cotizacion_su_validacion_su_costo_y_la_lista` — con una cotización con piezas: `assembly.id` coincide, `report` es el de `validate`, el total de `cost` es el de `compute_cost` y `summaries` la contiene.

**Verificación.** `cargo test`: 198 passed, 1 ignored. `npm run build` verde. En el navegador: en la pestaña de red del navegador (o con un `console.debug` temporal en `call`) un clic en + hace dos viajes, no cinco; dos clics rápidos en + suman dos; cambiar de cotización durante un clic no la regresa a la anterior.
**Commit.** `perf: un clic en una cotizacion cuesta dos viajes y las respuestas llegan en orden`

---

### Tarea 6 — Catálogo: 50 por página, pausa al teclear y un solo pintado

**Qué.** `src/views/catalog.ts` reconstruye hasta 400 renglones con chips e íconos por cada tecla (`:122-175`, `:182-189`), sin pausa, y pinta la tabla dos veces al abrir (`:255-263`). Decisión I.

1. **Página:** `state.page`, 50 renglones por página. La tabla pinta `rows.slice(page * 50, page * 50 + 50)`.
2. **Conteo y paginador arriba** de la tabla: «Mostrando 1–50 de 9,493» y «‹ Anterior · Página 1 de 190 · Siguiente ›». El aviso de hoy va al final de la tabla: se queda también abajo.
3. **Pausa:** el `input` de búsqueda espera 150 ms después de la última tecla; al cambiar búsqueda o filtro, la página vuelve a 1. Retirar el `onchange` duplicado (`:186-189`).
4. **Índice de búsqueda:** hoy cada tecla pasa por tres `toUpperCase()` por producto (`:83-107`). Calcular la clave una sola vez por producto y reutilizarla mientras el objeto sea el mismo: `WeakMap<ComponentDto, string>` (los productos reemplazados por la recarga puntual de la tarea 7 son objetos nuevos y se recalculan solos).
5. **Un solo pintado al abrir:** pintar filtros y tabla vacía una vez, y la tabla cuando llegue la taxonomía.

`src/styles.css`: el paginador con los tokens existentes.

**Verificación.** `npm run build` verde. En el navegador: teclear de golpe en el buscador no bloquea; el paginador avanza y retrocede; el conteo coincide con los filtros.
**Commit.** `perf: catalogo con 50 renglones por pagina, pausa al teclear y un solo pintado`

---

### Tarea 7 — Lista ligera y recarga puntual

**Qué.** La lista de productos pesa ≈16.4 MB con la base del usuario y se reenvía completa al guardar un producto. Un 93 % son llaves, nulos y datos repetidos. Es la tarea de más riesgo del plan: cambia el tipo que usan todas las vistas. `tsc` es la guía.

**Backend** (`src-tauri/src/commands.rs`, junto a `ComponentDto` en `:30-34`):

```rust
#[derive(Debug, Clone, Serialize)]
pub struct OfferRow {
    pub supplier: String,
    pub price: Money,
    pub stock_ensamble: u32,
    pub stock_individual: u32,
    pub cd_only: bool,
    pub stock_label: Option<String>,
}

/// Un renglón de la lista compartida: lo que leen las listas, nada más.
#[derive(Debug, Clone, Serialize)]
pub struct ComponentRow {
    pub id: Uuid,
    pub kind: ComponentKind,
    pub subcategory: Subcategory,
    pub sku: String,
    pub description: String,
    pub brand: String,
    pub condition: Condition,
    pub source: ComponentSource,
    pub supplier: String,
    pub price: Money,
    pub on_promotion: bool,
    pub stock_ensamble_total: u32,
    pub stock_individual_total: u32,
    pub cd_only_best: bool,
    /// Solo los valores presentes (sin nulos).
    pub specs: BTreeMap<String, serde_json::Value>,
    pub overrides: Overrides,
    /// Solo cuando hay más de una oferta; con una, la vista la deduce de los totales.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub offers: Vec<OfferRow>,
    pub price_mxp: Money,
}

pub fn row(c: &Component, rate: &ExchangeRate) -> ComponentRow;
```

- `specs` se arma con `serde_json::to_value` de las especificaciones y quitando las entradas nulas. **No** se toca `Specs` (`domain/component.rs:132`): cambiar su serialización afectaría al catálogo JSON.
- No viajan: código de barras, departamento, `offer_stocks`, `list_kind`, `list_specs`, y por oferta los campos de corrección (`price_overridden`, `stock_overridden`, `list_price`, `list_stock`, `supplier_key`). Esos los sirve `get_component` (`commands.rs:160`), que queda como el detalle completo.
- `list_components` (`commands.rs:139-157`) devuelve `Vec<ComponentRow>` sin clonar el catálogo.
- Comando nuevo `get_component_row(id: String) -> CmdResult<ComponentRow>`; registrarlo en `lib.rs`.

**Frontend:**

1. `src/types.ts`: el tipo de la lista **conserva el nombre** `ComponentDto` y pasa a ser el renglón (`offers: OfferRow[]`, `specs` solo con valores). El detalle completo se llama `ComponentDetail` y es lo que devuelve `getComponent`.
2. **Regla para los campos que falten:** si una vista de lista lee un campo que no viene en el renglón, `tsc` lo marca. Se corrige pidiendo el detalle en ese punto (`getComponent`), o agregando el campo al renglón **solo si de verdad lo lee una lista**. No se vuelve a mandar todo.
3. **Formulario de producto** (`src/views/product_form.ts:197`, `openProductForm` es asíncrono): al editar, el catálogo pide primero `api.getComponent(c.id)` y abre el formulario con el detalle (`src/views/catalog.ts:113-118`, botón con `runBusy`).
4. **Recarga puntual** (decisión K): en `src/main.ts`, junto a `refreshComponents` (`:282-293`), `patchComponent(id)`: pide `getComponentRow`, busca el índice y sustituye el objeto en el mismo arreglo. Lo usan `catalog.ts` (`afterSaved`, `:108-112`) y `assembly.ts:465` (dependencia nueva `refreshComponent(id)` junto a `refreshComponents`). `refreshComponents` sigue igual para importes, T.C., IA y mantenimiento.
5. `src/mock.ts`: `listComponents` devuelve renglones; `get_component`, el detalle; `get_component_row`, un renglón.

**Pruebas nuevas** (en `mod tests` de `commands.rs`):

| Nombre | Qué prueba |
|---|---|
| `component_row_drops_what_no_list_reads` | El JSON de un renglón con una sola oferta no contiene `barcode`, `offer_stocks`, `list_specs`, `list_kind` ni `offers`; contiene `stock_ensamble_total` y solo las especificaciones con valor |
| `list_components_payload_stays_small` | Mil productos sintéticos (SKU de 12 caracteres, marca de 8, descripción de 80, una oferta, tres especificaciones): el JSON de los renglones mide **650 bytes por producto o menos**. Si la primera medición sale por encima, detenerse y reportar; no aflojar el límite en silencia |

**Verificación.** `cargo test`: 200 passed, 1 ignored. `npm run build` verde. En el navegador: Catálogo, selector de componentes, Carrito, hoja y notas se pintan igual que antes; editar un producto lo actualiza en todas las listas sin recargar el catálogo entero. Si existe en esta máquina, correr el auditor de argumentos: `python3 -I "data/raw/cva-feed-2026-12-05/clasificador-v2/auditar_argumentos.py" "<raíz del repo>"` → 0 discrepancias.
**Commit.** `perf: la lista de productos manda renglones ligeros y guardar uno solo actualiza ese renglon`

---

### Tarea 8 — Errores visibles y panel «Rendimiento»

**Qué.** Dos cosas: que un fallo no desaparezca, y poder ver en la máquina del usuario qué tarda (el que ejecuta este plan solo trabaja con el simulador y no debe abrir la base del usuario).

**A. Errores visibles** (decisión M):

1. `src/ui.ts`: `aviso(texto, tipo: 'error' | 'ok')`: aviso flotante abajo a la derecha, 6 segundos, uno a la vez.
2. `src/main.ts` (arranque, `:308-318`): `window.addEventListener('unhandledrejection', …)` → `aviso(...)`. `assembly.ts:97-99` hoy traga el fallo de validación y costo con `.catch(() => null)`: que además avise «No se pudo validar la cotización: …».

**B. Registro de tiempos en Rust:**

```rust
// src-tauri/src/store.rs
#[derive(Debug, Clone, Serialize)]
pub struct PerfEntry { pub op: String, pub ms: u64, pub at: DateTime<Utc> }

/// Las últimas 200 operaciones lentas de la app.
pub struct PerfLog(std::cell::RefCell<std::collections::VecDeque<PerfEntry>>);
impl PerfLog {
    pub fn record(&self, op: &str, desde: std::time::Instant);
    pub fn snapshot(&self) -> Vec<PerfEntry>;
}
```

- `AppState` lleva `perf: PerfLog`. Se registra en: la carga inicial del catálogo, `reload_catalog` (`store.rs:1652-1664`), el cierre de `apply_import`, la aplicación de la IA, y en `list_components` (milisegundos y bytes de la respuesta: medir serializando una vez aparte).
- Comando `perf_snapshot() -> CmdResult<Vec<PerfEntry>>`; registrarlo en `lib.rs`.

**C. Frente:** `src/perf.ts` (nuevo): cada llamada de `call()` (`src/api.ts:33-37`) mide su duración y la guarda en un anillo de 200. `src/mock.ts` responde `perf_snapshot` con tres ejemplos.

**D. Pestaña «Rendimiento»** en Ajustes, la última (`src/views/settings.ts`, `SECTIONS` y `render`, `:110-125`), plegada:

- «Productos: N», «Lista de productos: X MB · Y ms» y «Última recarga del catálogo: Z ms».
- Tabla de las últimas 30 operaciones de 20 ms o más, con una columna de origen («app» / «interfaz»).
- Nota: «Se reinicia al cerrar la app. Si algo se siente lento, copia esta tabla y mándala.» Botón «Copiar».

**Prueba nueva** (en `mod tests` de `store.rs`): `perf_log_keeps_the_latest_entries` — tras 250 registros quedan las últimas 200, en orden.

**Verificación.** `cargo test`: 201 passed, 1 ignored (o 215). `npm run build` verde. En el navegador: provocar un rechazo no atendido y ver el aviso; la pestaña Rendimiento pinta la tabla del simulador.
**Commit.** `feat: los errores no atendidos se ven y ajustes trae un panel de rendimiento`

---

### Tarea 9 — Cierre: README

1. Insignia de pruebas (`README.md:13`): el número final (201, o 215 si el plan de cotizaciones ya corrió).
2. Sección nueva «Rendimiento»: por qué la lista de productos es ligera, qué acciones recargan el catálogo completo, el panel de Ajustes y el tope de tiempo de la IA.
3. Donde diga que el servicio de CVA «solo responde de 19:01 a 08:59», dejar claro que es el **catálogo completo** (si la tarea 3 no lo alcanzó a corregir).
4. Recuerda al usuario que la app instalada se recompila al final de los planes.

**Verificación.** `cargo test` y `npm run build` en verde; los números del README coinciden.
**Commit.** `docs: rendimiento de la aplicacion, lista ligera y panel de diagnostico`

---

## 4. Smoke de escritorio (lo hace el usuario)

**Antes:** respaldar `presupuestos.db` y **recompilar e instalar la app**: la instalada es del 4 de diciembre y no trae nada de esto. Después, Ajustes → Rendimiento:

| Qué mirar | Hoy (estimado o calculado) | Objetivo |
|---|---|---|
| Lista de productos: tamaño | ≈16.4 MB | Menos de 6 MB |
| Lista de productos: carga al abrir | sin medir | Anota el número |
| Guardar un producto | reenviaba la lista completa | Solo ese renglón (no aparece una recarga de la lista) |
| Catálogo: teclear de golpe | hasta 400 renglones por tecla | 50 por página, con pausa |
| Un clic en una cantidad | 5 viajes | 2 viajes: se nota al cambiar piezas seguido |
| Descarga de CVA o lote de IA | la app esperaba | Se puede cambiar de apartado mientras corre |
| Carrito con un agotado en los resultados | no pintaba | Pinta, con «vendible: 0» |
| Exportar | congelaba sin avisar | «Generando…» y vuelve |
| Doble clic en «Nueva cotización», «# Asignar número», lote de IA | dos veces | Una vez |

Además:

1. «Actualizar cotización» con un cambio de precio: el renglón y el selector de componentes lo reflejan sin salir del apartado.
2. Un doble clic rápido en + suma dos; + y − seguidos no borran la partida.
3. Agregar dos productos seguidos al carrito sin perder el texto del buscador es **una mejora pendiente** (§5): no debe empeorar.
4. Cambiar de cotización mientras corre un clic no regresa a la anterior.
5. Ajustes → CVA: los mensajes ya no culpan al horario en una consulta por grupo o por SKU.
6. Un error de base (p. ej. sin permisos en la carpeta) aparece como aviso en lugar de perderse.
7. Catálogo, selector de componentes, Carrito, hoja y notas se ven igual que antes de la tarea 7.

---

## 5. Fuera de alcance (segunda vuelta)

Para juzgarlos con los números del panel, no a ciegas:

- **Que Rust también recargue un solo producto** al editarlo (hoy `reload_catalog` vuelve a leer todo el catálogo: estimado de 50 a 150 ms).
- **Importación más rápida:** mapas en memoria para las consultas por SKU y el Excel copiado tres veces (`store.rs:616-629`).
- **Halos de fondo** con `blur(120px)` a pantalla completa y barras con `backdrop-filter` (`styles.css:146-180`, `:300-316`): reemplazarlos por gradientes ya difuminados.
- **El carrito reconstruye la vista entera** al agregar un producto y pierde el foco del buscador (`direct_cart.ts:260-310`, `:492`).
- **Cambiar `.expect` por errores** en las escrituras de cotizaciones, y `panic = "abort"` (`src-tauri/Cargo.toml:44`).
- **Mover el trabajo de base a un hilo aparte** (`spawn_blocking`) y **dejar de copiar la exportación en base64**.
- **Conservar las vistas al cambiar de pestaña** (hoy se reconstruyen).
- Limpieza sin código: en `src-tauri/target/release/bundle/macos/` quedan siete `*.rw.*.dmg` temporales de unos 240 MB; se pueden borrar a mano.
