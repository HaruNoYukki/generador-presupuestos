# Plan de implementación — Alcance del redondeo a la centena (preensambles, personalizados o ambos)

> **Documento de ejecución para un agente de IA.** Cada tarea dice qué tocar, qué pruebas agregar y cuándo pasar a la siguiente. Se ejecuta en orden. Al cerrar cada tarea: `cargo test` + `npm run build` en verde, commit y push.
>
> **Línea base:** commit `e979328` (rama `main`) · esquema SQLite v13 (no requiere migración) · 117 pruebas en `cargo test` (confirmarlo en la primera corrida).
> **Contexto:** el redondeo opcional a la centena superior (`quote_redondear_centena`) ya está implementado en `029934e..e979328`, pero hoy aplica a todas las cotizaciones por igual. Este plan amplía los requerimientos para elegir si el redondeo se aplica solo a **preensambles**, solo a **personalizados** o a **ambos**.
> **Compatibilidad con Fase 1:** independiente de `docs/auditoria/plan-fase-1-cva-y-ux.md` (no hay conflictos; en `src/views/settings.ts` y `src/mock.ts` toca secciones distintas).

---

## 0. Reglas de operación

1. **Grafo primero.** Ubicar cada módulo con `graphify query "..."` sobre `graphify-out/graph.json`. `grep` solo para verificaciones puntuales.
2. **Compilar una vez por tarea, al final.** `cd src-tauri && cargo test` y `npm run build`. Con rojo no se avanza.
3. **Un commit por tarea** y push inmediato. Mensajes estilo senior: `feat:` / `fix:` / `docs:` más una frase corta en minúsculas.
4. **Compatibilidad hacia atrás.** Instalaciones que ya tengan `quote_redondear_centena = "true"` (sin la llave nueva) caen en `ambos` por defecto; si está en `"false"`, ningún tipo se redondea.
5. **Sin migración de BD.** La tabla `settings` es llave-valor; basta con la nueva llave `quote_redondear_alcance`.
6. **Sin cambios innecesarios en vistas de hoja/nota.** `hoja.ts`, `quote.ts`, `direct_quote_view.ts`, `sale.ts` y `direct_note.ts` ya reaccionan a `precio.ajuste_redondeo` y `precio.total_contado`: si el backend calcula sin redondeo, todo se pinta exacto sin tocarlos.
7. **No tocar la base real del usuario (`presupuestos.db`).**
8. **Smoke de escritorio lo hace el usuario** al final (sección 4).

```bash
cd src-tauri && cargo test      # 117 passed en e979328; debe seguir en 0 failed
cd .. && npm run build          # tsc + vite build
git rev-parse --short HEAD
```

---

## 1. Resumen de tareas

| # | Tarea | Tipo | Riesgo | Archivos principales |
|---|---|---|---|---|
| 1 | Dominio y comandos: `AlcanceRedondeo` (`preensambles` / `personalizados` / `ambos`) y evaluación por tipo | Feature | Bajo | `src-tauri/src/domain/quote.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/store.rs` |
| 2 | Contrato TypeScript y paridad en el mock del navegador | Feature | Bajo | `src/types.ts`, `src/mock.ts` |
| 3 | Selector de alcance y vista previa en Ajustes → Cotización | UX | Bajo | `src/views/settings.ts` |
| 4 | Documentación y cierre | Docs | Bajo | `README.md` |

**Orden:** 1 → 2 → 3 → 4. Cada tarea compila y pasa pruebas de forma independiente.

---

## 2. Decisiones ya tomadas (no re-abrir)

| # | Decisión | Valor |
|---|---|---|
| A | Valores de alcance | `AlcanceRedondeo`: `preensambles` (solo `QuoteType::Preensamble`), `personalizados` (solo `QuoteType::Personalizado`), `ambos` (preensambles y personalizados). |
| B | Valor de fábrica y retrocompatibilidad | `redondear_centena = false`, `redondear_alcance = Ambos` (con `#[serde(default)]`). Una BD sin `quote_redondear_alcance` carga `Ambos`. Cuando `redondear_centena == false`, nunca redondea sin importar el alcance guardado. |
| C | Ventas individuales (`direct_quote_data`) | No son preensambles ni personalizados: **no se redondean a la centena** (productos sueltos como un mouse o cable no deben saltar hasta +$99). Si más adelante el usuario quiere una casilla aparte para ventas individuales, se agrega sin romper este enum. |
| D | Vista previa en Ajustes (`quote_preview`) | Sigue mostrando el ejemplo con redondeo sobre `$10,000.00` siempre que `redondear_centena` esté activado (sin importar si el alcance es preensambles, personalizados o ambos) e indica entre paréntesis a qué tipos aplica. |
| E | Reglas matemáticas del redondeo | Sin cambios respecto a `029934e..e979328`: `ceil` a múltiplo de `$100`, prorrateo proporcional respetando renglones en `$0.00` («Incluido»), y descuento de contado al porcentaje exacto sobre el total redondeado. |

---

## 3. Tareas detalladas

### Tarea 1 — Dominio y comandos: `AlcanceRedondeo` y evaluación por tipo de cotización

**Archivos:** `src-tauri/src/domain/quote.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/store.rs` (prueba de persistencia).

**Cambios en `src-tauri/src/domain/quote.rs`:**

1. Añadir el enum `AlcanceRedondeo` junto a `Trato`:
   ```rust
   /// A qué tipo de cotización de ensamble se aplica el redondeo a la centena
   /// superior cuando está activo.
   #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
   #[serde(rename_all = "snake_case")]
   pub enum AlcanceRedondeo {
       Preensambles,
       Personalizados,
       Ambos,
   }

   impl Default for AlcanceRedondeo {
       fn default() -> Self {
           AlcanceRedondeo::Ambos
       }
   }
   ```

2. Añadir la llave de configuración junto a `KEY_REDONDEAR_CENTENA`:
   ```rust
   pub const KEY_REDONDEAR_ALCANCE: &str = "quote_redondear_alcance";
   ```

3. Añadir el campo en `QuoteSettings` y en `QuoteSettings::default()`:
   ```rust
   /// Tipo de cotización de ensamble al que aplica el redondeo a la centena
   /// superior (`preensambles`, `personalizados` o `ambos`).
   #[serde(default)]
   pub redondear_alcance: AlcanceRedondeo,
   ```
   En `Default`: `redondear_alcance: AlcanceRedondeo::Ambos`.

4. Persistencia en `QuoteSettings::load` y `QuoteSettings::to_settings`:
   - En `load`:
     ```rust
     redondear_alcance: get(KEY_REDONDEAR_ALCANCE)
         .and_then(|v| {
             serde_json::from_value(serde_json::Value::String(
                 v.trim().to_ascii_lowercase(),
             ))
             .ok()
         })
         .unwrap_or(d.redondear_alcance),
     ```
   - En `to_settings`: ampliar la firma de `[(&'static str, String); 7]` a `[(&'static str, String); 8]` y añadir:
     ```rust
     (
         KEY_REDONDEAR_ALCANCE,
         serde_json::to_value(self.redondear_alcance)
             .ok()
             .and_then(|v| v.as_str().map(str::to_string))
             .unwrap_or_else(|| "ambos".to_string()),
     ),
     ```

5. Añadir el método `aplica_redondeo` en `impl QuoteSettings`:
   ```rust
   /// Indica si el redondeo a la centena superior aplica a una cotización
   /// de ensamble del tipo dado.
   pub fn aplica_redondeo(&self, quote_type: super::assembly::QuoteType) -> bool {
       if !self.redondear_centena {
           return false;
       }
       match self.redondear_alcance {
           AlcanceRedondeo::Ambos => true,
           AlcanceRedondeo::Preensambles => quote_type == super::assembly::QuoteType::Preensamble,
           AlcanceRedondeo::Personalizados => quote_type == super::assembly::QuoteType::Personalizado,
       }
   }
   ```

6. Dividir `precio_lista` en dos funciones para no romper las pruebas ni la vista previa:
   - `pub fn precio_lista_con_redondeo(lineas_base: &[Decimal], settings: &QuoteSettings, redondear: bool) -> Result<PrecioLista, String>`: contiene la implementación actual, reemplazando la condición `if settings.redondear_centena && total_bruto > Decimal::ZERO` por `if redondear && total_bruto > Decimal::ZERO`.
   - `pub fn precio_lista(lineas_base: &[Decimal], settings: &QuoteSettings) -> Result<PrecioLista, String>`: delega a `precio_lista_con_redondeo(lineas_base, settings, settings.redondear_centena)`.

**Cambios en `src-tauri/src/commands.rs`:**

1. Importar `precio_lista_con_redondeo` junto a `precio_lista` (línea 20).
2. En `quote_data` (líneas 1013–1030):
   - Obtener el tipo del ensamble antes de calcular el precio:
     ```rust
     let quote_type = s
         .assembly(assembly_id)
         .ok_or_else(|| "Ensamble no encontrado".to_string())?
         .quote_type;
     let report = profit_report(&s, assembly_id, &percent, target.as_deref())?;
     let settings = s.quote_settings();
     let base: Vec<Decimal> = report.lines.iter().map(|l| l.price).collect();
     let precio = precio_lista_con_redondeo(&base, &settings, settings.aplica_redondeo(quote_type))?;
     ```
3. En `direct_quote_data` (líneas 835–861):
   - Reemplazar `precio_lista(&base, &settings)?` por `precio_lista_con_redondeo(&base, &settings, false)?` con un comentario breve indicando que las ventas individuales no aplican redondeo a la centena.
4. En `vista_previa` (línea 968): dejar `precio_lista(&[VISTA_PREVIA_BASE], settings)` intacto para que muestre el redondeo cuando la casilla está activada.

**Pruebas a añadir:**
- En `src-tauri/src/domain/quote.rs`:
  - `aplica_redondeo_respeta_tipo_y_encendido`: prueba la matriz completa (`Preensamble` y `Personalizado` contra `Preensambles`, `Personalizados`, `Ambos` con `redondear_centena = true` y `false`).
  - `precio_lista_con_redondeo_respeta_bandera_explicita`: con `settings.redondear_centena = true` y `redondear = false`, verifica sobre `dec!(8512.64)` al 6% que `total_lista == dec!(9056.00)`, `ajuste_redondeo == dec!(0.00)` y `total_contado == dec!(8512.64)`; con `redondear = true`, `total_lista == dec!(9100.00)`.
  - Actualizar `ajustes_guardan_y_cargan`: verificar que `Preensambles`, `Personalizados` y `Ambos` se guardan y recargan; que una llave ausente o inválida cae en `Ambos`.
- En `src-tauri/src/store.rs`:
  - En la prueba de persistencia de `QuoteSettings`, guardar `redondear_centena: true` + `redondear_alcance: AlcanceRedondeo::Preensambles`, reabrir `AppState` y comprobar que ambos sobreviven en SQLite.

**Verificación:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
```
**Commit:** `feat: permite elegir alcance del redondeo a la centena por tipo de cotización`

---

### Tarea 2 — Contrato TypeScript y paridad en el mock del navegador

**Archivos:** `src/types.ts`, `src/mock.ts`.

**Cambios:**

1. En `src/types.ts`:
   - Definir junto a `Trato`:
     ```ts
     /** A qué tipo de cotización de ensamble se aplica el redondeo a la centena. */
     export type AlcanceRedondeo = 'preensambles' | 'personalizados' | 'ambos';
     ```
   - En `QuoteSettings`, añadir:
     ```ts
     /** Tipo de cotización de ensamble al que aplica el redondeo a la centena. */
     redondear_alcance: AlcanceRedondeo;
     ```

2. En `src/mock.ts`:
   - Importar `AlcanceRedondeo` de `./types`.
   - En `AJUSTES_DE_FABRICA`: añadir `redondear_alcance: 'ambos'`.
   - En `ajustesDesde(raw)`:
     ```ts
     const rawAlcance = String(r.redondear_alcance ?? '').trim().toLowerCase();
     const redondear_alcance: AlcanceRedondeo =
       rawAlcance === 'preensambles' || rawAlcance === 'personalizados' || rawAlcance === 'ambos'
         ? rawAlcance
         : 'ambos';
     ```
     e incluir `redondear_alcance` en el objeto devuelto.
   - Helper `aplicaRedondeo(ajustes: QuoteSettings, quoteType: 'preensamble' | 'personalizado'): boolean`:
     ```ts
     function aplicaRedondeo(ajustes: QuoteSettings, quoteType: 'preensamble' | 'personalizado'): boolean {
       if (!ajustes.redondear_centena) return false;
       if (ajustes.redondear_alcance === 'ambos') return true;
       return ajustes.redondear_alcance === (quoteType === 'preensamble' ? 'preensambles' : 'personalizados');
     }
     ```
   - En `precioLista(base: number[], ajustes: QuoteSettings, redondear = ajustes.redondear_centena)`: usar el parámetro `redondear` en lugar de `ajustes.redondear_centena`.
   - En `case 'quote_data'`: llamar `precioLista(base, ajustes, aplicaRedondeo(ajustes, asm.quote_type))`.
   - En `case 'direct_quote_data'`: llamar `precioLista(base, ajustes, false)`.
   - En `case 'quote_preview'` y `quoteSettingsDto`: mantener `precioLista([VISTA_PREVIA_BASE], ...)` sin tercer argumento (usa `ajustes.redondear_centena`).

**Verificación:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
```
**Commit:** `feat: actualiza tipos y mock con el alcance del redondeo a la centena`

---

### Tarea 3 — Selector de alcance y vista previa en Ajustes → Cotización

**Archivo:** `src/views/settings.ts` (función `sectionCotizacion`, líneas 404–585).

**Cambios:**

1. Importar `AlcanceRedondeo` desde `../types`.
2. En `sectionCotizacion(cfg)`:
   - Definir las 3 opciones de alcance como radios con el mismo patrón visual (`filter-check` dentro de `group-checks`):
     ```ts
     const ALCANCES: { value: AlcanceRedondeo; label: string }[] = [
       { value: 'preensambles', label: 'Solo preensambles' },
       { value: 'personalizados', label: 'Solo personalizados' },
       { value: 'ambos', label: 'Ambos (preensambles y personalizados)' },
     ];
     const alcanceRadios = ALCANCES.map(({ value, label }) => {
       const input = el('input', {
         type: 'radio',
         name: 'quote-redondear-alcance',
         value,
         checked: cfg.redondear_alcance === value,
         disabled: !cfg.redondear_centena,
       }) as HTMLInputElement;
       return { value, label, input };
     });
     const alcanceActual = (): AlcanceRedondeo =>
       alcanceRadios.find((r) => r.input.checked)?.value ?? 'ambos';
     const syncAlcanceDisabled = () => {
       for (const r of alcanceRadios) r.input.disabled = !redondearCentena.checked;
       alcanceWrap.classList.toggle('muted', !redondearCentena.checked);
     };
     ```
   - Incluir `redondear_alcance: alcanceActual()` en `leer()`.
   - En los eventos:
     - `redondearCentena.addEventListener('change', () => { syncAlcanceDisabled(); repintarVista(); });`
     - Para cada radio en `alcanceRadios`: `input.addEventListener('change', repintarVista);`
   - Al guardar (`save.addEventListener('click', ...)`):
     - Sincronizar los radios con `guardado.redondear_alcance` y llamar `syncAlcanceDisabled()`.
   - En `filasDeVista(p: PrecioLista)`:
     - Etiquetar la fila del redondeo con el alcance actualmente seleccionado:
       ```ts
       const etiquetaAlcance = (): string => {
         const a = alcanceActual();
         if (a === 'preensambles') return 'solo preensambles';
         if (a === 'personalizados') return 'solo personalizados';
         return 'preensambles y personalizados';
       };
       ```
       Mostrar: `row(\`Redondeo a la centena (${etiquetaAlcance()})\`, \`+${mxn(p.ajuste_redondeo)} sobre el cargado exacto (base Ganancias ${mxn(p.total_base)})\`)`.
   - Montar `alcanceWrap` justo debajo del checkbox `redondearCentena` (antes de la vista previa):
     ```ts
     const alcanceWrap = el('div', { class: `form-row${cfg.redondear_centena ? '' : ' muted'}` },
       el('span', { class: 'muted small' }, 'Aplicar redondeo a:'),
       el('div', { class: 'group-checks' },
         ...alcanceRadios.map(({ label, input }) =>
           el('label', { class: 'filter-check' }, input, ` ${label}`)),
       ),
     );
     ```
   - Actualizar la última oración de `help(...)` en la tarjeta `'Pagos a meses'`:
     `' Si activas el redondeo a la centena superior, puedes aplicarlo a preensambles, a personalizados o a ambos (las ventas individuales no se redondean); el total de la hoja sube al siguiente múltiplo de $100 y el descuento de contado mantiene el porcentaje exacto sobre ese total.'`

**Verificación:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
```
**Commit:** `feat: agrega selector de alcance del redondeo en Ajustes`

---

### Tarea 4 — Documentación y cierre

**Archivo:** `README.md`.

**Cambios:**
1. Actualizar el badge de pruebas en `README.md:13` con el conteo real de `cargo test`.
2. En la viñeta **Hoja de cotización** (`README.md:236-239`), indicar que el redondeo a la centena superior se puede aplicar a **preensambles**, **personalizados** o **ambos** (y que las ventas individuales no se redondean).
3. En la viñeta **Notas de venta** (`README.md:247-251`), aclarar que refleja el redondeo cuando aplica al tipo de cotización.

**Verificación final:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
git status
```
**Commit:** `docs: documenta el alcance del redondeo a la centena por tipo de cotización`

---

## 4. Checklist de smoke de escritorio (para el usuario)

Una vez terminadas las 4 tareas, comprobar en `npm run tauri dev`:

1. **Ajustes → Cotización (apagado):** la casilla está desmarcada y los 3 radios (*Solo preensambles*, *Solo personalizados*, *Ambos*) se ven deshabilitados.
2. **Solo preensambles:** marcar la casilla, elegir *Solo preensambles* y pulsar *Guardar*.
   - La vista previa muestra `Redondeo a la centena (solo preensambles)` con `$10,700.00`.
   - Al abrir un **preensamble** en Cotización y Nota de venta: el total con MSI es múltiplo exacto de `$100.00` y el contado cuadra con el `%` exacto.
   - Al abrir un **personalizado** en Cotización y Nota de venta: el precio **NO** se redondea (se queda en el cargado exacto y el contado es el de Ganancias).
   - Al abrir una **venta individual**: **NO** se redondea.
3. **Solo personalizados:** cambiar el radio a *Solo personalizados* y guardar.
   - Ahora el **personalizado** sí redondea a la centena y el **preensamble** vuelve al cálculo exacto sin redondear.
4. **Ambos:** cambiar a *Ambos (preensambles y personalizados)* y guardar.
   - Tanto preensambles como personalizados redondean a la centena superior; ventas individuales sigue sin redondear.
5. **Persistencia:** cerrar y volver a abrir la app; la casilla y el alcance seleccionado se conservan.
