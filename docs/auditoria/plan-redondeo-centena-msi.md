# Plan de implementación — Redondeo a la centena superior del precio final con MSI

> **Estado:** ya ejecutado en `029934e..e979328` (117 tests). La ampliación para elegir si aplica a **preensambles**, **personalizados** o **ambos** está en `docs/auditoria/plan-redondeo-centena-alcance.md` (línea base `e979328`).
>
> **Documento de ejecución para un agente de IA.** Cada tarea dice qué tocar, qué pruebas agregar y cuándo pasar a la siguiente. Se ejecuta en orden. Al cerrar cada tarea: `cargo test` + `npm run build` en verde, commit y push.
>
> **Línea base:** commit `e2656e8` (rama `main`) · esquema SQLite v13 (no requiere migración) · 112 pruebas en `cargo test` (confirmarlo en la primera corrida).
> **Compatibilidad con Fase 1:** este plan es independiente de `docs/auditoria/plan-fase-1-cva-y-ux.md` y puede ejecutarse antes o después sin conflictos (solo comparte `src/mock.ts` y `src/views/settings.ts` en secciones distintas).
> **Reglas confirmadas por el usuario:**
> 1. **Alcance:** ajuste global en **Ajustes → Cotización** (aplica a todas las cotizaciones — ensambles y ventas individuales — y se refleja en la vista previa de Ajustes).
> 2. **Pago de contado:** al redondear el total con MSI a la centena superior, el descuento de contado mantiene el **porcentaje exacto** (`comision_pct` sobre el total redondeado). Ejemplo al 6%: `$9,056 → $9,100`, descuento 6% = `-$546`, total de contado = `$8,554` (cuadra al centavo en la hoja y en la nota de venta).

---

## 0. Reglas de operación

1. **Grafo primero.** Ubicar cada módulo con `graphify query "..."` sobre `graphify-out/graph.json`. `grep` solo para verificaciones puntuales.
2. **Compilar una vez por tarea, al final.** `cd src-tauri && cargo test` y `npm run build`. Con rojo no se avanza.
3. **Un commit por tarea** y push inmediato. Mensajes estilo senior: `feat:` / `fix:` / `docs:` más una frase corta en minúsculas.
4. **Sin cambios de comportamiento cuando el ajuste está apagado.** El valor de fábrica es `redondear_centena = false`: todas las pruebas y cálculos actuales deben dar exactamente los mismos centavos cuando el interruptor está apagado.
5. **Cero aritmética financiera en punto flotante en el navegador.** Todo el redondeo, prorrateo, descuento y desglose de IVA se calcula en Rust con `rust_decimal`; el navegador solo muestra los valores devueltos por `PrecioLista`.
6. **Sin migración de BD.** La tabla `settings` ya es llave-valor; basta con una nueva llave `quote_redondear_centena`.
7. **No renombrar comandos de `src/api.ts` ni romper campos existentes de `PrecioLista`.** Los campos nuevos se añaden; `total_base` sigue siendo la suma exacta de Ganancias.
8. **No tocar la base real del usuario (`presupuestos.db`).**
9. **Smoke de escritorio lo hace el usuario** al final (sección 4).

```bash
cd src-tauri && cargo test      # 112 passed en e2656e8; debe seguir en 0 failed
cd .. && npm run build          # tsc + vite build
git rev-parse --short HEAD
```

---

## 1. Resumen de tareas

| # | Tarea | Tipo | Riesgo | Archivos principales |
|---|---|---|---|---|
| 1 | Dominio: `redondear_centena`, `ceil_centena` y prorrateo exacto en `precio_lista` | Feature | Bajo | `src-tauri/src/domain/quote.rs`, `src-tauri/src/store.rs` |
| 2 | Contrato TypeScript y paridad en el mock del navegador | Feature | Bajo | `src/types.ts`, `src/mock.ts` |
| 3 | Interruptor y vista previa en Ajustes → Cotización | UX | Bajo | `src/views/settings.ts` |
| 4 | Hoja de cotización, cabeceras de vista y notas de venta (contado y a meses) | Feature / Bug | Bajo | `src/views/hoja.ts`, `src/views/quote.ts`, `src/views/direct_quote_view.ts`, `src/views/sale.ts`, `src/views/direct_note.ts` |
| 5 | Documentación y cierre | Docs | Bajo | `README.md` |

**Orden:** 1 → 2 → 3 → 4 → 5. Cada tarea compila y pasa pruebas de forma independiente.

---

## 2. Decisiones ya tomadas (no re-abrir)

| # | Decisión | Valor |
|---|---|---|
| A | Regla de redondeo (`ceil_centena`) | Sube siempre a la centena superior (`ceil` a múltiplos de 100): `9056 → 9100.00`, `8010 → 8100.00`, `8000.01 → 8100.00`, `8000.00 → 8000.00` (un múltiplo exacto de 100 no sube), `0.00 → 0.00`, negativos → `0.00`. |
| B | Valor de fábrica | `redondear_centena = false`, con `#[serde(default)]` en `QuoteSettings` para compatibilidad hacia atrás. Se activa en **Ajustes → Cotización**. |
| C | Reparto del redondeo entre renglones | Prorrateo proporcional entre los renglones con precio `> 0`, absorbiendo el residuo de centavos en el último renglón con precio `> 0`. Los renglones en `0.00` (piezas «Incluido») se quedan en `0.00`. |
| D | Descuento y total de contado | Con redondeo activo: `descuento = round2(total_lista × comision_pct / 100)` y `total_contado = total_lista − descuento`. Los renglones de contado (`lineas_contado`) se calculan como `round2(lineas[i] × (100 − comision_pct) / 100)` con residuo en el último renglón `> 0` (los `0.00` se quedan en `0.00`). Sin redondeo activo: `total_contado == total_base`, `lineas_contado == lineas_base` y `descuento == total_lista − total_base`. |
| E | Coherencia entre hoja y nota de venta | La nota de venta (ensamble e individual) usa `precio.total_contado` / `precio.lineas_contado` para «De contado» y `precio.total_lista` / `precio.lineas` para «A meses». El Subtotal e IVA de la nota se toman del dominio (`subtotal_contado`/`iva_contado` o `subtotal_lista`/`iva_lista`) y se actualizan al alternar el radio. |
| F | Vista de Ganancias sin cambios | Ganancias sigue mostrando el costo, ganancia e IVA base (antes de MSI y antes del redondeo a centena). El redondeo es propio de la cotización con MSI y su nota de venta. |

---

## 3. Tareas detalladas

### Tarea 1 — Dominio: `redondear_centena`, `ceil_centena` y prorrateo exacto en `precio_lista`

**Archivos:** `src-tauri/src/domain/quote.rs`, `src-tauri/src/store.rs` (solo prueba de persistencia).

**Cambios en `src-tauri/src/domain/quote.rs`:**

1. Añadir la llave de configuración junto a `KEY_ATIENDE`:
   ```rust
   pub const KEY_REDONDEAR_CENTENA: &str = "quote_redondear_centena";
   ```

2. Añadir el campo en `QuoteSettings`:
   ```rust
   /// Redondea el precio final cargado (con MSI) hacia arriba a la centena
   /// superior (ej. 9,056 → 9,100; 8,010 → 8,100).
   #[serde(default)]
   pub redondear_centena: bool,
   ```
   En `QuoteSettings::default()`, inicializar `redondear_centena: false`.

3. Persistencia en `QuoteSettings::load` y `QuoteSettings::to_settings`:
   - En `load`:
     ```rust
     redondear_centena: get(KEY_REDONDEAR_CENTENA)
         .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "si"))
         .unwrap_or(d.redondear_centena),
     ```
   - En `to_settings`: ampliar la firma de `[(&'static str, String); 6]` a `[(&'static str, String); 7]` y añadir:
     ```rust
     (
         KEY_REDONDEAR_CENTENA,
         if self.redondear_centena { "true" } else { "false" }.to_string(),
     ),
     ```
   - Comprobar con `rg to_settings src-tauri/src` si algún llamador fija el tamaño del array; en `store.rs:339` es `for (key, value) in settings.to_settings()` (no fija tamaño).

4. Añadir función pura y pública `ceil_centena`:
   ```rust
   /// Redondea hacia arriba a la centena superior (múltiplo de 100):
   /// 9056 → 9100.00, 8010 → 8100.00, 8000.01 → 8100.00, 8000.00 → 8000.00.
   /// Montos menores o iguales a cero devuelven 0.00.
   pub fn ceil_centena(d: Decimal) -> Decimal {
       if d <= Decimal::ZERO {
           return round2(Decimal::ZERO);
       }
       let cien = Decimal::from(100_u32);
       round2((d / cien).ceil() * cien)
   }
   ```

5. Ampliar `PrecioLista` conservando todos los campos actuales:
   ```rust
   pub struct PrecioLista {
       pub comision_pct: Decimal,
       pub recargo_pct: Decimal,
       pub plazo_referencia: u32,
       pub lineas: Vec<Decimal>,
       /// Precio de contado de cada renglón (suma exacta = `total_contado`).
       pub lineas_contado: Vec<Decimal>,
       /// Suma de los renglones base de Ganancias (antes de redondeo).
       pub total_base: Decimal,
       /// Total a pagar de contado (igual a `total_base` sin redondeo; con
       /// redondeo es `total_lista - descuento` al porcentaje exacto).
       pub total_contado: Decimal,
       /// Subtotal del total de contado (sin IVA), calculado en el dominio.
       pub subtotal_contado: Decimal,
       /// IVA del total de contado, calculado en el dominio.
       pub iva_contado: Decimal,
       /// Suma de los renglones cargados: el precio que va en la hoja.
       pub total_lista: Decimal,
       /// Subtotal del total de la hoja (sin IVA), calculado en el dominio.
       pub subtotal_lista: Decimal,
       /// IVA del total de la hoja, calculado en el dominio.
       pub iva_lista: Decimal,
       /// Ajuste añadido por el redondeo a la centena superior (0.00 si está
       /// apagado o si ya era múltiplo exacto de 100).
       pub ajuste_redondeo: Decimal,
       /// Descuento por pago de contado: `total_lista - total_contado`.
       pub descuento: Decimal,
       pub pagos: Vec<PagoMsi>,
   }
   ```

6. Actualizar `precio_lista(lineas_base, settings)`:
   - Calcular `lineas_brutas: Vec<Decimal>` como hoy (`round2(l * cien / sin_comision)`), `total_base = lineas_base.iter().copied().sum()`, `total_bruto = lineas_brutas.iter().copied().sum()`.
   - Helper interno para prorratear manteniendo los `0` intactos y absorbiendo centavos en el último renglón `> 0`:
     ```rust
     fn escalar_lineas(origen: &[Decimal], factor_num: Decimal, factor_den: Decimal, objetivo: Decimal) -> Vec<Decimal> {
         let mut out: Vec<Decimal> = origen
             .iter()
             .map(|&v| {
                 if v > Decimal::ZERO {
                     round2(v * factor_num / factor_den)
                 } else {
                     Decimal::ZERO
                 }
             })
             .collect();
         let suma: Decimal = out.iter().copied().sum();
         let residuo = round2(objetivo - suma);
         if residuo != Decimal::ZERO {
             if let Some(pos) = origen.iter().rposition(|&v| v > Decimal::ZERO) {
                 out[pos] = round2(out[pos] + residuo);
             }
         }
         out
     }
     ```
   - Ramas en `precio_lista`:
     - Si `settings.redondear_centena && total_bruto > Decimal::ZERO`:
       - `total_lista = ceil_centena(total_bruto)`
       - `ajuste_redondeo = round2(total_lista - total_bruto)`
       - `lineas = if ajuste_redondeo == Decimal::ZERO { lineas_brutas } else { escalar_lineas(&lineas_brutas, total_lista, total_bruto, total_lista) }`
       - `descuento = round2(total_lista * comision / cien)`
       - `total_contado = round2(total_lista - descuento)`
       - `lineas_contado = if comision == Decimal::ZERO { lineas.clone() } else { escalar_lineas(&lineas, sin_comision, cien, total_contado) }`
     - En caso contrario (`!settings.redondear_centena || total_bruto <= Decimal::ZERO`):
       - `lineas = lineas_brutas`
       - `total_lista = total_bruto`
       - `ajuste_redondeo = Decimal::ZERO`
       - `total_contado = total_base`
       - `descuento = round2(total_lista - total_contado)`
       - `lineas_contado = lineas_base.to_vec()`
   - Calcular `pagos` sobre `total_lista` (sin cambios).
   - Calcular `desglose_lista = super::profit::desglose_iva(total_lista)` y `desglose_contado = super::profit::desglose_iva(total_contado)`.

**Pruebas a añadir en `src-tauri/src/domain/quote.rs`:**
- `ceil_centena_casos_borde`: verifica `9056 → 9100.00`, `8010 → 8100.00`, `8000.01 → 8100.00`, `8000.00 → 8000.00`, `10638.30 → 10700.00`, `0.01 → 100.00`, `0.00 → 0.00`, `-50 → 0.00`.
- `redondeo_centena_ejemplos_exactos`:
  - Base `8512.64` al 6% (bruto `9056.00`) → `total_lista == 9100.00`, `ajuste_redondeo == 44.00`, `descuento == 546.00`, `total_contado == 8554.00`, `subtotal_lista + iva_lista == 9100.00`, `subtotal_contado + iva_contado == 8554.00`.
  - Base `7529.40` al 6% (bruto `8010.00`) → `total_lista == 8100.00`, `ajuste_redondeo == 90.00`, `descuento == 486.00`, `total_contado == 7614.00`.
  - Vista previa de Ajustes: base `10000.00` al 6% (bruto `10638.30`) → `total_lista == 10700.00`, `ajuste_redondeo == 61.70`, `descuento == 642.00`, `total_contado == 10058.00`.
- `redondeo_centena_prorratea_y_respeta_renglones_en_cero`:
  - Varios renglones incluyendo uno en `0.00` («Incluido»): verifica que `lineas[idx_cero] == 0`, `lineas_contado[idx_cero] == 0`, `sum(lineas) == total_lista`, `sum(lineas_contado) == total_contado`, y que la suma de cada plan de pagos sea `total_lista`.
- `redondeo_centena_invariantes_multiples_casos`:
  - Matriz de varios montos (incluyendo múltiplo exacto de 100, centavos, tasa 0%, plazos `[3, 6]`, `[12]`, `[18]`) verificando: `total_lista % 100 == 0` (si `total_base > 0`), `sum(lineas) == total_lista`, `sum(lineas_contado) == total_contado`, `descuento == round2(total_lista * comision_pct / 100)`, `total_lista - descuento == total_contado`, `subtotal_lista + iva_lista == total_lista`, `subtotal_contado + iva_contado == total_contado`, suma de pagos == `total_lista`.
- Actualizar `ajustes_guardan_y_cargan` para incluir `redondear_centena: true` (y probar que ausente/basura cae en `false`).
- En `src-tauri/src/store.rs`: añadir verificación en la prueba de persistencia de ajustes (`set_quote_settings` con `redondear_centena: true` → reabrir `AppState` → `quote_settings().redondear_centena == true`).

**Verificación:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
```
**Commit:** `feat: redondeo opcional a la centena superior del precio con MSI en el dominio`

---

### Tarea 2 — Contrato TypeScript y paridad en el mock del navegador

**Archivos:** `src/types.ts`, `src/mock.ts`.

**Cambios:**

1. En `src/types.ts`:
   - En `QuoteSettings`: agregar `redondear_centena: boolean;`.
   - En `PrecioLista`: agregar:
     ```ts
     lineas_contado: string[];
     total_contado: string;
     subtotal_contado: string;
     iva_contado: string;
     ajuste_redondeo: string;
     ```

2. En `src/mock.ts`:
   - En `AJUSTES_DE_FABRICA`: agregar `redondear_centena: false`.
   - En `ajustesDesde(raw)`: leer `redondear_centena: Boolean(r.redondear_centena)`.
   - En `precioLista(base, ajustes)` (todo en centavos enteros):
     - Helper `ceilCentenaCents(c: number): number`: `return c <= 0 ? 0 : Math.ceil(c / 10000) * 10000;`.
     - Helper `escalarCentavos(origen: number[], num: number, den: number, objetivo: number): number[]`:
       ```ts
       const out = origen.map((v) => (v > 0 ? Math.round((v * num) / den) : 0));
       const residuo = objetivo - out.reduce((n, v) => n + v, 0);
       if (residuo !== 0) {
         for (let i = origen.length - 1; i >= 0; i--) {
           if (origen[i] > 0) {
             out[i] += residuo;
             break;
           }
         }
       }
       return out;
       ```
     - Replicar las dos ramas exactas de `quote.rs`:
       - Con `ajustes.redondear_centena && totalBruto > 0`:
         - `totalLista = ceilCentenaCents(totalBruto)`
         - `ajusteRedondeo = totalLista - totalBruto`
         - `lineas = ajusteRedondeo === 0 ? lineasBrutas : escalarCentavos(lineasBrutas, totalLista, totalBruto, totalLista)`
         - `descuento = Math.round((totalLista * cBp) / 10000)`
         - `totalContado = totalLista - descuento`
         - `lineasContado = cBp === 0 ? [...lineas] : escalarCentavos(lineas, 10000 - cBp, 10000, totalContado)`
       - Sin redondeo o `totalBruto <= 0`:
         - `lineas = lineasBrutas`, `totalLista = totalBruto`, `ajusteRedondeo = 0`, `totalContado = totalBase`, `descuento = totalLista - totalContado`, `lineasContado = [...base]`.
     - Calcular `subLista = Math.round((totalLista * 100) / 116)`, `ivaLista = totalLista - subLista`, `subContado = Math.round((totalContado * 100) / 116)`, `ivaContado = totalContado - subContado`.
     - Devolver todos los campos nuevos formateados a 2 decimales (`(c / 100).toFixed(2)`).

**Verificación:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
```
**Commit:** `feat: actualiza tipos y mock con redondeo a la centena superior`

---

### Tarea 3 — Interruptor y vista previa en Ajustes → Cotización

**Archivo:** `src/views/settings.ts` (función `sectionCotizacion`, líneas 404–566).

**Cambios:**

1. Crear el control de casilla en `sectionCotizacion(cfg)`:
   ```ts
   const redondearCentena = el('input', {
     type: 'checkbox',
     checked: cfg.redondear_centena,
   }) as HTMLInputElement;
   ```

2. Incluir `redondear_centena: redondearCentena.checked` en `leer()`.

3. Conectar el recálculo en vivo de la vista previa:
   ```ts
   redondearCentena.addEventListener('change', repintarVista);
   ```

4. Al guardar en `save.addEventListener('click', ...)`, sincronizar el checkbox con lo devuelto por el backend:
   ```ts
   redondearCentena.checked = guardado.redondear_centena;
   ```

5. Actualizar `filasDeVista(p: PrecioLista)`:
   - En la fila `'Descuento de contado'`, mostrar `p.total_contado` en lugar de `p.total_base`:
     ```ts
     row('Descuento de contado', `${pct(p.comision_pct)} = -${mxn(p.descuento)} · se paga ${mxn(p.total_contado)}`),
     ```
   - Si `parseFloat(p.ajuste_redondeo) > 0`, intercalar justo después de `'Precio en la cotización'` una fila clara:
     ```ts
     ...(parseFloat(p.ajuste_redondeo) > 0
       ? [row('Redondeo a la centena', `+${mxn(p.ajuste_redondeo)} sobre el cargado exacto (base Ganancias ${mxn(p.total_base)})`)]
       : []),
     ```

6. Montar el control dentro de la tarjeta `'Pagos a meses'`, justo debajo del bloque `<details>` de plazos y antes de la vista previa:
   ```ts
   el('div', { class: 'form-row' },
     el('label', { class: 'filter-check' },
       redondearCentena,
       ' Redondear precio final con MSI a la centena superior (ej. $9,056 → $9,100)'),
   ),
   ```

7. Actualizar el texto de `help(...)` en la tarjeta `'Pagos a meses'` añadiendo una oración al final:
   `' Si activas el redondeo a la centena superior, el total de la hoja sube al siguiente múltiplo de $100 y el descuento de contado mantiene el porcentaje exacto sobre ese total.'`

**Verificación:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
```
**Commit:** `feat: agrega interruptor y vista previa de redondeo a la centena en Ajustes`

---

### Tarea 4 — Hoja de cotización, cabeceras de vista y notas de venta

**Archivos:** `src/views/hoja.ts`, `src/views/quote.ts`, `src/views/direct_quote_view.ts`, `src/views/sale.ts`, `src/views/direct_note.ts`.

**Cambios:**

1. **`src/views/hoja.ts`:**
   - En la fila `ROTULOS.totalContado` (línea 214), reemplazar `mxn(precio.total_base)` por `mxn(precio.total_contado)`.
   - Verificar que el resto de la hoja (`precio.lineas`, `precio.total_lista`, `precio.subtotal_lista`, `precio.iva_lista`, `precio.descuento`, `precio.pagos`) no lee `total_base` en ningún otro sitio.

2. **`src/views/quote.ts` (líneas 232–240) y `src/views/direct_quote_view.ts` (líneas 186–195):**
   - Actualizar el texto informativo sobre la hoja:
     - Si `parseFloat(precio.ajuste_redondeo) > 0`:
       `Precio de contado: ${mxn(precio.total_contado)} (base Ganancias ${mxn(precio.total_base)} · redondeo a centena +${mxn(precio.ajuste_redondeo)}) · en la cotización: ${mxn(precio.total_lista)} (${precio.plazo_referencia} meses).`
     - Si `parseFloat(precio.ajuste_redondeo) === 0`:
       mantener el texto actual usando `precio.total_contado` (idéntico a `total_base`).
   - En `direct_quote_view.ts`, conservar el sufijo ` · Nota de venta emitida: #${quote.note_number}.` cuando exista.

3. **`src/views/sale.ts`:**
   - En `buildUnitRows`: pasar `precioContado: string[]` además de `precioLineas: string[]`, y elegir:
     ```ts
     const precioRenglon = importe === 'contado'
       ? precioContado[indice] ?? l.price
       : precioLineas[indice] ?? l.price;
     ```
   - En `rearmarUnidades`: pasar `data!.precio.lineas_contado` y `data!.precio.lineas`.
   - Helper `desgloseActual()` que lee directamente del dominio sin IPC extra:
     ```ts
     function desgloseActual(): DesgloseIva {
       if (!data) return { subtotal: '0.00', iva: '0.00', total: '0.00' };
       return importe === 'contado'
         ? { subtotal: data.precio.subtotal_contado, iva: data.precio.iva_contado, total: data.precio.total_contado }
         : { subtotal: data.precio.subtotal_lista, iva: data.precio.iva_lista, total: data.precio.total_lista };
     }
     ```
   - En `load()` y en los dos listeners de los radios (`importe = 'contado'` / `importe = 'meses'`), asignar `desgloseIva = desgloseActual()` antes de `render()`. (Esto además corrige que el Subtotal e IVA de la nota se actualicen inmediatamente al cambiar el radio).
   - En la etiqueta del radio «De contado» (línea 443–449): cambiar `data.report.totals.price` por `data.precio.total_contado`.

4. **`src/views/direct_note.ts`:**
   - Mismos cambios simétricos que en `sale.ts`:
     - En `buildUnits()`: cuando `importe === 'contado'`, usar `d.precio.lineas_contado[indice] ?? l.price`.
     - Helper `desgloseActual()` leyendo `subtotal_contado`/`iva_contado`/`total_contado` o `subtotal_lista`/`iva_lista`/`total_lista` de `data.precio`.
     - Actualizar `desgloseIva = desgloseActual()` tanto en `load()` como en los listeners de los dos radios (`importe = 'contado'` y `importe = 'meses'`).
     - En la etiqueta del radio «De contado» (línea 308–314): cambiar `data.report.totals.price` por `data.precio.total_contado`.

**Verificación:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
```
**Commit:** `feat: refleja el redondeo a la centena en hojas de cotización y notas de venta`

---

### Tarea 5 — Documentación y cierre

**Archivo:** `README.md`.

**Cambios:**
1. Actualizar el badge de pruebas en `README.md:13` con el conteo real que reporte `cargo test`.
2. En la viñeta **Hoja de cotización** (`README.md:230-240`), documentar brevemente la opción **Redondear a la centena superior** en Ajustes → Cotización (ej. `$9,056 → $9,100`, manteniendo el porcentaje exacto de descuento de contado).
3. En la viñeta **Notas de venta** (`README.md:241-245`), ajustar la descripción del importe de contado para que refleje que coincide con el total de contado de la hoja.

**Verificación final:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
git status
```
**Commit:** `docs: documenta el redondeo a la centena superior y actualiza conteo de pruebas`

---

## 4. Checklist de smoke de escritorio (para el usuario)

Una vez terminadas las 5 tareas, comprobar en la app de escritorio (`npm run tauri dev`):

1. **Ajustes → Cotización (apagado por defecto):** con comisión 1% y plazos 3 y 6, la vista previa sobre `$10,000.00` sigue mostrando `$10,638.30`, descuento 6% = `-$638.30`, contado `$10,000.00`.
2. **Ajustes → Cotización (encendido en vivo):** al marcar *Redondear precio final con MSI a la centena superior*, la vista previa cambia sin guardar a `$10,700.00`, redondeo `+$61.70`, descuento 6% = `-$642.00`, contado `$10,058.00`, y los pagos a 3 y 6 meses suman `$10,700.00`.
3. **Persistencia:** pulsar *Guardar*, cerrar y volver a abrir la app; la casilla permanece marcada.
4. **Hoja de cotización (ensamble e individual):**
   - El «Total con IVA» es múltiplo exacto de `$100.00` (ej. `$9,056 → $9,100`, `$8,010 → $8,100`).
   - La suma de los renglones de la tabla coincide al centavo con el «Total con IVA» y cualquier renglón en `$0.00` sigue diciendo «Incluido».
   - `Subtotal sin IVA + IVA (16%) = Total con IVA`.
   - `Total con IVA − Descuento (6%) = Total a pagar de contado`, y el descuento es exactamente el 6% del total redondeado.
5. **Nota de venta (ensamble e individual):**
   - En «De contado», el total y la suma de unidades coinciden al centavo con el «Total a pagar de contado» de la hoja.
   - En «A meses (como en la hoja)», el total y la suma de unidades coinciden al centavo con el «Total con IVA» redondeado.
   - Al cambiar entre «De contado» y «A meses», Subtotal e IVA se recalculan al instante y suman el Total.
6. **Apagar el ajuste:** desmarcar y guardar en Ajustes; las cotizaciones vuelven al cálculo exacto sin redondeo.
