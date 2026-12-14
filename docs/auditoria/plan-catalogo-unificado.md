# Plan — Catálogo unificado: taxonomía, SKU y existencia de CVA

> **Documento de ejecución para un agente de IA.** Cada tarea dice qué tocar, qué pruebas agregar y cuándo pasar a la siguiente. Se ejecuta en orden. Al cerrar cada tarea: `cargo test` + `npm run build` en verde, commit y push.
>
> **Línea base:** commit `f52e3d6` (rama `main`) · esquema SQLite v13 → **v14** (una migración) · 126 pruebas en `cargo test` (confirmarlo en la primera corrida). Las ubicaciones `archivo:línea` están tomadas en ese commit; sin ruta, son `src-tauri/src/`.
> **Requisitos:** `docs/auditoria/req-catalogo-unificado.md` (con el anexo de taxonomía, las 322 reglas y la tabla de departamentos). Léalo completo antes de empezar.
> **Origen (5 al 9 de diciembre de 2026):** se descargó el feed XML completo de CVA (8,526 artículos) y se analizó junto con la base del usuario (solo lectura). Salieron tres defectos permanentes: piezas de equipo en «otro» por un clasificador frágil, SKU con coma que duplican productos, y dos reglas de existencia de CVA que se contradicen. El usuario tomó todas las decisiones de negocio.
> **Reemplaza a** `docs/auditoria/plan-clasificacion-catalogo.md`: **no ejecutar ese plan**. Cubre además la tarea A2 de `plan-fase-1-cva-y-ux.md` (SKU con coma al «Actualizar»). Si Fase 1 ya se ejecutó, la línea base se mueve y la tarea 1 de este plan se reduce a lo que falte.
> **No cambia:** tipos de ensamble, slots, validación de compatibilidad, cálculo de cotizaciones, listas de arroba, carrito de venta individual.

---

## 0. Reglas de operación

1. **Grafo primero** si `graphify` está disponible (`graphify query` sobre `graphify-out/`). Las ubicaciones de este plan están verificadas en la línea base: leer el archivo citado es la comprobación. `grep`, solo para búsquedas puntuales.
2. **Leer antes de escribir.** Abrir cada ubicación citada antes de editarla. Si una línea se movió, localizar el símbolo y seguir.
3. **Compilar una vez por tarea, al final.** `cd src-tauri && cargo test` y `npm run build`. Con rojo no se avanza.
4. **Un commit por tarea** y push inmediato. Mensajes estilo senior: `fix:` / `feat:` / `docs:` más una frase corta en minúsculas.
5. **Sin cambios de comportamiento no pedidos.** No renombrar comandos ni campos existentes. Sin dependencias nuevas. No tocar `styles.css` (se reutilizan `card`, `card-fold`, `form-row`, `form-actions`, `muted`, `small`).
6. **Prueba obligatoria por comportamiento nuevo**, con el nombre que indica cada tarea. **Descripciones sintéticas**: nada de datos de proveedores en fixtures.
7. **No tocar la base del usuario.** No abrir ni modificar `presupuestos.db`. Las herramientas de la tarea 9 las ejecuta el usuario desde la app.
8. **Nunca ejecutar `cargo test -- --ignored`.** La prueba ignorada `import_cva_real` (`store.rs:2192`) abre la base real y borra renglones. `cargo test` a secas no la toca.
9. **Sin red en las pruebas.** Los scripts del paquete se ejecutan con `python3 -I <script>` desde su propia carpeta, nunca desde la carpeta del XML. Nada de `data/raw/` se commitea.
10. **Los archivos generados se copian, no se teclean.** Una vez copiados a `src/`, esos archivos son la fuente de verdad.
11. **Las reglas de negocio ya están decididas** (sección 2.1). Detenerse y preguntar solo si algo de ahí no se puede cumplir.
12. **Smoke de escritorio lo hace el usuario** al final (sección 4).

```bash
cd src-tauri && cargo test      # 126 passed en f52e3d6; siempre 0 failed
cd .. && npm run build          # tsc + vite build
python3 -I data/raw/cva-feed-2026-12-05/clasificador-v2/auditar_argumentos.py .    # discrepancias: 0 (desde la tarea 1)
cd src-tauri && CLASIFICADOR_CRUZ_DIR=../data/raw/cva-feed-2026-12-05/clasificador-v2/cruz cargo test cross_check   # desde la tarea 6
cd .. && git rev-parse --short HEAD
```

**Trampas conocidas del proyecto:**

- Los argumentos de comandos Tauri van en **camelCase** desde JS (`dryRun`). Una clave en snake_case llega vacía sin error. El auditor del paquete las detecta.
- `ComponentKind` **no** implementa `Ord`: para ordenar por tipo se usa `format!("{:?}", kind)`.
- tsc marca como error los imports que queden sin uso.
- `el()` exige objeto de atributos (`{}`), no `null`; acepta hijos `null`.
- Recortar texto por bytes puede partir un acento: usar `chars()`.
- Las pruebas de `store.rs` recargan con `AppState::load(Some(SEED), dir.clone())` (la semilla solo aplica si la base está vacía).
- `cargo test` también compila lo que haya en `src-tauri/examples/`: no crear esa carpeta.
- `classification_rules.rs` tiene líneas de más de 200 caracteres y castings `as &[&str]`: no reformatearlo ni «simplificarlo» (sin el casting no compila).
- Python con `-I` no añade la carpeta del script a `sys.path`: los scripts del paquete la añaden ellos mismos.

**Paquete del prototipo** en `data/raw/cva-feed-2026-12-05/` (excluida de git por `.git/info/exclude`):

| Ruta | Qué es | Se usa en |
|---|---|---|
| `clasificador-v2/generado/taxonomy.rs` | Rust de la taxonomía (16 categorías, 123 subcategorías) | Tarea 2 |
| `clasificador-v2/generado/taxonomy.ts` | La misma taxonomía como literal de TypeScript, para el mock | Tarea 2 |
| `clasificador-v2/generado/classification_rules.rs` | Tabla de 322 reglas y ámbitos por departamento | Tarea 6 |
| `clasificador-v2/cruz/clasificacion.tsv` | Verificación cruzada: 8,526 filas con el resultado del prototipo. **Trae descripciones reales: nunca se commitea** | Tarea 6 |
| `clasificador-v2/auditar_argumentos.py` | Compara las claves de `src/api.ts` con los parámetros de los comandos | Tarea 1 |
| `clasificador-v2/*.py` (demás) | Prototipo y sus verificaciones. `generar_rust.py` y `exportar_cruz.py` regeneran lo de arriba | Solo consulta |
| `feed.sqlite` | El feed en SQLite, solo lectura | Solo consulta |

---

## 1. Resumen de tareas

| # | Tarea | Tipo | Riesgo | Archivos principales | Pruebas |
|---|---|---|---|---|---|
| 1 | Argumentos camelCase y recarga tras alta PCH | Bug | Bajo | `src/api.ts`, `src/mock.ts`, `store.rs` | 127 |
| 2 | Taxonomía (16 y 123) y comando `catalog_taxonomy` | Base | Bajo | `domain/taxonomy.rs`, `domain/component.rs`, `commands.rs`, `lib.rs`, `src/types.ts`, `src/api.ts`, `src/mock.ts` | 132 |
| 3 | Migración v14: subcategoría y clave del proveedor | Base | Medio | `db.rs`, `domain/component.rs`, `README.md` | 136 |
| 4 | Identidad del SKU y publicaciones repetidas | Feature | Medio | `suppliers.rs`, `cva_feed.rs`, `store.rs` | 143 |
| 5 | Existencia unificada de CVA | Feature | Medio | `cva_feed.rs`, `db.rs`, `domain/component.rs` | 147 |
| 6 | Clasificador: motor, tablas y verificación cruzada | Feature | Alto | `domain/classification.rs`, `domain/classification_rules.rs` | 156 |
| 7 | Especificaciones por subcategoría y por texto | Feature | Medio | `suppliers.rs` | 164 |
| 8 | Cableado de listas y precedencia de CVA | Feature | Alto | `suppliers.rs`, `cva_feed.rs`, `store.rs`, `db.rs`, `catalog/mod.rs` | 171 |
| 9 | Mantenimiento: fusionar SKU y reclasificar | Feature | Alto | `db.rs`, `store.rs`, `commands.rs`, `lib.rs` | 178 |
| 10 | Captura manual: sugerencia y subcategoría protegida | Feature | Bajo | `commands.rs`, `catalog/mod.rs`, `db.rs`, `store.rs`, `src/types.ts`, `src/api.ts` | 182 |
| 11 | Interfaz: catálogo, selectores, formulario y Ajustes | Feature | Medio | `src/views/catalog.ts`, `src/views/assembly.ts`, `src/views/product_form.ts`, `src/views/settings.ts`, `src/mock.ts` | 182 |
| 12 | Documentación | Docs | — | `README.md` | 182 |

**Orden:** 1 → 12, sin saltos. La 1 va primero porque sin ella el humo en navegador y escritorio discrepan. La 6 necesita la 2. La 8 necesita de la 4 a la 7. La 9 usa el clasificador de la 6. La 11 monta sobre la 10.

Las cifras de pruebas son el objetivo aproximado; lo que importa es **0 failed** y que existan las pruebas nombradas en cada tarea.

---

## 2. Decisiones ya tomadas (no re-abrir)

### 2.1 Del usuario

Están en `req-catalogo-unificado.md`, sección 3, con la letra literal. En corto:

1. **SKU** = lo que va antes de la primera coma del «Codigo de Fabricante» de CVA. Lo demás es UPC o información poco relevante.
2. **Repetidos:** misma descripción = un producto con la publicación más barata que tenga existencia. Descripción distinta = productos distintos y **el SKU lleva la clave de CVA entre corchetes**. Sin código («N/A») no se importa.
3. **Existencia de CVA:** ensamble = `disponible` + CD México + Retail CDMX. Venta individual = todas las sucursales.
4. **Precedencia:** si un SKU está en arroba y en CVA, manda CVA; si solo está en arroba, manda arroba. Una corrección manual nunca se pisa.
5. **PCH:** SKU y descripción copiados de su página. SKU existente hereda tipo y especificaciones; nuevo se clasifica por descripción.
6. Entra todo el catálogo organizado en grupos generales y subgrupos. Servidor y redes fuera del selector de ensamble y en los demás apartados. Todos los monitores son tipo monitor, con subgrupos. Discos externos con subcategoría propia. Socket por texto y por chipset. Fuente del gabinete por texto.

### 2.2 Propias (avisar al usuario cuáles se pueden cambiar)

| # | Decisión | Por qué |
|---|---|---|
| D-01 | La taxonomía vive en código (`domain/taxonomy.rs`) y la interfaz la pide al comando `catalog_taxonomy`. Las categorías se muestran en este orden: Componentes de cómputo, Periféricos, Pantallas y proyección, Almacenamiento, Energía, Redes y telefonía, Impresión y digitalización, Software y servicios, Servidores, Seguridad y videovigilancia, Accesorios de cómputo, Punto de venta, Equipo armado, Gaming y mobiliario, Hogar y consumo, Otros. | Una sola fuente. El orden agrupa lo que más se cotiza al frente. |
| D-02 | Se guarda solo `products.subcategory`; la categoría se deriva. La migración rellena con la subcategoría propia del tipo, y «otro» queda en «Sin clasificar» hasta que el usuario reclasifique. | Respeta la 3FN (la categoría depende de la subcategoría). Ninguna vista rompe con datos antiguos. |
| D-03 | La clave de CVA se guarda en la oferta (`product_offers.supplier_key`) y la usa «Actualizar» para localizar la publicación exacta. | Es el identificador propio de CVA; con códigos repetidos el SKU solo no alcanza. |
| D-04 | La tabla de reglas se genera a Rust constante; el motor se escribe a mano. La verificación cruzada contra el prototipo es una prueba normal que solo corre con la variable de entorno `CLASIFICADOR_CRUZ_DIR`. | 322 reglas tecleadas a mano es el paso más frágil del plan. Así se copian y se miden. No usa `--ignored`. |
| D-05 | «Sin código» incluye `NA` además de `N/A`. | En el feed hay 4 «N/A» y 1 «NA» (un servicio). |
| D-06 | Código de barras = primer trozo tras la coma de exactamente 12 a 14 dígitos. Lo demás se ignora y no se guarda. | 22 artículos traen 8 dígitos que son parte del modelo. El usuario dijo que lo demás es poco relevante. |
| D-07 | Si un código repetido mezcla monedas, gana la publicación en pesos. | No ocurre en el feed (50 de 50 comparten moneda); había que decidir algo. |
| D-08 | `upsert_master` recibe un parámetro `clasifica`. La normalización de títulos con IA lo lleva en `false`. | Hoy el título con IA reescribe tipo y especificaciones con los valores ya corregidos, y la corrección deja de distinguirse. |
| D-09 | En la vía XML el departamento guardado es el grupo de CVA. El filtro por departamento se conserva. | Es el dato que trae CVA. Quitar el filtro es un cambio que nadie pidió. |
| D-10 | «Reclasificar» parte del departamento y la descripción guardados. Los productos que hoy están en ambas listas quedan con la clasificación de arroba hasta su siguiente importación de CVA. | Lo guardado no trae subgrupo ni solución. La siguiente importación de CVA ya aplica la precedencia. |
| D-11 | Al fusionar sobrevive siempre el producto de SKU limpio. Las cantidades de renglones que chocan se suman. Las dos herramientas hacen respaldo al aplicar. | Los renglones se repuntan, así que no se pierde nada. Un respaldo cuesta poco antes de un cambio masivo. |
| D-12 | Socket: tabla de chipsets comunes. De Intel solo se infiere la generación en modelos de escritorio. `B840` se omite (existe para Intel y para AMD). De AMD no se infiere nada. | Un socket mal inferido produce errores de compatibilidad falsos, que son peores que dejarlo vacío. |
| D-13 | En captura manual, si la subcategoría elegida trae tipo de ensamble, ese es el tipo guardado. | Evita un producto «Teclados» con tipo procesador. |
| D-14 | Interfaz: el Catálogo suma categoría y subcategoría y conserva el filtro por tipo. En Extras, categoría y subcategoría sustituyen al filtro por tipo. El carrito no cambia. | El filtro por tipo es lo que usa quien arma; los extras listan todo el catálogo. |
| D-15 | El mock del navegador lleva la taxonomía como literal generado. | Sin ella el humo en navegador no puede probar la interfaz. |

---

## 3. Tareas detalladas

### Tarea 1 — Argumentos camelCase y recarga tras alta PCH

**Por qué.** Requerimientos §2.4, puntos 1 y 2. En escritorio la lista compartida nunca trajo los productos tipo «otro», una nota de venta nunca queda ligada a su cotización, y el alta PCH sobre un SKU existente guarda la oferta sin que el catálogo en memoria la vea.

**Cambios.**

1. `src/api.ts:103-109` (`listComponents`): la clave `include_other` pasa a `includeOther`. Ajusta el comentario.
2. `src/api.ts:271-282` (`recordSaleNote`): conserva el tipo en línea; en la llamada sustituye el spread `...note` por claves explícitas:
   ```ts
   ) => call<unknown>('record_sale_note', {
         number: note.number,
         quoteNumber: note.quote_number,
         assemblyId: note.assembly_id,
         directQuoteId: note.direct_quote_id ?? null,
         lines: note.lines,
       }),
   ```
   Los campos de cada renglón de `lines` se quedan en snake_case: son los de `SaleNoteLine` (`domain/sale.rs:9-23`) y serde los lee tal como están declarados.
3. `src/mock.ts:845-850`: `args.include_other` pasa a `args.includeOther` (y el comentario). `src/mock.ts:1181` y `:1197`: deja solo `args.assemblyId` y `args.directQuoteId`. `src/mock.ts:1198`: `args.quote_number` pasa a `args.quoteNumber`.
4. `store.rs:1411-1436` (ramificación «SKU existente» de `add_manual_component`): después de `db::upsert_offer(...)` añade `self.reload_catalog()?;`, antes del `return self.find_by_sku(...)`. Comenta por qué: el catálogo en memoria seguía sin la oferta hasta la siguiente importación.

**Prueba** (`store.rs`): `pch_offer_over_existing_sku_is_visible_without_reloading`. Toma de la semilla un producto sin oferta PCH, captura PCH sobre su SKU con precio y existencia nuevos, y afirma que `state.find_by_sku(sku)` ya trae una oferta `pch` con esa existencia. Sin el cambio 4 falla.

**Verificación.** El auditor reporta `discrepancias: 0` y ninguna llamada con spread. `npm run build`.

**Commit.** `fix: la interfaz envía los argumentos de comando en camelCase y el alta pch recarga el catálogo`

---

### Tarea 2 — Taxonomía y comando `catalog_taxonomy`

**Qué.** Los tipos con los que se clasifica y navega el catálogo (requisitos RF-04). Todavía no se usan para clasificar: eso llega en la tarea 6.

**Cambios.**

1. Copia el generado: `cp data/raw/cva-feed-2026-12-05/clasificador-v2/generado/taxonomy.rs src-tauri/src/domain/taxonomy.rs`. En `domain/mod.rs:4-12` registra `pub mod taxonomy;`. No lo teclees.
2. `domain/component.rs:258-302` (`Component`): después de `kind` (:266) añade
   ```rust
   /// Subcategoría efectiva: la de la lista o la corregida a mano.
   #[serde(default)]
   pub subcategory: Subcategory,
   ```
   y completa los 14 literales `Component {` con `subcategory: Subcategory::Unclassified` (o la subcategoría propia del tipo del producto de prueba): `domain/profit.rs` (2), `db.rs` (3), `domain/cost.rs` (2), `catalog/mod.rs` (1), `domain/cart.rs` (2), `suppliers.rs` (2), `domain/component.rs` (2), `domain/assembly.rs` (2). `Subcategory` deriva `Default` (vale `Unclassified`).
3. `domain/component.rs:179-187` (`Overrides`): después de `kind` añade
   ```rust
   /// Subcategoría corregida a mano: gana sobre la de la lista.
   #[serde(default, skip_serializing_if = "Option::is_none")]
   pub subcategory: Option<Subcategory>,
   ```
4. `commands.rs`: junto a `ComponentDto` (:26-31) declara los dos DTO del comando y una función pura que los arma, para poder probarla sin `State`:
   ```rust
   /// Una categoría del catálogo con sus subcategorías.
   #[derive(Serialize)]
   pub struct CategoryDto {
       pub code: &'static str,
       pub label: &'static str,
       pub subcategories: Vec<SubcategoryDto>,
   }

   #[derive(Serialize)]
   pub struct SubcategoryDto {
       pub code: &'static str,
       pub label: &'static str,
       /// Tipo de ensamble que habita; `None` si no entra al selector de piezas.
       pub kind: Option<ComponentKind>,
   }

   /// La taxonomía en el orden en que se muestra.
   pub fn taxonomy_dto() -> Vec<CategoryDto> { /* Category::ALL → subcategories() */ }

   #[tauri::command(async)]
   pub fn catalog_taxonomy() -> Vec<CategoryDto> {
       taxonomy_dto()
   }
   ```
   Regístralo en `lib.rs:60-124`, después de `catalog_overview` (:61).
5. `src/types.ts`: después de `Overrides` (:90-94) añade
   ```ts
   /** Una categoría del catálogo con sus subcategorías (comando `catalog_taxonomy`). */
   export interface TaxonomyEntry {
     code: string;
     label: string;
     subcategories: { code: string; label: string; kind: Kind | null }[];
   }
   ```
   En `Overrides` añade `subcategory?: string | null;` y en `Component` (después de `kind`, :103) `subcategory: string;`.
6. `src/api.ts`: `catalogTaxonomy`, con caché como `catalogFilters` (:78-88): la taxonomía no cambia durante la sesión.
7. `src/mock.ts`: copia el generado `generado/taxonomy.ts` a `src/mockTaxonomy.ts` y responde `catalog_taxonomy` con `TAXONOMY`. En `asDto` (:404) añade `subcategory` con la subcategoría propia del tipo (`cpu` → `'cpus'`, `other` → `'misc'`, etc.).

**Pruebas** (en `domain/taxonomy.rs`, **debajo** del comentario `(fin de la parte generada)`; si algún día se vuelve a generar el archivo, se reemplaza solo lo de arriba):

- `taxonomy_has_16_categories_and_123_subcategories`
- `codes_are_unique_and_round_trip`: los códigos no se repiten, `serde_json::to_value(s)` da el código y `from_code` regresa la variante.
- `subcategories_belong_to_one_category`: la suma de `Category::subcategories()` da 123 y cada subcategoría aparece bajo su `category()`.
- `twenty_four_subcategories_have_an_assembly_kind`
- `every_assembly_kind_has_a_default_subcategory`: con los 16 tipos de ensamble, `fallback_for` da una subcategoría de ese tipo (`Other` → `Unclassified`); almacenamiento con `StorageKind::Hdd` da `InternalHdd`.

En `commands.rs`: `taxonomy_dto_follows_the_display_order` (16 entradas, la primera es `components`, 123 subcategorías en total).

**Verificación.** `cargo test`, `npm run build`. En navegador, `api.catalogTaxonomy()` responde 16.

**Commit.** `feat: taxonomía de catálogo con 16 categorías y 123 subcategorías`

---

### Tarea 3 — Migración v14: subcategoría y clave del proveedor

**Qué.** Requisitos, regla transversal 4 y decisión D-02.

**Cambios.**

1. `db.rs`, junto a `migrate_v8_overrides` (:444-459), añade `migrate_v14_taxonomy(conn)`, con el mismo patrón de guardia por `pragma_table_info`:
   ```rust
   /// v14: subcategoría del maestro (taxonomía de catálogo) y clave propia
   /// del proveedor en la oferta (CVA: su «clave»). Lo ya guardado recibe la
   /// subcategoría propia de su tipo hasta que el usuario reclasifique.
   fn migrate_v14_taxonomy(conn: &Connection) -> rusqlite::Result<()> {
       // products.subcategory: TEXT NOT NULL DEFAULT '' + UPDATE ... CASE kind ...
       // product_offers.supplier_key: TEXT
   }
   ```
   El `UPDATE` de relleno, por `kind`: `cpu`→`cpus`, `motherboard`→`motherboards`, `ram`→`ram`, `storage`→`internal_hdd` si `json_extract(specs, '$.storage_kind')` es HDD y `internal_ssd` en caso contrario, `psu`→`psus`, `case`→`cases`, `cooler_air`→`air_coolers`, `cooler_liquid`→`liquid_coolers`, `gpu`→`gpus`, `monitor`→`monitors`, `keyboard`→`keyboards`, `mouse`→`mice`, `keyboard_mouse_kit`→`keyboard_mouse_kits`, `expansion_card`→`expansion_cards`, `software`→`software_licenses`, el resto→`unclassified`. El literal de HDD es el que serializa `StorageKind` (`domain/component.rs:120-128`): verifícalo antes de escribirlo.
2. `migrate_to` (:113-166): después de la compuerta de la 13 añade `if version < 14 && 14 <= tope { migrate_v14_taxonomy(conn)?; }`, y el literal `13` de la línea :164 pasa a `14`.
3. Carga: `MasterRow` (:1029-1039) y la consulta de maestros (:1102-1110) leen `p.subcategory`. En la construcción del `Component` (:1292) la efectiva es `overrides.subcategory`, si no la de la columna, y si está vacía `Subcategory::fallback_for(kind, &specs)`.
4. `Offer` (`domain/component.rs:224-256`): añade `#[serde(default)] pub supplier_key: Option<String>` con doc «Clave propia del proveedor (CVA: su clave interna)», y completa los 6 literales `Offer {`. `OfferRow` (:1040-1055) y la consulta de ofertas (:1138-1145) leen `o.supplier_key`. `upsert_offer` (:955-993) lo escribe: `c.offers.iter().find(|o| o.supplier == c.supplier).and_then(|o| o.supplier_key.clone())`, tanto en el `INSERT` como en el `ON CONFLICT DO UPDATE`.
5. `src/types.ts` (`Offer`, :69-87): `supplier_key?: string | null;`.
6. `README.md:292` y `:330`: la versión del esquema pasa a v14.

**Pruebas** (`db.rs`): añade un helper `conn_v13()` igual a `conn_v12()` (:2154-2161) detenido en 13.

- `migration_v14_adds_subcategory_and_supplier_key`
- `migration_v14_fills_subcategory_by_kind`: productos insertados en v13 con tipo `gpu`, `storage` HDD y `other` quedan en `gpus`, `internal_hdd` y `unclassified`.
- `load_products_falls_back_to_the_kind_subcategory`: un renglón con `subcategory` vacía carga con la propia de su tipo.
- `upsert_offer_keeps_the_supplier_key`: se guarda y se vuelve a leer.
- Actualiza `migration_v13_is_idempotent_and_creates_indexes` (:2643-2662): la versión final pasa a 14.

**Verificación.** `cargo test`. Una base nueva queda en `user_version = 14`.

**Commit.** `feat: migración v14 con la subcategoría del producto y la clave del proveedor en la oferta`

---

### Tarea 4 — Identidad del SKU y publicaciones repetidas

**Qué.** Requisitos RF-01, RF-02 y RF-12.

**Cambios.**

1. `suppliers.rs`, junto a `normalize` (:221-235):
   ```rust
   /// Código de fabricante partido: el SKU es lo que va antes de la primera
   /// coma; el código de barras, el primer trozo posterior de 12 a 14 dígitos.
   pub struct SplitCode {
       pub sku: String,
       pub barcode: Option<String>,
   }

   pub fn split_code(raw: &str) -> SplitCode { /* ... */ }

   /// Un artículo sin código utilizable (vacío, «N/A», «NA») no se importa.
   pub fn is_codeless(sku: &str) -> bool { /* ... */ }
   ```
   Reglas: se recortan espacios en los extremos; sin coma, el SKU es el código completo y no hay código de barras; un trozo es código de barras solo si son exactamente dígitos del 0 al 9 y miden de 12 a 14.
2. `import_xlsx` (suppliers.rs:736-754): con el adaptador `cva`, el SKU sale de `split_code`, y el código de barras es el de la columna UPC si trae, y si no el del código. Los demás adaptadores no se tocan.
3. `cva_feed.rs`: `CvaItem` (:103-117) gana `pub sku_final: Option<String>` (SKU con el que se guarda; `None` = el que resulta del código).
4. `cva_feed.rs`: `resolve_repeated(items: Vec<CvaItem>) -> (Vec<CvaItem>, usize)`, junto a `to_parsed_product`:
   1. Descarta los artículos sin código y cuenta uno por cada uno.
   2. Agrupa por SKU (mayúsculas) y dentro por descripción normalizada (`suppliers::normalize`).
   3. Cada grupo con varias publicaciones deja una: la más barata entre las que tienen `stock_individual() > 0`; si ninguna tiene, la más barata. El precio es el efectivo (`promo_price()` y, si no, `precio`); empate, la clave menor; monedas distintas, la publicada en pesos.
   4. Un SKU con dos o más descripciones deja `sku_final = "«código» [«clave»]"` en todas sus publicaciones conservadas.
   5. Devuelve las conservadas en su orden original y el total de omitidas.
5. `cva_feed.rs:473-533` (`to_parsed_product`): `sku` e `barcode` salen de `split_code`, salvo que haya `sku_final`; `ParsedProduct` gana `supplier_key: Some(item.clave.clone())`. En `suppliers.rs:31-113`, `ParsedProduct` lleva `pub supplier_key: Option<String>` y `into_component` lo pone en la oferta.
6. `store.rs:437-464` (`import_catalog_cva`): quita el `seen`. `collect` solo acumula `Vec<CvaItem>` y el conteo por grupo; al terminar, `resolve_repeated` sobre todo lo bajado y después la conversión. `skipped` suma las omitidas. `promos` se indexa por el SKU final. El comentario `grupos vacío = importa TODO` no cambia.
7. `cva_feed.rs`, junto a `query` (:536-564): `pub fn query_code(sku: &str) -> &str`, el texto hasta la primera coma o hasta el sufijo « [» (lo que se manda al feed). `query` lo usa y `FeedQuote` (:186-199) gana `clave: String` y `codigo: String` (el código completo); `sku` es ya el SKU final.
8. **«Actualizar» de cotizaciones.** `store.rs:831-855` (`assembly_cva_skus`) devuelve además la clave de la oferta CVA del componente. En `refresh_assembly_feed` (:862-965): la consulta va con `query_code(sku)`; la publicación se elige con una función pura `cva_feed::pick_publication<'a>(items: &'a [CvaItem], clave: Option<&str>, sku: &str) -> Option<&'a CvaItem>`: por clave exacta sin distinguir mayúsculas, y si el producto no tiene clave, por SKU igual al de `split_code`. `RefreshItem.sku` es el SKU del producto.

**Pruebas.**

- `suppliers.rs`: `split_code_keeps_the_text_before_the_first_comma` (los cinco casos de RF-01: `ABC-1,7501234567890`; `MODELO-X,ALTERNO-1`; `MOD-8,02121881`; `P/2,0123456789012,ALT`; sin coma) y `codeless_codes_are_detected`.
- `cva_feed.rs`, con `CvaItem` armados a mano: `repeated_code_same_description_keeps_cheapest_in_stock`, `repeated_code_without_stock_keeps_cheapest`, `repeated_code_with_two_descriptions_gets_the_clave_in_the_sku`, `resolve_repeated_skips_codeless_articles`, `pick_publication_prefers_the_clave`, `query_code_strips_the_comma_and_the_clave`.
- Ajusta las pruebas existentes de `to_parsed_product` y del fixture `SAMPLE_FEED` (:569-657) que afirman `sku` o `barcode`.
- `store.rs`: `cva_import_absorbs_repeated_publications` (sin red: llama a `resolve_repeated` con items sintéticos y pasa el resultado por `apply_import`).

**Verificación.** `cargo test`. Recuerda: no hay red en pruebas; `fetch_items` no se toca.

**Commit.** `feat: el sku es lo que va antes de la coma y las publicaciones repetidas se resuelven al importar`

---

### Tarea 5 — Existencia unificada de CVA

**Qué.** Requisito RF-03. Una sola regla, calculada al cargar: ensamble = `disponible` + CD México + Retail CDMX; venta individual = la suma de todos los almacenes.

**Cambios.**

1. `cva_feed.rs:103-117` (`CvaItem`): añade `pub disponible: i64` y `pub disponible_cd: i64`.
2. `cva_feed.rs:345-358` (`assign_scalar`): `"disponible"` y `"disponiblecd"` dejan de descartarse y se guardan como `i64` (texto que no es número → 0).
3. `CvaItem` (:119-155):
   - `stock_ensamble` = `disponible` + `RETAIL_CDMX` + `CENTRO_DE_DISTRIBUCION_MEXICO`, cada uno recortado a 0 si es negativo.
   - `stock_individual` = `disponible` + `disponible_cd` + la suma de las sucursales, también recortados.
   - `offer_stocks` incluye los almacenes `disp` y `disp_cd` cuando son mayores que 0 (pasan por `warehouse_key`; ya existen en la tabla `warehouses`, `db.rs:634-635`).
   - Actualiza los comentarios de los tres métodos.
4. `cva_feed.rs:529` (`to_parsed_product`): `cd_only` deja de ser `false` fijo y pasa a `stock_ensamble == 0 && stock_individual > 0`.
5. `db.rs:1194-1207` (regla por proveedor al cargar): la ramificación `"cva"` queda en una sola regla: ensamble = `disp` + `retail_cdmx` + `cdm_mexico`; venta = suma de todos los almacenes. Comenta que una oferta del Excel solo trae `disp` y `disp_cd`, así que da lo mismo que siempre.
6. `db.rs:1345-1384` (`stock_label`), caso `"cva"`: una sola etiqueta, `Disp {d} · Disp CD {dc} · CDM {cdm} · Retail CDMX {retail}`, y ` (+{n} suc.)` cuando haya otros almacenes con existencia.
7. Comentarios que describen la regla vieja: `domain/component.rs:234-239` (`Offer`) y `suppliers.rs:786-789` y `:852-855`.

**Pruebas.**

- `cva_feed.rs`: `assembly_stock_sums_disponible_cd_mexico_and_retail_cdmx`, `negative_feed_stock_is_clamped_to_zero`, `xml_offer_stocks_include_disp_and_disp_cd`, `solo_cd_when_nothing_for_assembly_but_something_for_sale`. Extiende `SAMPLE_FEED` (:569-657) con valores en `<disponible>`, `<disponibleCD>` y las sucursales.
- `db.rs`: `cva_stock_rule_is_one_for_both_origins`: una oferta con `{disp: 3, retail_cdmx: 0, cdm_mexico: 2}` da ensamble 5; otra con solo `{disp: 4, disp_cd: 6}` da ensamble 4 y venta 10.
- `suppliers.rs:949` (`cva_adapter_parses_disp_and_cd`) debe seguir igual: el Excel no cambia.

**Verificación.** `cargo test`.

**Commit.** `feat: la existencia de cva para ensamble suma disponible, cd méxico y retail cdmx`

---

### Tarea 6 — Clasificador: motor, tablas y verificación cruzada

**Qué.** Requisitos RF-05 y RF-06. Aquí se portan las 322 reglas. Es la tarea de más riesgo del plan: los datos se copian y se **miden** contra el prototipo.

**Cambios.**

1. Copia el generado: `cp data/raw/cva-feed-2026-12-05/clasificador-v2/generado/classification_rules.rs src-tauri/src/domain/classification_rules.rs`. Contiene `RULES: &[Rule]` y `DEPARTMENT_SCOPES`. No lo teclees ni lo reformatees.
2. Crea `domain/classification.rs` a mano y registra ambos módulos en `domain/mod.rs` (antes de `component`):
   ```rust
   //! Clasificador de catálogo: el texto manda, el grupo acota y el subgrupo o
   //! la solución de CVA solo desempatan. Puro: no depende de Tauri ni de la
   //! base. Las reglas están en `classification_rules.rs`.

   use super::classification_rules::{DEPARTMENT_SCOPES, RULES};
   use super::taxonomy::Subcategory;
   use crate::domain::component::ComponentKind;

   /// Texto normalizado para comparar: mayúsculas, sin acentos, solo letras
   /// y dígitos, un espacio entre palabras. Cualquier otro carácter separa
   /// (`S-1700` → `S 1700`).
   pub fn normalize_key(text: &str) -> String { /* ... */ }

   /// Una regla: ámbito, subcategoría destino y condiciones que deben
   /// cumplirse todas.
   #[derive(Debug, Clone, Copy)]
   pub struct Rule {
       pub scope: &'static str,
       pub sub: Subcategory,
       /// El texto empieza por alguno de estos.
       pub pref: &'static [&'static str],
       /// Grupos de palabras: en cada grupo basta con que aparezca una.
       pub any: &'static [&'static [&'static str]],
       /// Ninguna puede aparecer.
       pub none: &'static [&'static str],
       /// Valores de CVA que solo trae la vía XML: deben coincidir exactamente.
       pub meta_sub: &'static [&'static str],
       pub meta_sol: &'static [&'static str],
   }

   impl Rule {
       /// Sin condiciones: se aplica si ninguna anterior del ámbito cumplió.
       pub fn is_default(&self) -> bool { /* ... */ }

       /// `t` es el texto normalizado con un espacio al inicio y al final.
       fn matches(&self, t: &str, subgrupo: Option<&str>, solucion: Option<&str>) -> bool {
           if !self.meta_sub.is_empty() && !subgrupo.is_some_and(|s| self.meta_sub.contains(&s)) {
               return false;
           }
           if !self.meta_sol.is_empty() && !solucion.is_some_and(|s| self.meta_sol.contains(&s)) {
               return false;
           }
           if !self.pref.is_empty() && !self.pref.iter().any(|p| t.starts_with(&format!(" {p}"))) {
               return false;
           }
           if self.any.iter().any(|g| !g.iter().any(|k| t.contains(k))) {
               return false;
           }
           !self.none.iter().any(|k| t.contains(k))
       }
   }

   /// Recorre los ámbitos en orden y, en cada uno, sus reglas en orden; gana
   /// la primera que cumple. Con más de un ámbito no aplican las reglas por
   /// defecto. `subgrupo` y `solucion` ya normalizados (solo la vía XML).
   pub fn classify(scopes: &[&str], text: &str, subgrupo: Option<&str>, solucion: Option<&str>) -> Subcategory { /* ... */ }

   /// CVA: el grupo es el ámbito. Si el grupo no tiene reglas, solo texto.
   pub fn classify_cva(grupo: &str, descripcion: &str, subgrupo: Option<&str>, solucion: Option<&str>) -> Subcategory { /* ... */ }

   /// Listas con departamento (arroba y nombres heredados de CVA): la tabla
   /// da los ámbitos y el destino si ninguna regla de texto aplica.
   pub fn classify_by_department(departamento: &str, descripcion: &str) -> Subcategory { /* ... */ }

   /// Sin grupo ni departamento: solo la descripción.
   pub fn classify_text(descripcion: &str) -> Subcategory { /* ... */ }

   /// Tipo de ensamble de una subcategoría; «otro» si no tiene.
   pub fn kind_of(sub: Subcategory) -> ComponentKind { /* ... */ }
   ```
   Detalles que deben quedar exactos:
   - `normalize_key`: `to_uppercase()`; un carácter ASCII alfanumérico se conserva; una letra acentuada mayúscula se cambia por su letra base con una tabla (Latin-1 y Latin Extended-A: `Á É Í Ó Ú Ñ Ü Ç …`, más `Ũ Ṽ Ỹ`); cualquier otro carácter separa. Sin dependencias nuevas. Al final, palabras unidas por un solo espacio.
   - `classify_cva` normaliza `grupo`, `subgrupo` y `solucion` con `normalize_key`. **Diferencia deliberada con el prototipo:** un grupo sin reglas cae a solo texto (el prototipo lo deja sin clasificar). No afecta la verificación cruzada: los 75 grupos del feed tienen reglas.
   - `classify_by_department` busca el departamento normalizado en `DEPARTMENT_SCOPES`; si el resultado es `Unclassified` y la tabla trae destino, devuelve el destino; departamento desconocido → `classify_text`.

**Pruebas** (`domain/classification.rs`). Los valores esperados salen del prototipo:

- `normalize_key_strips_accents_and_separators`: `"Computo Éxito S-1700 / 2.5"` → `"COMPUTO EXITO S 1700 2 5"`.
- `first_matching_rule_of_the_scope_wins`:

  | Entrada | Esperado |
  |---|---|
  | CVA `TARJETA MADRE`, «MB PRUEBA B760 S-1700 / 2X USB 3.2 / MICRO ATX» | `Motherboards` |
  | CVA `VIDEO`, «GPU PRUEBA RTX 4060 8GB GDDR6» | `Gpus` |
  | CVA `PROCESADORES`, «PROCESADOR INTEL CORE I5-12400 2.5GHZ S-1700» | `Cpus` |
  | CVA `PROCESADORES`, «PROCESADOR INTEL XEON SILVER 4210 2.2GHZ» | `ServerCpus` |
  | CVA `GABINETES`, «GABINETE PRUEBA ATX SIN FUENTE DE PODER» | `Cases` |
  | CVA `VENTILADORES`, «KIT DE 3 VENTILADORES 120MM ARGB» | `CaseFans` |
  | CVA `VENTILADORES`, «DISIPADOR DE AIRE PARA CPU 120MM» | `AirCoolers` |
  | CVA `VENTILADORES`, «ENFRIAMIENTO LIQUIDO 240MM» | `LiquidCoolers` |
  | CVA `MEMORIAS`, «MEMORIA DDR4 16GB 3200MHZ DIMM» | `Ram` |
  | CVA `MEMORIAS`, «MEMORIA USB 64GB 3.0» | `UsbDrives` |
  | CVA `DISCOS DUROS`, «SSD 1TB NVME M.2» | `InternalSsd` |
  | CVA `DISCOS DUROS`, «DISCO DURO 2TB 7200RPM SATA» | `InternalHdd` |
  | CVA `DISCOS DUROS`, «DISCO DURO EXTERNO 2TB USB 3.0» | `ExternalDrives` |
  | CVA `DISCOS DUROS`, «DISCO DURO 2.4TB SAS 12GB/S PARA SERVIDOR» | `ServerDrives` |
  | CVA `ENERGIA`, «FUENTE DE PODER 650W 80 PLUS BRONZE» | `Psus` |
  | CVA `ENERGIA`, «NO-BREAK 1500VA LCD» | `Ups` |
  | CVA `MONITORES`, «MONITOR LED 24 PULGADAS HDMI» | `Monitors` |
  | CVA `TECLADOS`, «TECLADO MECANICO TKL RGB USB» | `Keyboards` |
  | CVA `MOUSE`, «MOUSE OPTICO USB 1200DPI» | `Mice` |
  | CVA `TECLADO Y MOUSE`, «KIT TECLADO Y MOUSE INALAMBRICO» | `KeyboardMouseKits` |
  | CVA `SOFTWARE`, «LICENCIA WINDOWS 11 PRO» | `OperatingSystems` |
  | CVA `SOFTWARE`, «ANTIVIRUS PRUEBA 1 DISPOSITIVO 1 ANO» | `SecurityLicenses` |
  | CVA `REDES`, «SWITCH 24 PUERTOS GIGABIT» | `Switches` |
  | CVA `REDES`, «TARJETA DE RED PCI EXPRESS GIGABIT INTEL» | `NetworkCards` |
  | CVA `REDES`, «TARJETA DE RED USB INALAMBRICA 150 MBPS» | `NetworkAccessories` |
  | CVA `GRUPO QUE NO EXISTE`, «CABLE HDMI 2.1 3M» | `Cables` |

- `subgrupo_and_solucion_only_break_ties`: CVA `MEMORIAS`, «PRUEBA 64GB»: con subgrupo «MEMORIA FLASH USB» da `UsbDrives`; sin él, `Ram`. Y CVA `REDES`, «TARJETA DE RED USB INALAMBRICA 150 MBPS» con subgrupo «TARJETAS DE RED» sigue dando `NetworkAccessories`: el texto manda.
- `department_table_drives_list_products`:

  | Departamento y descripción | Esperado |
  |---|---|
  | `MOUSE`, «MOUSE OPTICO USB 1200DPI» | `Mice` |
  | `TECLADOS`, «TECLADO MECANICO TKL» | `Keyboards` |
  | `GABINETES`, «GABINETE ATX SIN FUENTE» | `Cases` |
  | `ENERGIA`, «FUENTE DE PODER 750W» | `Psus` |
  | `COMPONENTES`, «GABINETE ATX SIN FUENTE DE PODER» | `Cases` |
  | `COMPONENTES`, «FUENTE DE PODER 750W 80 PLUS GOLD» | `Psus` |
  | `COMPONENTES`, «TARJETA PCI EXPRESS USB 3.0 2 PUERTOS» | `ExpansionCards` |
  | `MEMORIA RAM`, «MEMORIA DDR4 16GB 3200MHZ» | `Ram` |
  | `MEMORIA RAM`, «MEMORIA SODIMM DDR4 8GB» | `Ram` |
  | `MEMORIAS`, «MICROSD 64GB CLASE 10» | `MemoryCards` |
  | `TARJETA DE VIDEO`, «GPU PRUEBA RTX 4060 8GB» | `Gpus` |
  | `MOTHER BOARD`, «MB PRUEBA B760 S-1700» | `Motherboards` |
  | `PROCESADORES`, «PROCESADOR AMD RYZEN 5 5500 S-AM4» | `Cpus` |
  | `VENTILADORES`, «KIT 3 VENTILADORES 120MM ARGB» | `CaseFans` |
  | `ENFRIAMIENTO`, «ENFRIAMIENTO LIQUIDO 240» | `LiquidCoolers` |
  | `REDES`, «SWITCH 24 PUERTOS GIGABIT» | `Switches` |
  | `ACCESORIOS`, «CABLE HDMI 2.1» | `Cables` |
  | `SSD INTERNO`, «SSD 480GB SATA» | `InternalSsd` |
  | `DD INTERNO`, «SSD 480GB SATA» | `InternalSsd` |
  | `PERIFERICOS`, «TECLADO NUMERICO USB» | `NumericKeypads` |
  | `MONITORES`, «MONITOR TACTIL 15 PULGADAS USB» | `TouchMonitors` |
  | `LECTORES Y GRABADORES`, «QUEMADOR DVD EXTERNO USB» | `OpticalDrives` |
  | `COMPUTADORAS`, «PC DE ESCRITORIO PRUEBA I5» | `DesktopPcs` |
  | `SOFTWARE`, «ANTIVIRUS PRUEBA 1 DISPOSITIVO 1 ANO» | `SecurityLicenses` |
  | `CAPTURA MANUAL`, «TECLADO MECANICO PRUEBA TKM-1» | `Keyboards` |
  | un departamento que no está en la tabla, «CABLE HDMI 2.1 3M» | `Cables` |

- `text_only_path`: «CABLE HDMI 2.1 3M» → `Cables`; «MOUSE PAD PRUEBA XL 900X400» → `MousePads`; «MEMORIA USB 32GB» → `UsbDrives`; «TECLADO MECANICO PRUEBA TKM-1» → `Keyboards`; «XYZ-123» → `Unclassified`.
- `kind_of_maps_the_assembly_kind`: `ServerCpus` → `Other`, `NetworkCards` → `ExpansionCard`, `Cpus` → `Cpu`.
- `rules_reference_existing_subcategories_and_scopes`: cada ámbito de `DEPARTMENT_SCOPES` es `"-"` o tiene alguna regla; las 122 subcategorías aparte de `Unclassified` son destino de alguna regla.
- **La medida:**
   ```rust
   /// Verificación cruzada contra el prototipo. Solo corre cuando se le pasa
   /// la carpeta con `clasificacion.tsv` (vive fuera del repositorio: trae
   /// descripciones reales de proveedor). Sin la variable, no hace nada.
   #[test]
   fn cross_check_with_prototype() {
       let Ok(dir) = std::env::var("CLASIFICADOR_CRUZ_DIR") else { return };
       let text = std::fs::read_to_string(std::path::Path::new(&dir).join("clasificacion.tsv"))
           .expect("clasificacion.tsv");
       let mut filas = 0usize;
       let mut distintas = Vec::new();
       for (n, linea) in text.lines().enumerate() {
           let c: Vec<&str> = linea.split('\t').collect();
           assert_eq!(c.len(), 6, "fila {}", n + 1);
           let xml = classify_cva(c[0], c[3], Some(c[1]), Some(c[2])).code();
           let texto = classify_cva(c[0], c[3], None, None).code();
           filas += 1;
           if xml != c[4] || texto != c[5] {
               distintas.push(format!(
                   "fila {}: {} -> xml {} (esperado {}) / texto {} (esperado {})",
                   n + 1, c[3].chars().take(60).collect::<String>(), xml, c[4], texto, c[5]));
           }
       }
       assert!(filas > 8000, "filas leídas: {filas}");
       assert!(distintas.is_empty(), "{} diferencias:\n{}",
           distintas.len(), distintas.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
   }
   ```

**Verificación.** Con la variable de entorno del bloque de §0: `filas leídas: 8526` y **0 diferencias**. Si hay diferencias, casi siempre es `normalize_key` (un acento que la tabla no cubre): imprime la primera fila distinta y corrige la tabla; no toques las reglas para «arreglar» una diferencia.

**Commit.** `feat: clasificador de catálogo por reglas de texto acotadas por grupo`

---

### Tarea 7 — Especificaciones por subcategoría y por texto

**Qué.** Requisito RF-08. Las especificaciones dejan de depender del departamento y salen de la subcategoría y del texto.

**Esta tarea solo agrega.** `classify_full` y `classify_kind` se quedan como están y los importadores no cambian: eso es la tarea 8. Así el commit compila y las pruebas viejas siguen verdes.

**Cambios** (todo en `suppliers.rs`, entre `capacity_from_desc` y `classify_kind`).

1. Agrega:
   ```rust
   /// Especificaciones a partir de la subcategoría y del texto. Solo las
   /// subcategorías con tipo de ensamble tienen especificaciones propias.
   pub fn extract_specs(sub: Subcategory, descripcion: &str, sku: &str) -> Specs
   ```
   El cuerpo parte de la lógica vigente de `classify_full` (:527-670), por tipo de ensamble: procesador (socket y disipador incluido), tarjeta madre (socket y factor de forma), memoria (DDR, capacidad y forma), tarjeta de video (VRAM), monitor (pulgadas), fuente (vatiaje), con estas diferencias:
   - **Almacenamiento** (`Storage`): `storage_kind` e `internal` salen de la subcategoría. `InternalHdd` → `Hdd` e interno; cualquier otra con tipo `Storage` → `Ssd` e interno.
   - **Tarjeta de expansión:** `card_type = "red"` solo cuando la subcategoría es `NetworkCards`.
   - **Gabinete:** «SIN FUENTE» → `includes_psu = Some(false)`. «CON FUENTE», «INCLUYE FUENTE» o «FUENTE INCLUIDA» → `Some(true)` y `psu_watts` con el primer número de 3 a 4 dígitos seguido de `W` después de la palabra FUENTE (la lógica de :640-648). Si no se dice nada → `Some(false)`.
2. Agrega `fn socket_from(descripcion: &str) -> Option<String>`, que devuelve los valores canónicos, en este orden:
   1. En el texto en mayúsculas: `LGA1151`, `LGA1200`, `LGA1700`, `LGA1851`, `AM4`, `AM5`.
   2. La forma de CVA, sobre el texto normalizado con espacio de borde: `S 1151`, `S 1200`, `S 1700`, `S 1851`, `S AM4`, `S AM5`.
   3. Cualquier otro `LGA` de 3 a 4 dígitos (la lógica de :403-419).
   4. Si aún no hay: por chipset, solo en tarjetas madre.
   5. Si aún no hay: por generación, solo en procesadores Intel de escritorio.

   **Chipset → socket.** El token empieza por el chipset y lo que sigue son solo letras (`B760M` cuenta como `B760`):

   | Socket | Chipsets |
   |---|---|
   | `LGA1700` | B760, H610, H670, Z690, Z790, Q670, W680 |
   | `LGA1851` | B860, H810, Q870, W880, Z890 |
   | `LGA1200` | B460, H410, H470, Q470, W480, Z490 |
   | `LGA1151` | B365, B360, C246, H310, H370, Z390, Z370 |
   | `AM4` | A320, A520, B450, B550, X470, X570 |
   | `AM5` | A620, B650, B850, X670, X870 |

   `B840` no va: existe para Intel y para AMD.

   **Generación Intel → socket.** Solo con «CORE I3/I5/I7/I9-» seguido de un modelo numérico, y solo si lo que sigue al número es vacío, `K`, `KF`, `F` o `T` (escritorio): el modelo empieza por `12` a `14` → `LGA1700`; por `10` u `11` → `LGA1200`; por `6` a `9` → `LGA1151`. «CORE ULTRA 5/7/9» con modelo `2xxK` → `LGA1851`. Todo lo demás, vacío. De AMD no se infiere nada.

**Pruebas** (`suppliers.rs`, nuevas):

- `socket_reads_the_cva_form`: «PROCESADOR PRUEBA S-1700» → `LGA1700`; «PROCESADOR PRUEBA S-AM4» → `AM4`; «MB PRUEBA S-1851» → `LGA1851`.
- `socket_from_chipset_on_motherboards`: «MB PRUEBA B760M / MICRO ATX» → `LGA1700`; «MB PRUEBA X670E» → `AM5`; «MB PRUEBA H410M» → `LGA1200`; «MB PRUEBA B840» → vacío.
- `socket_from_intel_desktop_generation_only`: «PROCESADOR INTEL CORE I5-12400 2.5GHZ» → `LGA1700`; «INTEL CORE I9-10900K» → `LGA1200`; «INTEL CORE ULTRA 7 265K» → `LGA1851`; «INTEL CORE I5-1135G7» → vacío; «AMD RYZEN 5 5500» → vacío.
- `storage_kind_follows_the_subcategory`: `InternalHdd` → `Hdd` e interno; `InternalSsd` → `Ssd` e interno; `UsbDrives` → sin tipo de almacenamiento y sin `internal`.
- `case_with_and_without_psu`: «GABINETE ATX SIN FUENTE DE PODER» → no incluye; «GABINETE ATX CON FUENTE DE PODER DE 500W» → incluye y 500 W; «GABINETE ATX» → no incluye.
- `specs_keep_their_current_behavior`: procesador (socket, con y sin disipador), memoria (DDR, capacidad, DIMM y SODIMM), monitor (pulgadas), fuente (vatiaje) y tarjeta de video (VRAM), con la función nueva.

**Verificación.** `cargo test`: las pruebas viejas de `classify_full` siguen verdes porque nada las toca todavía.

**Commit.** `feat: especificaciones por subcategoría, socket por forma, chipset y generación`

---

### Tarea 8 — Cableado de listas y precedencia de CVA

**Qué.** Requisitos RF-06 y RF-07. Las importaciones empiezan a usar el clasificador; CVA manda cuando un SKU está en ambas listas.

**Cambios.**

1. `suppliers.rs:31-55` (`ParsedProduct`): `kind_override` desaparece. Entran `pub kind: ComponentKind` y `pub subcategory: Subcategory` (más el `supplier_key` de la tarea 4).
2. `suppliers.rs:58-113` (`into_component`): fuera `kind_department` y el olfateo; `kind: self.kind` y `subcategory: self.subcategory`.
3. `suppliers.rs`, en `import_xlsx` (la clasificación está en :810):
   ```rust
   let subcategory = match adapter.id() {
       "cva" => classify_cva(&department, &description, None, None),
       "arroba" => classify_by_department(&department, &description),
       _ => classify_text(&description),
   };
   let specs = extract_specs(subcategory, &description, &sku);
   ```
   y `ParsedProduct { kind: kind_of(subcategory), subcategory, specs, .. }`.
4. `cva_feed.rs:473-533` (`to_parsed_product`):
   ```rust
   let subcategory = classify_cva(&item.grupo, &item.descripcion, Some(&item.subgrupo), Some(&item.solucion));
   let specs = crate::suppliers::extract_specs(subcategory, &item.descripcion, &item.codigo_fabricante);
   ```
   `department` pasa a ser `item.grupo.trim()`. `kind: kind_of(subcategory)`, `subcategory`.
5. Fuera del código y de las pruebas: en `cva_feed.rs`, `ASSEMBLY_GROUPS` (:36-49), `NON_ASSEMBLY_KEYWORDS` (:54-61), `kind_for_group` (:405-422), `is_non_assembly` (:427-437) y `department_for_group` (:452-467), con sus pruebas (:739-751). En `suppliers.rs`, `sniff_department` (:484-519), `classify_kind` (:522-525) y `classify_full` (:527-670): su único uso fuera de pruebas, :784, pasa a `adapter.default_department()`. Reescribe las de `to_parsed_product` (:692-717) para afirmar `kind` y `subcategory`.
6. `db.rs:917-950` (`upsert_master`): cuarto parámetro `clasifica: bool`. El `INSERT` agrega la columna `subcategory`; el `ON CONFLICT` agrega `subcategory` y usa `?11` (`clasifica`) para los cuatro campos de clasificación:
   ```sql
   department_id  = CASE WHEN ?11 THEN excluded.department_id ELSE products.department_id END,
   kind           = CASE WHEN ?11 THEN excluded.kind ELSE products.kind END,
   specs          = CASE WHEN ?11 AND excluded.specs != '{}' THEN excluded.specs ELSE products.specs END,
   subcategory    = CASE WHEN ?11 THEN excluded.subcategory ELSE products.subcategory END,
   ```
   `description`, `brand_id` y `title_source` siguen con `?10`. El valor de `subcategory` es `c.subcategory.code()`, o el de `Subcategory::fallback_for(c.kind, &c.specs)` si viene `Unclassified`. Añade `pub fn has_offer_of(conn, sku, supplier) -> rusqlite::Result<bool>`.
7. Quién llama a `upsert_master`:
   - `store.rs:184` (semilla) y `:208` (estado heredado): `(conn, &c, true, true)`.
   - `store.rs:1467` (alta manual): `(conn, &c, true, true)`.
   - `store.rs:713` (títulos con IA): `(conn, &comp, true, false)`. Comenta que un título no clasifica.
   - `store.rs:608-614` (`apply_import`):
     ```rust
     // CVA clasifica siempre; arroba, solo si el SKU no tiene oferta de CVA.
     let clasifica = supplier != "arroba"
         || !db::has_offer_of(&tx, &comp.sku, "cva").map_err(|e| e.to_string())?;
     ```
8. `catalog/mod.rs:165-201` (`add_manual`): `subcategory: Subcategory::fallback_for(input.kind, &input.specs)`.
9. Actualiza la documentación de `upsert_master` (:909-916).

**Pruebas.**

- `suppliers.rs`: reescribe `nykniu_adapter_parses_format_and_specs` (:979), `generic_adapter_sniffs_kind_from_description` (:1007) y `software_department_classifies_as_software` (:1030); añade `cva_excel_classifies_by_group_and_text` y `arroba_excel_classifies_by_department` sobre los fixtures sintéticos de `src-tauri/tests/fixtures/`.
- `cva_feed.rs`: `feed_items_classify_by_group_subgrupo_and_solucion` y `feed_department_is_the_cva_group`.
- `db.rs`: `upsert_master_does_not_classify_when_told_not_to` (con `clasifica = false` no cambian tipo, especificaciones, departamento ni subcategoría).
- `store.rs`:
  - `cva_wins_over_arroba_for_a_shared_sku`: importa un SKU por arroba y luego el mismo SKU por CVA con otro tipo → queda el de CVA; vuelve a importar arroba → sigue el de CVA.
  - `arroba_still_classifies_its_own_skus`.
  - `manual_kind_override_survives_both_imports`.
  - `ai_titles_do_not_touch_classification`.
- `catalog/mod.rs` (o `store.rs`): `manual_capture_gets_the_subcategory_of_its_kind`.

**Verificación.** `cargo test`. En las pruebas de importación no hay red: arma los `ParsedProduct` a mano y pásalos por `apply_import`.

**Commit.** `feat: las listas clasifican con la taxonomía y cva manda cuando un sku está en ambas`

---

### Tarea 9 — Mantenimiento: fusionar SKU y reclasificar

**Qué.** Requisito RF-09. Dos herramientas de uso ocasional: simulación primero, aplicar después, respaldo al aplicar, todo en una transacción. **El usuario las ejecuta desde la app.** Tú solo las programas y las pruebas con bases temporales.

**Contrato** (`db.rs`, sección nueva «Mantenimiento del catálogo» después de `update_offer_manual`, :1564-1598):

```rust
/// Una fusión: el producto de SKU limpio absorbe al de SKU con coma.
#[derive(Serialize)]
pub struct MergeGroup {
    /// El SKU que queda.
    pub sku: String,
    /// El SKU que se elimina (tenía coma).
    pub sku_duplicado: String,
    pub descripcion: String,
    /// Proveedores cuya oferta pasó al producto conservado.
    pub ofertas_movidas: Vec<String>,
    /// Proveedores que el conservado ya tenía: su oferta del duplicado se descarta.
    pub ofertas_descartadas: Vec<String>,
    /// Los dos traían corrección manual y se conservó la del que queda.
    pub correccion_descartada: bool,
}

#[derive(Serialize)]
pub struct SkuRename {
    pub sku: String,
    pub sku_anterior: String,
    pub descripcion: String,
}

#[derive(Serialize)]
pub struct MergeReport {
    pub aplicado: bool,
    /// Ruta de la copia de respaldo; solo al aplicar.
    pub respaldo: Option<String>,
    pub fusiones: Vec<MergeGroup>,
    pub renombres: Vec<SkuRename>,
    /// SKU con coma cuya parte inicial no es un código utilizable: no se tocan.
    pub sin_codigo: usize,
}

#[derive(Serialize)]
pub struct ReclassifyChange {
    pub sku: String,
    pub descripcion: String,
    pub tipo_antes: ComponentKind,
    pub tipo_despues: ComponentKind,
    pub subcategoria_antes: Subcategory,
    pub subcategoria_despues: Subcategory,
}

#[derive(Serialize)]
pub struct ReclassifyReport {
    pub aplicado: bool,
    pub respaldo: Option<String>,
    pub total: usize,
    pub cambian_tipo: usize,
    pub cambian_subcategoria: usize,
    pub sin_clasificar: usize,
    /// Con corrección manual de tipo o de especificaciones: se respetaron.
    pub con_correccion_manual: usize,
    /// Las primeras 500, para que la interfaz no pinte miles de renglones.
    pub cambios: Vec<ReclassifyChange>,
}

/// Copia de respaldo junto a la base, antes de un cambio masivo.
fn respaldo(conn: &Connection) -> rusqlite::Result<PathBuf>;

pub fn merge_duplicate_skus(conn: &mut Connection, aplicar: bool) -> rusqlite::Result<MergeReport>;
pub fn reclassify_catalog(conn: &mut Connection, aplicar: bool) -> rusqlite::Result<ReclassifyReport>;
```

**Fusionar.** `respaldo` usa `VACUUM INTO` con la ruta `conn.path()` sin extensión + `.respaldo-<AAAAMMDD-HHMMSS>.db`, antes de abrir la transacción.

1. Candidatos: `SELECT id, sku, description, barcode, overrides FROM products WHERE instr(sku, ',') > 0 ORDER BY sku`.
2. Por cada uno, `split_code(sku)`. Si el resultado es un código no utilizable (`is_codeless`), no se toca y se cuenta en `sin_codigo`.
3. Gemelo: `SELECT id, barcode, overrides FROM products WHERE sku = ?1` con el código limpio.
4. **Sin gemelo → renombrar.** Por cada oferta del SKU viejo, en este orden (las tablas hijas tienen clave foránea inmediata): inserta la oferta con el SKU nuevo (`INSERT OR IGNORE INTO product_offers (…) SELECT` con las columnas explícitas), mueve los hijos (`offer_stock`, `offer_overrides`, `offer_promos`: `UPDATE … SET sku = ?nuevo WHERE sku = ?viejo`), borra la oferta vieja. Al final `UPDATE products SET sku = ?nuevo WHERE id = ?`.
5. **Con gemelo → fusionar.** Conserva el gemelo; el duplicado desaparece:
   - Código de barras: `UPDATE products SET barcode = COALESCE(barcode, ?del_duplicado) WHERE id = ?conservado`.
   - Corrección manual: si el conservado no tiene (`overrides` vacío) y el duplicado sí, se copia. Si los dos tienen, gana la del conservado y `correccion_descartada = true`.
   - Por cada oferta del duplicado: si el conservado no tiene ese proveedor, se mueve con los tres pasos del punto 4 (con `AND supplier = ?`), y con ella su corrección de precio o existencia si el conservado no la tiene; si ya lo tiene, la oferta se borra (los hijos van en cascada).
   - Renglones. Ensambles (clave `(assembly_id, slot, component_id)`):
     ```sql
     UPDATE assembly_items SET quantity = quantity + (
         SELECT quantity FROM assembly_items d
         WHERE d.assembly_id = assembly_items.assembly_id AND d.slot = assembly_items.slot
           AND d.component_id = :dup)
     WHERE component_id = :conservado AND EXISTS (
         SELECT 1 FROM assembly_items d
         WHERE d.assembly_id = assembly_items.assembly_id AND d.slot = assembly_items.slot
           AND d.component_id = :dup);
     DELETE FROM assembly_items WHERE component_id = :dup AND (assembly_id, slot) IN (
         SELECT assembly_id, slot FROM assembly_items WHERE component_id = :conservado);
     UPDATE assembly_items SET component_id = :conservado WHERE component_id = :dup;
     ```
     Lo mismo en `direct_quote_items` con `quote_id` en lugar de `assembly_id, slot`, y en `sale_note_lines` solo el último `UPDATE`. Ninguna de las tres tablas tiene clave foránea a `products` (verifícalo en el DDL: :192-199 y :290-314).
   - `DELETE FROM products WHERE id = :dup` (las ofertas que queden van en cascada).
6. `aplicar = false` solo lee y arma el informe. `aplicar = true`: respaldo, `unchecked_transaction`, todo dentro, commit.

**Reclasificar.**

1. Consulta: `SELECT p.id, p.sku, p.description, p.kind, p.specs, p.subcategory, p.overrides, d.name AS department, (SELECT COUNT(*) FROM product_offers o WHERE o.sku = p.sku AND o.supplier IN ('arroba','cva')) AS de_lista FROM products p JOIN departments d ON d.id = p.department_id ORDER BY p.sku`.
2. Solo los de lista (`de_lista > 0`). El departamento ya normalizado decide la puerta (D-10): si es un ámbito con reglas, `classify_cva(department, description, None, None)`; si no, `classify_by_department(department, description)`. Si en la tarea 6 dejaste `scope_has_rules` privada, hazla `pub`.
3. `kind = kind_of(sub)`, `specs = extract_specs(sub, &description, &sku)`. Si difieren de lo guardado: `UPDATE products SET kind = ?, specs = ?, subcategory = ?, updated_at = datetime('now') WHERE id = ?` y `register_spec_values(conn, &specs)`. **La columna `overrides` no se escribe nunca**: así la corrección manual sigue mandando al cargar.
4. Los de captura manual no se reclasifican; solo reciben la subcategoría propia de su tipo si están vacíos.

**Cableado.**

- `store.rs`: `pub fn merge_duplicate_skus(&mut self, aplicar: bool) -> Result<db::MergeReport, String>` y `pub fn reclassify_catalog(&mut self, aplicar: bool) -> Result<db::ReclassifyReport, String>`; con `aplicar`, llaman `self.reload_catalog()?` al terminar.
- `commands.rs` + `lib.rs`: `merge_duplicate_skus(state, dry_run: bool)` y `reclassify_catalog(state, dry_run: bool)`. El argumento viaja como `dryRun`.

**Pruebas** (`db.rs`; arma productos con `product()` y `upsert_master` / `upsert_offer`, y mira en las pruebas existentes cómo se insertan ensambles y cotizaciones individuales):

- `merge_dry_run_writes_nothing`
- `merge_moves_offers_and_repoints_quote_lines`
- `merge_renames_the_sku_when_there_is_no_twin`
- `merge_keeps_barcode_and_manual_correction`
- `merge_adds_quantities_when_both_are_in_the_same_slot`
- `reclassify_dry_run_writes_nothing`
- `reclassify_uses_department_and_description_and_respects_overrides`
- `maintenance_backup_is_created_next_to_the_database`

**Verificación.** `cargo test`. Ninguna prueba abre la base del usuario.

**Commit.** `feat: fusionar sku duplicados y reclasificar el catálogo desde ajustes`

---

### Tarea 10 — Captura manual: sugerencia y subcategoría protegida

**Qué.** Requisito RF-10, la parte de Rust.

**Cambios.**

1. `commands.rs`:
   ```rust
   /// Lo que sugiere la app al capturar un producto a mano.
   #[derive(Serialize)]
   pub struct ClassificationSuggestion {
       pub subcategory: Subcategory,
       pub kind: ComponentKind,
       pub specs: Specs,
   }

   /// Sugerencia por texto: mismas reglas que una lista sin departamento.
   pub fn suggest(description: &str) -> ClassificationSuggestion { /* classify_text + kind_of + extract_specs */ }

   #[tauri::command(async)]
   pub fn suggest_classification(descripcion: String) -> ClassificationSuggestion {
       suggest(&descripcion)
   }
   ```
   Regístralo en `lib.rs`.
2. `catalog/mod.rs:38-60` (`NewComponentInput`) y `:70-88` (`UpdateComponentInput`): `#[serde(default)] pub subcategory: Option<Subcategory>`.
3. `catalog/mod.rs:165-201` (`add_manual`), decisión D-13: el tipo es el de la subcategoría si lo trae, y si no el del formulario; la subcategoría, la recibida o la propia del tipo:
   ```rust
   let kind = input.subcategory.and_then(Subcategory::kind).unwrap_or(input.kind);
   let subcategory = input.subcategory.unwrap_or_else(|| Subcategory::fallback_for(kind, &input.specs));
   ```
4. `db.rs:1495-1560` (`update_master_manual`): nuevo parámetro `subcategory: Subcategory`, después de `kind`. La rama de lista lee también la columna `subcategory` y guarda `overrides.subcategory = (subcategory != lista).then_some(subcategory)`; la rama de captura manual escribe `subcategory = ?` directo.
5. `store.rs:1482-1587` (`update_component`): pasa `input.subcategory.unwrap_or(existing.subcategory)`.
6. `src/api.ts:45-58` (`NewManualComponent`) y `:63-73` (`UpdateComponentInput`): `subcategory?: string`. En `src/types.ts`: `ClassificationSuggestion { subcategory: string; kind: Kind; specs: Partial<Specs> }`. En `src/api.ts`: `suggestClassification(descripcion)`.

**Pruebas.**

- `commands.rs`: `suggestion_classifies_by_text`: «TECLADO MECANICO PRUEBA TKM-1» → `Keyboards` y `Keyboard`; «CABLE HDMI 2.1 3M» → `Cables` y `Other`.
- `store.rs`: `manual_capture_takes_the_kind_of_its_subcategory` (subcategoría `mice` con tipo `other` en el formulario → tipo `Mouse`).
- `db.rs`: `manual_subcategory_is_protected_as_an_override` (distinta de la lista → queda en `overrides` y la carga la respeta; igual a la lista → no hay corrección) y `update_component_keeps_the_subcategory_when_not_sent`.

**Verificación.** `cargo test`, `npm run build`.

**Commit.** `feat: la captura manual sugiere subcategoría, tipo y especificaciones`

---

### Tarea 11 — Interfaz: catálogo, selectores, formulario y Ajustes

**Qué.** Requisito RF-11. Sin cambios en Rust; `cargo test` debe seguir igual.

**(a) Catálogo, `src/views/catalog.ts`.**

- `CatalogState` (:8-12): `filterCategory`, `filterSubcategory` y `taxonomy: TaxonomyEntry[]`. Al crear la vista pide `api.catalogTaxonomy().catch(() => [])` y repinta la barra cuando resuelva.
- Dos `select.input` después de la búsqueda: «Todas las categorías» + las 16; «Todas» + las subcategorías de la categoría elegida, o las 123 en `optgroup` por categoría si no hay categoría elegida.
- `filtered()` (:76-92): los tipo «otro» solo se ocultan cuando **no hay** filtro de tipo, ni de categoría, ni de subcategoría, ni texto. Categoría y subcategoría comparan `c.subcategory`.
- Renglón (:134): se conserva la ficha del tipo; en la línea `.sub` va la etiqueta de la subcategoría antes del SKU. Código desconocido o `unclassified` → «Sin clasificar».

**(b) Selector de ensamble, `src/views/assembly.ts`.**

- Slots de equipo: después de la marca (:140-150), un `select` de subcategoría con `optgroup` por categoría, solo las que tienen tipo entre `slot.kinds`; primera opción «Todas». Se aplica en `drawList` (:232-269).
- Extras (:153-163): el filtro por tipo (`kindSel`, `kindFilter`) se sustituye por categoría y subcategoría (D-14).

**(c) Formulario, `src/views/product_form.ts`.**

- Después del tipo (:216-218), un `select` de subcategoría con `optgroup`. Valor inicial: la del producto, o `unclassified` en alta. Al elegir una con tipo de ensamble se fija ese tipo y se repintan las especificaciones con el mecanismo que ya usa el formulario (`specInputsFor`, :68-189).
- Sugerencia: en la entrada de la descripción, con retardo de 300 ms y a partir de 6 caracteres, `api.suggestClassification`. Se aplica así:
  - sin `fixedKinds`: fija subcategoría y tipo, y llena las especificaciones que estén vacías;
  - con `fixedKinds`: solo si el tipo de la sugerencia está entre los admitidos, o si la sugerencia no trae tipo (entonces solo la subcategoría);
  - en cualquier otro caso no toca nada.
- Edición: si `initial.overrides?.subcategory != null`, candado y título «Subcategoría corregida a mano» (mismo estilo que `spec-lock-label`).
- Al guardar (:404 y :413): `subcategory: subcategorySel.value` en las dos ramas.

**(d) Ajustes, `src/views/settings.ts`.** Un `<details class="card card-fold">` después del de JSON (:347-353): «Avanzado: mantenimiento del catálogo», con dos bloques de la misma forma: título, una línea de explicación, `Simular`, zona de informe y `Aplicar` (deshabilitado hasta que haya una simulación en esta sesión). Al aplicar, recarga la lista compartida como lo hace el botón de importar Excel.

- «Fusionar SKU duplicados»: «Los SKU de CVA con coma se unifican con su producto. Simular no cambia nada; al aplicar se hace una copia de respaldo.» Informe: `N fusiones · M SKU renombrados · respaldo: <ruta>` y una tabla con las primeras 50 (`SKU que queda`, `SKU duplicado`, `ofertas movidas`, `ofertas descartadas`), con aviso cuando haya `correccion_descartada`.
- «Reclasificar catálogo»: «Vuelve a clasificar los productos de lista con la taxonomía. Las correcciones manuales se respetan.» Informe: `N productos · X cambian de tipo · Y de subcategoría · Z sin clasificar` y las primeras 50 (`SKU`, `antes → después`).

**(e) Tipos y llamadas.** En `src/types.ts`:

```ts
export interface MergeGroup {
  sku: string; sku_duplicado: string; descripcion: string;
  ofertas_movidas: string[]; ofertas_descartadas: string[]; correccion_descartada: boolean;
}
export interface MergeReport {
  aplicado: boolean; respaldo: string | null; fusiones: MergeGroup[];
  renombres: { sku: string; sku_anterior: string; descripcion: string }[]; sin_codigo: number;
}
export interface ReclassifyChange {
  sku: string; descripcion: string; tipo_antes: Kind; tipo_despues: Kind;
  subcategoria_antes: string; subcategoria_despues: string;
}
export interface ReclassifyReport {
  aplicado: boolean; respaldo: string | null; total: number; cambian_tipo: number;
  cambian_subcategoria: number; sin_clasificar: number; con_correccion_manual: number;
  cambios: ReclassifyChange[];
}
```

En `src/api.ts`: `mergeDuplicateSkus(dryRun)`, `reclassifyCatalog(dryRun)`, `suggestClassification(descripcion)`, con las claves en camelCase (`dryRun`, `descripcion`).

**(f) Mock, `src/mock.ts`**: responde `suggest_classification`, `merge_duplicate_skus` y `reclassify_catalog` con datos del propio mock.

**Verificación.** `npm run build`; el auditor de argumentos en 0 discrepancias y sin llamadas con spread; `cargo test` sin cambios. Humo en navegador con el mock: los cuatro apartados (a) a (d).

**Commit.** `feat: el catálogo y los selectores se navegan por categoría y subcategoría`

---

### Tarea 12 — Documentación

**Cambios** en `README.md`:

1. Tabla de proveedores (:83-84): la fila de CVA menciona el SKU sin coma, el código de barras y la clave.
2. :101 (lo no-ensamble se importa como «otro»): pasa a describir la taxonomía.
3. :144-147 (venta individual de CVA): suma de todos los almacenes; ensamble = disponible + CD México + Retail CDMX.
4. Sección nueva «Taxonomía del catálogo», junto a la de proveedores: 16 categorías y 123 subcategorías; el texto manda y el grupo acota; una regla por lista (grupo en CVA, departamento en arroba); CVA manda si el SKU está en ambas; las correcciones manuales se respetan; «Fusionar SKU duplicados» y «Reclasificar catálogo» en Ajustes → Avanzado.

**Verificación.** `cargo test` y `npm run build` siguen en verde (no cambia código).

**Commit.** `docs: documenta la taxonomía, la identidad del sku y la existencia de cva`

---

## 4. Checklist de smoke de escritorio (para el usuario)

Lo hace el usuario al terminar las 12 tareas. **Antes de abrir la versión nueva**, copiar `~/Library/Application Support/com.harunoyukki.generador-presupuestos/presupuestos.db` a un lugar seguro: la app migra a v14 al arrancar.

1. **Arranque.** La app abre sin error y el catálogo carga.
2. **Catálogo.** Aparecen los filtros «Categoría» y «Subcategoría». Elegir «Impresión y digitalización» lista sus productos aunque no sean de ensamble. Sin filtros sigue mostrando solo lo armable.
3. **Fusionar.** Ajustes → Avanzado → «Fusionar SKU duplicados» → **Simular**: del orden de 166 fusiones y 49 SKU renombrados. **Aplicar**: aviso con la ruta del respaldo, y el archivo existe junto a la base. Volver a simular: 0.
4. **Reclasificar.** «Reclasificar catálogo» → **Simular**: del orden de 1,400 cambios de tipo. **Aplicar**. En Catálogo → subcategoría «Sin clasificar» quedan alrededor de 3.
5. **La tarjeta que motivó todo.** Buscar `PRIME Z890M-PLUS WIFI`: debe quedar en Tarjetas madre. Si sale «Sin clasificar», anótalo: es un caso para la tabla de reglas.
6. **Extras y carrito en escritorio.** En una cotización → Extras → categoría «Accesorios de cómputo»: aparecen cables y USB, que antes no salían. En venta individual, buscar «CABLE»: hay resultados.
7. **Existencia de CVA.** Un producto de CVA muestra `Disp · Disp CD · CDM · Retail CDMX`, y «Ensamble» suma los tres.
8. **Alta PCH sobre SKU existente.** Capturar con proveedor PCH un SKU que ya exista, con precio y existencia: la oferta de PCH se ve en el renglón del catálogo sin reiniciar.
9. **Nota de venta.** Emitir una nota desde una cotización: la cotización queda ligada a su nota.
10. **Actualizar (de 19:01 a 08:59).** En una cotización con productos de CVA que tenían SKU con coma, «Actualizar» los encuentra.
11. **Importar CVA completo (noche).** El informe trae los omitidos. No aparecen productos nuevos con coma en el SKU. Un producto que antes tenía coma muestra su código de barras.
12. **Captura manual.** Al escribir «TECLADO MECANICO …» el formulario sugiere Teclados y tipo teclado, y se puede cambiar antes de guardar.
13. **Corrección protegida.** Editar un producto de lista y cambiarle la subcategoría: queda el candado. Importar arroba: la subcategoría sigue siendo la tuya.
14. **Consola.** Sin errores en la consola del desarrollador durante los puntos anteriores.

Orden recomendado la primera vez: **fusionar (3) antes de la siguiente importación de CVA (11)**, para que no vuelvan a duplicarse los SKU con coma.

---

## 5. Hallazgos fuera de alcance (no tocar en este plan)

- **Resto de `plan-fase-1-cva-y-ux.md`:** horario del feed, no abortar al primer SKU con error, asistente «Actualizar», consultas fuera del candado global, accesibilidad, errores visibles. Su tarea A2 queda cubierta aquí.
- **Tarjeta madre sin DDR:** extraerlo empezaría a validar combinaciones que hoy pasan.
- **Catálogo cortado a 400 renglones**, con el aviso al final de la tabla.
- **`find_by_sku` distingue mayúsculas:** un SKU escrito distinto en arroba y en CVA son dos productos.
- **El Excel de CVA:** se mantiene como vía; no se decide si deja de usarse.
- **PCH:** qué campo es el SKU definitivo más allá de copiarlo de su página, y qué pasa si PCH y arroba comparten un SKU con descripciones distintas.
- **Respaldos:** no hay limpieza automática; los borra el usuario.
- **«Solo CD»** pasa a significar «sin existencia para ensamble», porque ya no se calcula sobre Disp CD.

