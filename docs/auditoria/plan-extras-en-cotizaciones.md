# Plan de implementación — Extras en las cotizaciones (cualquier producto del catálogo)

> **Documento de ejecución para un agente de IA.** Cada tarea dice qué tocar, qué pruebas agregar y cuándo pasar a la siguiente. Se ejecuta en orden. Al cerrar cada tarea: `cargo test` + `npm run build` en verde, commit y push.
>
> **Línea base:** commit `49b7efe` (rama `main`) · esquema SQLite v13 (**sin migración**) · 119 pruebas en `cargo test` (confirmarlo en la primera corrida). Las ubicaciones `archivo:línea` están tomadas en ese commit.
> **Qué se pide:** que a una cotización de ensamble (preensamble o personalizado) se le puedan agregar **extras**, y que un extra pueda ser **cualquier producto del catálogo general**: incluidos los que hoy no entran en ningún slot (tipo «otro»: cámaras, cables, memorias USB…), las memorias SODIMM y los artículos que no se pueden ensamblar.
> **Qué no cambia:** el flujo de ventas individuales (Carrito → Cotización → Nota) ya acepta cualquier producto y no se toca.
> **Compatibilidad:** independiente de `docs/auditoria/plan-fase-1-cva-y-ux.md`. Si ese plan ya se ejecutó, la línea base se mueve; este no toca el asistente «Actualizar», el borrado de cotizaciones ni el Catálogo, así que no chocan.

---

## 0. Reglas de operación

1. **Grafo primero.** Ubicar cada módulo con `graphify query "..."` sobre `graphify-out/graph.json`. `grep` solo para verificaciones puntuales.
2. **Compilar una vez por tarea, al final.** `cd src-tauri && cargo test` y `npm run build`. Con rojo no se avanza.
3. **Un commit por tarea** y push inmediato. Mensajes estilo senior: `feat:` / `fix:` / `docs:` más una frase corta en minúsculas.
4. **Sin cambios de comportamiento no pedidos.** Este plan no agrega ni renombra comandos de `src/api.ts`. No tocar `styles.css` (los extras reutilizan las clases de slot y de chip que ya existen) ni las vistas de ventas individuales.
5. **Prueba obligatoria por regla nueva.** Cada regla de la sección 2 tiene al menos una prueba que la fija.
6. **No tocar la base del usuario.** No abrir ni modificar `presupuestos.db`. Las pruebas usan la semilla sintética `SEED` de `store.rs` y no hacen peticiones de red.
7. **Las reglas de negocio ya están decididas** (sección 2). Detenerse y preguntar solo si algo de ahí no se puede cumplir.
8. **Smoke de escritorio lo hace el usuario** al final (sección 4).

```bash
cd src-tauri && cargo test      # 119 passed en 49b7efe; debe seguir en 0 failed
cd .. && npm run build          # tsc + vite build
git rev-parse --short HEAD
```

**Trampas conocidas del proyecto:**
- `el()` exige objeto de atributos (`{}`), no `null`; acepta hijos `null`.
- tsc marca como error los imports que queden sin uso.
- Los argumentos de comandos Tauri van en camelCase desde JS (`assemblyId`).
- `SLOTS` (`src/meta.ts`) debe quedar en el **mismo orden** que el enum `Slot` de Rust: de eso depende `ubicarRenglones` (tarea 5).

---

## 1. Resumen de tareas

| # | Tarea | Tipo | Riesgo | Archivos principales |
|---|---|---|---|---|
| 1 | Dominio: slot «extra», regla de existencia y orden estable | Feature | Bajo | `src-tauri/src/domain/assembly.rs` |
| 2 | Estado: alta de extras, informe de agotados y persistencia | Feature | Medio | `src-tauri/src/store.rs` |
| 3 | Paridad en el mock del navegador | Feature | Bajo | `src/mock.ts` |
| 4 | Sección «Extras» y selector de todo el catálogo | Feature / UX | Medio | `src/types.ts`, `src/meta.ts`, `src/views/assembly.ts`, `src/views/product_form.ts` |
| 5 | Hoja de cotización y nota de venta | Feature | Medio | `src/views/quote.ts`, `src/views/sale.ts`, `src/main.ts` |
| 6 | Cierre: documentación y grafo | Docs | — | `README.md`, `docs/esquema.mmd` |

**Orden:** 1 → 2 → 3 → 4 → 5 → 6. Cada tarea compila y deja la app usable por sí sola (antes de la tarea 4 la interfaz simplemente no muestra la sección «Extras»).

---

## 2. Decisiones ya tomadas (no re-abrir)

| # | Decisión | Valor |
|---|---|---|
| A | Dónde vive un extra | Es una partida más del ensamble en un slot propio, `extra` (`Slot::Extra`), último del enum. Se guarda en `assembly_items.slot = 'extra'`: la columna es texto y la clave `(assembly_id, slot, component_id)` ya lo admite, así que **no hay migración**. Todo lo que hoy recorre las partidas —costo, ganancias, precio cargado, validación, «Actualizar», informe de agotados, duplicado— lo toma sin cambios. |
| B | Qué se puede agregar | Cualquier producto cargado en la app, de cualquier tipo: incluidos «otro», las SODIMM y lo que no se puede ensamblar. Un mismo producto puede estar en su slot y también como extra (p. ej. un segundo monitor igual): van en distinto slot. |
| C | Existencia | Un extra **no se arma: se vende**. Rige la regla de la venta individual (`stock_individual_total`), no la de ensamble. No se pide más de lo vendible; reducir o quitar siempre se permite; pasarse es error `out_of_stock` y bloquea confirmar y vender, igual que el resto. |
| D | Proveedor y precio | Un extra siempre usa la **mejor oferta** (sin elegir proveedor). Precio: las mismas reglas que cualquier renglón (costo + ganancia % + IVA). El precio objetivo reparte su diferencia también entre los extras; la comisión de meses sin intereses y el redondeo a la centena los incluyen. |
| E | Mínimos y compatibilidad | Los extras no cuentan para los mínimos ni disparan las reglas de compatibilidad (socket, DDR, gabinete, fuente, enfriamiento). Un ensamble sigue necesitando sus piezas: solo con extras no se confirma. |
| F | Lugar en la hoja | Al final de la tabla de componentes, después de las piezas del equipo y **antes** de la fila fija «Sistema operativo · Windows 11 Pro · Incluido». «Tipo» = el tipo del producto; los de tipo «otro» se imprimen como «Producto». |
| G | Windows | Un extra que sea una edición de Windows también suprime la fila fija de Windows (misma regla que el slot Software). |
| H | Nota de venta | Un renglón por unidad, como siempre, y el importe de contado o a meses aplica igual. El número de serie de un extra es **opcional**; en las piezas del equipo sigue siendo obligatorio. |
| I | Orden de alta | Los extras conservan su orden de alta al cambiar la cantidad. Hoy `Assembly::set_quantity` reconstruye la partida y la manda al final; se corrige en el dominio (tarea 1) y beneficia a todos los slots con varias partidas. |
| J | Usado y duplicado | La marca USADO por partida y su garantía de 6 meses aplican a los extras. «Generar personalizado desde este preensamble» copia los extras. |

---

## 3. Tareas detalladas

### Tarea 1 — Dominio: slot «extra», regla de existencia y orden estable

**Archivo:** `src-tauri/src/domain/assembly.rs` (dominio puro, sin base de datos).

**Cambios:**

1. Enum `Slot` (L23-39): añadir `Extra` como **última** variante, después de `Software`. El orden del enum es el orden de la hoja: `compute_profit` (`domain/profit.rs:132`) y `compute_cost` (`domain/cost.rs:42`) recorren `assembly.slots.values()` de un `BTreeMap<Slot, _>`, así que los extras salen al final sin tocarlos.
2. `label()` (L42-57): `Slot::Extra => "Extras"`.
3. `multiple_allowed()` (L61-72): agregar `| Slot::Extra` a la lista.
4. `accepts()` (L75-95): `Slot::Extra => true`.
5. `ALL` (L101-115): pasa a `[Slot; 14]` con `Slot::Extra` al final. Con eso `Assembly::new` le crea su lista vacía y `validate` lo revisa.
6. `slot_key()` (L731-747): `Slot::Extra => "extra"`.
7. Función nueva junto a `is_laptop_ram` (L365):
   ```rust
   /// Existencia que rige una partida. Los extras no se arman: se venden con
   /// la regla de la venta individual (cualquier sucursal con existencia). Lo
   /// demás, con la de ensamble (oferta fijada o suma de ofertas).
   pub fn stock_for_slot(c: &Component, slot: Slot, supplier: Option<&str>) -> u32 {
       match slot {
           Slot::Extra => c.stock_individual_total,
           _ => c.stock_for_assembly(supplier),
       }
   }
   ```
8. `set_quantity` (L263-300):
   - La regla SODIMM solo aplica a los slots de equipo: `if slot != Slot::Extra && is_laptop_ram(component)`.
   - Actualizar la partida EN SU LUGAR (decisión I), reemplazando el `retain` + `push` por:
     ```rust
           let items = self.slots.entry(slot).or_default();
           match items.iter_mut().find(|i| i.component_id == component_id) {
               // En su lugar: cambiar la cantidad no recorre la partida al
               // final (los extras salen en la hoja en su orden de alta).
               Some(it) if quantity > 0 => {
                   it.quantity = quantity;
                   it.supplier = supplier;
               }
               Some(_) => items.retain(|i| i.component_id != component_id),
               None if quantity > 0 => items.push(AssemblyItem {
                   component_id,
                   quantity,
                   supplier,
                   used,
               }),
               None => {}
           }
           self.touch();
           Ok(())
     ```
   - El cálculo previo de `used` (se conserva la marca de la partida) queda como está. Actualizar el comentario de la función: la regla SODIMM es para los slots de equipo.
9. `validate` (L453-549), dentro de `for &slot in Slot::ALL.iter()`:
   - El brazo SODIMM (L473) pasa a `Some(c) if slot != Slot::Extra && is_laptop_ram(c)`.
   - El bloque de existencia (L491-504) pasa a:
     ```rust
               if let Some(c) = catalog.get_component(&item.component_id) {
                   let disponible = stock_for_slot(c, slot, item.supplier.as_deref());
                   if item.quantity > disponible {
                       let regla = if slot == Slot::Extra { "venta" } else { "ensamble" };
                       issues.push(ValidationIssue::error(
                           "out_of_stock",
                           format!(
                               "Sin existencia para {regla}: \"{}\" (pedido {}, disponible {}).",
                               short(&c.description),
                               item.quantity,
                               disponible
                           ),
                       ));
                   }
               }
     ```
     El texto de ensamble queda idéntico al de hoy y el código sigue siendo `out_of_stock` (`record_sale_note`, `store.rs:1213`, filtra por ese código).
10. Documentación del módulo (L1-12): agregar la viñeta «Extras: slot `extra` opcional que acepta cualquier producto del catálogo; no interviene en estas reglas».

**No hace falta tocar:** `validate_compatibility`, `psu_coverage`, `cooling_coverage` (leen slots concretos) ni `AssemblyError`.

**Pruebas a añadir en `mod tests`** (helpers existentes: `comp(id, kind, specs)` L769, `FakeCatalog` L795, `full_setup(cooler, psu)` L806):

- `extra_slot_is_last_accepts_every_kind_and_round_trips`: `Slot::ALL.len() == 14`, `Slot::ALL.last() == Some(&Slot::Extra)`, `Slot::Extra.multiple_allowed()`, `Slot::Extra.accepts(kind)` para los 16 `ComponentKind`, `serde_json::to_value(Slot::Extra) == json!("extra")` y `Slot::parse("extra") == Some(Slot::Extra)`.
- `sodimm_rule_applies_to_equipment_slots_but_not_to_extras`: una RAM con `ram_form: Some("SODIMM")` se rechaza en `Slot::Ram` (`Err(AssemblyError::SodimmNotForDesktop)`) y entra en `Slot::Extra`.
- `extras_do_not_replace_the_minimums`: un ensamble con un solo extra es inválido y reporta `missing_cpu`, `missing_motherboard`, `missing_ram`, `missing_storage` y `missing_case`.
- `extra_stock_follows_the_individual_rule_and_never_triggers_compatibility`:
  ```rust
  let (mut cat, mut asm) = full_setup(Some(true), true);
  assert!(validate(&asm, &cat).is_valid);
  // La tarjeta madre del setup declara socket AM4.
  let mobo_id = asm.items(Slot::Motherboard)[0].component_id;
  cat.map.get_mut(&mobo_id).unwrap().specs.socket = Some("AM4".into());

  // Un accesorio que no se puede ensamblar pero sí vender.
  let mut acc = comp(Uuid::new_v4(), ComponentKind::Other, Specs::default());
  acc.stock_ensamble_total = 0;
  acc.stock_individual_total = 3;
  asm.set_quantity(Slot::Extra, &acc, 3, None).unwrap();
  cat.map.insert(acc.id, acc);

  // Un segundo procesador con otro socket como extra: no es pieza del equipo.
  let mut otro_cpu = comp(Uuid::new_v4(), ComponentKind::Cpu, Specs::default());
  otro_cpu.specs.socket = Some("LGA1700".into());
  asm.set_quantity(Slot::Extra, &otro_cpu, 1, None).unwrap();
  cat.map.insert(otro_cpu.id, otro_cpu);

  let report = validate(&asm, &cat);
  assert!(report.is_valid, "{:?}", report.issues);

  // Pedir más de lo vendible es error de existencia, con la regla de venta.
  asm.set_quantity(Slot::Extra, &acc, 4, None).unwrap();
  let report = validate(&asm, &cat);
  let err = report.issues.iter().find(|i| i.code == "out_of_stock").unwrap();
  assert!(err.message.contains("Sin existencia para venta"), "{}", err.message);
  assert!(!report.is_valid);
  ```
- `set_quantity_keeps_each_item_in_place`: tres extras A, B, C en ese orden; subir la cantidad de A deja el orden A, B, C; quitar B deja A, C; volver a agregar B lo pone al final (A, C, B).

**Verificación:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
```
**Commit:** `feat: slot «extra» en el dominio con la regla de existencia de venta individual`

---

### Tarea 2 — Estado: alta de extras, informe de agotados y persistencia

**Archivo:** `src-tauri/src/store.rs`.

**Cambios:**

1. `set_assembly_item` (L1290-1335), bloque de existencia (L1316-1324):
   ```rust
           if quantity > actual {
               let disponible = assembly::stock_for_slot(&component, slot, supplier.as_deref());
               if quantity > disponible {
                   return Err(if slot == Slot::Extra {
                       format!(
                           "Sin inventario suficiente: {} (pedido {}, disponible {}).",
                           component.sku, quantity, disponible
                       )
                   } else {
                       format!(
                           "Sin existencia para ensamble: {} (pedido {}, disponible {}).",
                           component.sku, quantity, disponible
                       )
                   });
               }
           }
   ```
   Lo demás no cambia: una partida nueva de un producto dado de alta como USADO nace marcada también en extras.
2. `LiveItem` (L112-117): campo nuevo `extra: bool`.
3. `snapshot_live_items` (L507-538): `available_before` se calcula con `assembly::stock_for_slot(c, slot, item.supplier.as_deref())` y cada `LiveItem` lleva `extra: slot == Slot::Extra`.
4. `out_of_stock_report` (L543-575), cálculo de `available_after` (L547-549):
   ```rust
               let available_after = comp
                   .map(|c| {
                       if li.extra {
                           c.stock_individual_total
                       } else {
                           c.stock_for_assembly(li.supplier.as_deref())
                       }
                   })
                   .unwrap_or(0);
   ```

**Sin cambios necesarios (verificarlo, no reescribir):** `assembly_cva_skus` (L821, recorre `Slot::ALL`: los extras con oferta CVA entran en «Actualizar»), `duplicate_assembly` (L756, clona el ensamble completo), `record_sale_note` (L1189, ya bloquea con cualquier `out_of_stock`), `remove_manual_component` (cuenta usos por `component_id`, extras incluidos), `summarize` (`commands.rs:290`, `item_count` suma todas las partidas), `upsert_assembly` y `load_assemblies` (`db.rs:1701` y `1760`, el slot se serializa con serde).

**Pruebas a añadir en `mod tests`** (semilla sintética `SEED` L1668, helpers `temp_dir` L1732 y `first_of` L1738):

- Helper nuevo `complete_assembly(state: &mut AppState) -> Uuid` que repite lo que hace `full_assembly_flow_with_real_seed` (L1757-1783): llena los seis slots con `first_of`, agrega enfriamiento si el reporte no es válido y devuelve el id. **No modificar esa prueba existente**; el helper es para las nuevas.
- `extras_persist_and_reach_every_report`:
  ```rust
  let dir = temp_dir();
  let mut state = AppState::load(Some(SEED), dir.clone());
  let asm = complete_assembly(&mut state);
  let rate = state.rate();
  let sin_extras = crate::domain::profit::compute_profit(
      state.assembly(asm).unwrap(), state.catalog(), &rate, rust_decimal_macros::dec!(10));
  let costo_antes = crate::domain::cost::compute_cost(
      state.assembly(asm).unwrap(), state.catalog(), &rate).subtotal.amount;

  let extra = state.find_by_sku("ENF-LQ-240").unwrap(); // 5 de existencia
  // Más de lo vendible se rechaza con el aviso de venta.
  assert!(state.set_assembly_item(asm, Slot::Extra, extra.id, 6, None)
      .unwrap_err().contains("disponible 5"));
  state.set_assembly_item(asm, Slot::Extra, extra.id, 2, None).unwrap();
  assert!(state.validate(asm).unwrap().is_valid);

  // Costo y ganancias lo incluyen, como ÚLTIMO renglón.
  let report = crate::domain::profit::compute_profit(
      state.assembly(asm).unwrap(), state.catalog(), &rate, rust_decimal_macros::dec!(10));
  assert_eq!(report.lines.len(), sin_extras.lines.len() + 1);
  assert_eq!(report.lines.last().unwrap().sku, "ENF-LQ-240");
  assert_eq!(report.lines.last().unwrap().quantity, 2);
  let costo = crate::domain::cost::compute_cost(
      state.assembly(asm).unwrap(), state.catalog(), &rate).subtotal.amount;
  assert!(costo > costo_antes);

  // Se confirma, se guarda en su propia fila y sobrevive a recargar.
  state.confirm_assembly(asm).unwrap();
  let fila: String = state.db().query_row(
      "SELECT slot FROM assembly_items WHERE assembly_id = ?1 AND component_id = ?2",
      rusqlite::params![asm.to_string(), extra.id.to_string()],
      |r| r.get(0)).unwrap();
  assert_eq!(fila, "extra");
  let mut reloaded = AppState::load(Some(SEED), dir.clone());
  assert_eq!(reloaded.assembly(asm).unwrap().total_quantity(Slot::Extra), 2);
  // El personalizado generado desde una plantilla hereda los extras.
  assert_eq!(reloaded.duplicate_assembly(asm).unwrap().total_quantity(Slot::Extra), 2);
  let _ = std::fs::remove_dir_all(dir);
  ```
- `extras_follow_the_individual_stock_rule`: const propio `SOLO_VENTA_XML`, con la misma estructura que el item `MEM-USB` de `cva_feed::SAMPLE_FEED` (`cva_feed.rs:646-656`) pero con `<codigo_fabricante>ACC-SOLO-GDL</codigo_fabricante>` y **solo** `<VENTAS_GUADALAJARA>7</VENTAS_GUADALAJARA>` como sucursal. Guadalajara no surte ensambles, así que el producto queda con `stock_ensamble_total == 0` y `stock_individual_total == 7` (regla de `db.rs:1205-1207`).
  ```rust
  let importar = |state: &mut AppState, xml: &str| {
      let items = crate::cva_feed::parse_xml(xml).unwrap();
      let components: Vec<crate::domain::component::Component> = items.iter()
          .map(|i| crate::cva_feed::to_parsed_product(i).unwrap().into_component())
          .collect();
      state.apply_import(components, None, "2026-12-04".into(),
          "Feed XML CVA (prueba)".into(), None, None).unwrap();
  };
  importar(&mut state, SOLO_VENTA_XML);
  let acc = state.find_by_sku("ACC-SOLO-GDL").unwrap();
  assert_eq!(acc.kind, ComponentKind::Other);
  assert_eq!(acc.stock_ensamble_total, 0);
  assert_eq!(acc.stock_individual_total, 7);
  let asm = complete_assembly(&mut state);

  // Entra como extra con la existencia de venta; a un slot de equipo no.
  state.set_assembly_item(asm, Slot::Extra, acc.id, 3, None).unwrap();
  assert!(state.set_assembly_item(asm, Slot::Ram, acc.id, 1, None).is_err());
  assert!(state.validate(asm).unwrap().is_valid);
  assert!(state.assembly_cva_skus(asm).contains(&"ACC-SOLO-GDL".to_string()));

  // Con existencia suficiente no se reporta, aunque no se pueda ensamblar.
  let before = state.snapshot_live_items();
  assert!(before.iter().any(|li| li.component_id == acc.id && li.extra));
  assert!(state.out_of_stock_report(&before).is_empty());

  // La lista baja a 2: el extra queda por debajo de lo pedido…
  importar(&mut state, &SOLO_VENTA_XML.replace(">7<", ">2<"));
  let report = state.out_of_stock_report(&before);
  assert_eq!(report.len(), 1);
  assert_eq!(report[0].sku, "ACC-SOLO-GDL");
  assert_eq!(report[0].stock_after, 2);
  // …y bloquea la nota de venta hasta reducirlo.
  let nota = |n: String, id: Uuid| crate::domain::sale::SaleNoteRecord {
      number: n, quote_number: None, assembly_id: Some(id),
      direct_quote_id: None, created_at: chrono::Utc::now(), lines: vec![],
  };
  let err = state.record_sale_note(nota(state.next_sale_note_number(), asm)).unwrap_err();
  assert!(err.contains("sin existencia"), "{err}");
  state.set_assembly_item(asm, Slot::Extra, acc.id, 2, None).unwrap();
  state.record_sale_note(nota(state.next_sale_note_number(), asm)).unwrap();
  let _ = std::fs::remove_dir_all(dir);
  ```
  Si el parseo del XML mínimo exige alguna etiqueta más, copiarla del item `MEM-USB` de `SAMPLE_FEED`.

**Verificación:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
```
**Commit:** `feat: los extras se guardan, se confirman y entran al informe de agotados`

---

### Tarea 3 — Paridad en el mock del navegador

**Archivo:** `src/mock.ts` (réplica de las reglas del backend para probar sin Tauri).

**Cambios:**

1. `SLOT_KINDS` (L511-525): agregar `extra: TODOS_LOS_TIPOS`, con una constante nueva que liste los 16 tipos (`'cpu'` … `'software'`, `'other'`). Con eso `computeProfit` (L578), `computeCost` (L656), `summarize` (L507) y el bloque de existencia de `validate` (L693-706), que recorren todos los slots, ya cubren los extras.
2. `set_assembly_item` (L1024-1055): la regla SODIMM (L1034-1036) solo cuando `slot !== 'extra'`.
3. `validate` (L685-793): el bucle de SODIMM y usados (L774-790) pasa a recorrer `Object.entries(a.slots)` y salta el chequeo SODIMM cuando `slot === 'extra'`; el aviso de producto usado se conserva para los extras.
4. El mock maneja una sola existencia por producto (`stock_ensamble_total` y `stock_individual_total` son iguales), así que la diferencia de regla no se puede observar en el navegador: basta con que el código siga la misma rama.

**Verificación:** `npm run build`. La paridad se comprueba en el navegador al cerrar la tarea 4, cuando ya existe la sección «Extras» que la ejercita.

**Commit:** `feat: el mock del navegador acepta extras`

---

### Tarea 4 — Sección «Extras» y selector de todo el catálogo

**Archivos:** `src/types.ts`, `src/meta.ts`, `src/views/assembly.ts`, `src/views/product_form.ts`.

**Cambios:**

1. **`src/types.ts`**: agregar `| 'extra'` a `SlotId` (L21-34).
2. **`src/meta.ts`**:
   - `SlotMeta` (L41-51) gana `stock: 'ensamble' | 'individual'`. Los 13 slots actuales llevan `stock: 'ensamble'`; al final de `SLOTS` (L53-74) se agrega:
     ```ts
       {
         id: 'extra',
         label: 'Extras',
         required: false,
         multiple: true,
         kinds: [...PICKABLE_KINDS, 'other'],
         stock: 'individual',
         note: 'cualquier producto del catálogo (accesorios, periféricos, consumibles…); va en la hoja y en la nota de venta',
       },
     ```
   - Helpers nuevos al final del archivo (los usa la tarea 5):
     ```ts
     /** Slot y partida de cada renglón de un reporte del ensamble. El backend
      *  emite los renglones en el orden de las partidas (slots en el orden de
      *  SLOTS y, dentro de cada uno, orden de alta) y omite las que ya no están
      *  en el catálogo: por eso el cursor solo avanza. Así un mismo producto en
      *  dos slots (un monitor y el mismo monitor como extra) cae en su lugar. */
     export function ubicarRenglones(
       asm: Pick<Assembly, 'slots'>,
       componentIds: string[],
     ): { slot: SlotId; item?: AssemblyItem }[] {
       const cola = SLOTS.flatMap((s) =>
         (asm.slots[s.id] ?? []).map((item) => ({ slot: s.id, item })));
       let cursor = 0;
       return componentIds.map((id) => {
         while (cursor < cola.length && cola[cursor].item.component_id !== id) cursor++;
         return cola[cursor++] ?? { slot: 'other' as SlotId };
       });
     }
     ```
     Importar `Assembly` y `AssemblyItem` como tipos.
3. **`src/views/product_form.ts`**: `KIND_LABELS` (L30-46) gana `other: 'Otro'`. En L210, el listado por defecto queda `opts.fixedKinds ?? Object.keys(KIND_LABELS).filter((k) => k !== 'other')`, para que el alta manual del Catálogo siga ofreciendo los mismos tipos que hoy.
4. **`src/views/assembly.ts`** (la sección sale sola: `render()` recorre `SLOTS` en L1121 y el asistente «Actualizar» en L695):
   - `availableFor` (L114-119) gana el parámetro `rule: SlotMeta['stock']`; con `'individual'` devuelve `c.stock_individual_total`. Actualizar sus dos llamadas: `choose()` (L197) y `renderSlot()` (L438).
   - `openPicker(slot)` (L124-425), con `const esExtra = slot.id === 'extra'`:
     - `comps` (L146-149): el filtro SODIMM solo cuando no es extra.
     - `blockedForAssembly` (L157-161): con `slot.stock === 'individual'` devuelve `'stock'` si `c.stock_individual_total <= 0` (sin la regla de solo-CD); si no, lo de hoy.
     - Modo reemplazo (L171): solo cuando no es extra (`current && !esExtra`).
     - Filtro por tipo, solo para extras (la lista abarca todo el catálogo): un `select` «Todos los tipos» + `slot.kinds.map((k) => el('option', { value: k }, kindLabel(k)))`, con estado `kindFilter` que se aplica en `drawList()` (L205) junto a marca y texto y regresa a la página 1. Va en la barra de marca (L420), con la etiqueta «Tipo:».
     - `rowFor` (L289-360): con extras, `others` (L293) y `offerLines` (L296) quedan vacíos (siempre mejor oferta: sin «Ver otros proveedores»). El renglón dice `disponible venta: N` en vez de `disponible ensamble: N` (L322), y el botón del lado dice `En extras (n)` (L336).
     - Placeholder de búsqueda (L127): «Buscar en todo el catálogo…».
     - Alta desde el selector (L398-413): el botón dice «Agregar producto nuevo»; `openProductForm` recibe `fixedKinds: slot.kinds`, `defaultKind: 'other'` y, al guardar, `api.setAssemblyItem(current.id, slot.id, dto.id, 1)` **sin** proveedor.
     - Título del diálogo (L416-417): «Agregar extra».
   - `renderSlot(slot)` (L430-557):
     - Cada partida de extra lleva su chip de tipo al inicio de la línea `.sub` (L473-480), seguido de un espacio: `el('span', { class: \`chip chip-${c.kind}\` }, kindLabel(c.kind))`. Solo en extras: allí conviven varios tipos de producto.
     - Botón agregar (L522): «Agregar extra». Botón de vaciar (L527): `title: 'Quitar todos los extras'`.
   - Sin cambios: `openRefreshWizard` (cuenta los extras por proveedor al recorrer `SLOTS`) y `renderPchWarning` (L628, recorre todas las partidas).

**Verificación:** `npm run build`. En el navegador con `npx vite`: la sección «Extras» aparece al final del ensamble, «Agregar extra» lista todo el catálogo con filtro de tipo, y un producto tipo «otro» se agrega con su chip, cantidad y marca USADO.

**Commit:** `feat: sección extras y selector de todo el catálogo en el ensamble`

---

### Tarea 5 — Hoja de cotización y nota de venta

**Archivos:** `src/views/quote.ts`, `src/views/sale.ts`, `src/main.ts`.

**Cambios:**

1. **`src/main.ts`**: pasar `components: () => state.components` a `createQuoteView` (L196) y a `createSaleView` (L211), igual que ya reciben las vistas de ventas individuales.
2. **`src/views/quote.ts`**:
   - `QuoteViewDeps` (L14-20) gana `components: () => ComponentDto[]`.
   - En `quoteSheet` (L95-146) se reemplaza el cierre `ubicar` (L101-107) por el helper de `meta.ts`:
     ```ts
     const ubicados = ubicarRenglones(asm, r.lines.map((l) => l.component_id));
     const renglones = r.lines.map((l, i) => ({
       l,
       cargado: precio.lineas[i] ?? '0',
       ...ubicados[i],
     }));
     ```
   - Después del bucle de `LINE_ORDER` (L119-129), los extras van al final con el tipo de su producto:
     ```ts
     const tipoExtra = (componentId: string): string => {
       const c = deps.components().find((x) => x.id === componentId);
       return c ? (TIPOS_PRODUCTO[c.kind] ?? kindLabel(c.kind)) : 'Extra';
     };
     for (const { l, cargado, item } of bySlot.get('extra') ?? []) {
       renglonesHoja.push({
         tipo: tipoExtra(l.component_id),
         descripcion: l.description,
         cantidad: l.quantity,
         cargado,
         usado: item?.used === true,
       });
     }
     ```
     `construirHoja` (`hoja.ts:160-163`) agrega después la fila fija de Windows, así que quedan en el lugar de la decisión F sin tocar `hoja.ts`.
   - `windowsEnSoftware` (L132-134): la condición pasa a `(slot === 'software' || slot === 'extra') && ES_WINDOWS.test(...)`.
   - Imports: `kindLabel` y `ubicarRenglones` de `../meta`, `TIPOS_PRODUCTO` junto a `pct` de `./quote_text`, tipo `ComponentDto`. Quitar `AssemblyItem` si queda sin uso.
3. **`src/views/sale.ts`**:
   - `SaleViewDeps` (L11-14) gana `components: () => ComponentDto[]`.
   - `UnitRow` (L42-50) gana `extra: boolean`.
   - Función nueva junto a `rearmarUnidades` (L112-123):
     ```ts
     /** Tipo y marca de extra de cada renglón del reporte. Un extra lleva el
      *  tipo de su producto (en Extras conviven varios). */
     function clasificar(asm: Assembly, lines: ProfitLine[]): { kind: string; extra: boolean }[] {
       const map = new Map(deps.components().map((c) => [c.id, c]));
       return ubicarRenglones(asm, lines.map((l) => l.component_id)).map((u) => {
         const extra = u.slot === 'extra';
         const c = u.item && map.get(u.item.component_id);
         return { extra, kind: extra ? (c?.kind ?? 'other') : u.slot };
       });
     }
     ```
   - `buildUnitRows` (L79-108) recibe ese arreglo en vez del callback `kindOf` y, en cada unidad, fija `kind: clasif[indice]?.kind ?? 'other'` y `extra: clasif[indice]?.extra ?? false`. `rearmarUnidades` lo llama con `clasificar(asm, data!.report.lines)` y se elimina el cierre `kindOf`.
   - Etiqueta de tipo: `const etiqueta = (kind: string) => TYPE_LABELS[kind] ?? kindLabel(kind);` en los tres usos de `TYPE_LABELS[...] ?? ...` (`saleSheet` L177, `serialEditor` L266, `issue` L401).
   - Número de serie opcional en extras (decisión H): en `serialEditor` (L240-278) y en `issue` (L386), los pendientes se cuentan con `unitRows.filter((r) => !r.extra && r.serial.trim() === '')`. El aviso de la tabla dice «Números de serie del equipo capturados (N extras sin número: es opcional)» cuando hay extras sin serie; si no, el texto de hoy. El `placeholder` del input de un extra dice «Opcional en extras».
   - Imports: `kindLabel` y `ubicarRenglones` de `../meta`, tipo `ComponentDto`.
4. **Sin cambios:** `hoja.ts` (paginación y exportación tratan los renglones por igual), `profit.ts` (lista los renglones del reporte tal cual), `direct_quote_view.ts` y `direct_note.ts`.

**Verificación:** `npm run build`. En el navegador con `npx vite`: con un ensamble confirmado que tenga extras, la hoja los lista al final con su tipo antes de «Sistema operativo · Incluido», y la nota se emite con extras sin número de serie.

**Commit:** `feat: los extras salen en la hoja de cotización y en la nota de venta`

---

### Tarea 6 — Cierre: documentación y grafo

**Archivos:** `README.md`, `docs/esquema.mmd`.

**Cambios:**

1. Badge de pruebas (`README.md:13`) con el conteo real de `cargo test`.
2. `README.md:101-102`: «se importa como tipo «otro» — vendible en venta individual, nunca en ensambles» pasa a «vendible en venta individual y como **extra** de una cotización; no entra a los slots del equipo».
3. `README.md:220-221`: «SODIMM excluida de ensambles» pasa a «SODIMM excluida de los slots del equipo (sí puede ir como extra)».
4. Viñeta nueva después de «Software en el ensamble» (`README.md:222-224`):
   - **Extras en la cotización**: sección «Extras» en Ensamble (paso 1) para agregar **cualquier producto del catálogo** — incluidos los tipo «otro» y lo que no se puede ensamblar — con cantidad, marca de usado y filtro por tipo. Se venden con la existencia de la venta individual, usan la mejor oferta y entran al costo, a Ganancias, a la hoja (al final de la tabla, antes de la fila de Windows) y a la nota de venta, donde su número de serie es opcional.
5. `docs/esquema.mmd:72`: la lista de valores de `assembly_items.slot` termina en `... | software | extra`.
6. `graphify update .` para dejar el grafo al día (está en `.gitignore`, no se versiona).

**Verificación final:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
git status
graphify update .
```
**Commit:** `docs: documenta los extras en las cotizaciones`

---

## 4. Checklist de smoke de escritorio (para el usuario)

Una vez terminadas las 6 tareas, comprobar en `npm run tauri dev` con una cotización real:

1. **Sección «Extras»**: en Ensamble (paso 1) aparece al final, como opcional, con el botón «Agregar extra».
2. **Selector**: «Agregar extra» abre todo el catálogo con filtro de marca, de tipo y búsqueda, paginado. Con tipo «Otro» aparecen los accesorios (cámaras, cables, memorias USB…). No aparece nada sin existencia de venta.
3. **Alta y cantidad**: un accesorio tipo «otro» entra con su chip de tipo, precio y controles de cantidad; subir no pasa de lo vendible; «Quitar todos los extras» los vacía; la marca USADO se enciende y se apaga; el panel de costo sube.
4. **Orden**: agrega tres extras y cambia la cantidad del primero: no cambia de lugar.
5. **Ganancias (paso 2)**: los extras aparecen como últimos renglones; el precio objetivo sigue cerrando exacto.
6. **Cotización (paso 3)**: los extras salen al final de la tabla, antes de «Sistema operativo · Incluido», con su tipo («Producto» los «otro»); la columna suma el Total; los meses sin intereses y el redondeo a la centena los incluyen.
7. **Windows**: agrega como extra una licencia que sea edición de Windows: la fila fija de Windows desaparece.
8. **Nota de venta (paso 4)**: un renglón por unidad; se puede emitir con extras sin número de serie (el aviso lo dice) y las piezas del equipo siguen exigiéndolo; contado y a meses cuadran con la hoja.
9. **Existencia**: un extra por encima de la existencia (p. ej. tras «Actualizar») marca el error «Sin existencia para venta…» y bloquea Confirmar y la nota hasta reducirlo o quitarlo.
10. **Resto del flujo**: «Generar personalizado desde este preensamble» hereda los extras; «Actualizar» cuenta los de CVA; cerrar y abrir la app los conserva.
11. **Sin regresiones**: solo con extras (sin las piezas del equipo) la cotización sigue sin confirmarse; el alta manual del Catálogo ofrece los mismos tipos que antes; Ventas individuales funciona igual.
