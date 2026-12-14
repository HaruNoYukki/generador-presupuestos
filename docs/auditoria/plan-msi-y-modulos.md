# Plan — Meses sin intereses apagables y descripción final por módulos

> **Documento de ejecución para un agente de IA.** Cada tarea dice qué tocar, cómo probarla y cuándo pasar a la siguiente. Se ejecuta en orden. Al cerrar cada tarea: `cargo test` + `npm run build` en verde, commit y push.
>
> **Línea base:** commit `52ffb74` (rama `main`) · esquema SQLite v14 · 196 pruebas aprobadas y 1 ignorada en `cargo test` (confirmarlo en la primera corrida). Al terminar: **212 aprobadas**. Este plan suma 16 pruebas: si otro plan ya corrió, parte del conteo que marque `cargo test`.
> **Origen:** petición del usuario del 11 de diciembre de 2026 («poder desactivar los meses sin intereses» y «fragmentar la descripción final de la cotización dependiendo de los módulos (promociones activas); los dos años de garantía son promoción vigente»). Diagnóstico en `docs/auditoria/auditoria-2026-12-11.md`, §6.
> **Esquema:** no hay migración. Todo se guarda en la tabla `settings` (llave `quote_meses` ya existe; se agrega la llave `quote_modulos`).
>
> **Qué NO cambia:**
> - Con meses sin intereses activos, el precio sale **igual al centavo** que hoy (carga por comisión, redondeo a la centena, descuento de contado).
> - Los textos de la hoja, con los cinco módulos encendidos y la promoción de 2 años activa, son **los mismos de hoy**.
> - Las notas de venta y sus leyendas.
> - El formato de exportación PDF y PNG y su paginación.
>
> **Compatibilidad:** es independiente de los otros dos planes del 11 de diciembre. Comparte archivos con ellos (`src/views/quote.ts`, `src/views/settings.ts`, `src/mock.ts`, `src/types.ts`, `README.md`): si alguno ya se ejecutó, las líneas de este documento se movieron — ubica cada punto por el símbolo (nombre de función o constante), no por el número de renglón.

---

## 0. Reglas de operación

1. **Grafo primero.** Ubicar cada módulo con `graphify query "..."` sobre `graphify-out/graph.json`. `grep` solo para verificaciones puntuales.
2. **Compilar una vez por tarea, al final.** `cd src-tauri && cargo test` y `npm run build`. Con rojo no se avanza.
3. **Un commit por tarea** y push inmediato. Mensajes estilo senior: `feat:` / `fix:` / `perf:` / `docs:` más una frase corta en minúsculas.
4. **Nada de red en las pruebas.** Todo se prueba con funciones puras y datos sintéticos.
5. **No tocar la base del usuario.** No abrir ni modificar `presupuestos.db`. Nunca `cargo test -- --ignored`.
6. **El simulador a la par.** Cada regla que cambie en Rust se repite en `src/mock.ts` con un comentario `// Misma regla que…`. En el navegador solo corre el simulador: si diverge, el humo miente.
7. **Argumentos de comandos en camelCase.** Tauri los lee así (`ArgumentCase::Camel`, búsqueda exacta). Los nuevos de este plan no llevan guiones bajos en sus nombres; si agregas alguno con varias palabras, escríbelo en camelCase en `src/api.ts`.
8. **Sin cambios de comportamiento no pedidos.** No renombrar comandos existentes de `src/api.ts`. No tocar `styles.css` salvo donde el plan lo indica.
9. **Detenerse y preguntar** solo si hace falta cambiar una regla de negocio (precios, IVA, comisiones, redondeo). Las decisiones ya tomadas están en la sección 2.
10. **Smoke de escritorio lo hace el usuario** al final (sección 4).

```bash
cd src-tauri && cargo test      # 196 passed, 1 ignored hoy; debe llegar a 212 passed
cd .. && npm run build          # tsc + vite build
git rev-parse --short HEAD
```

---

## 1. Resumen de tareas

| # | Tarea | Tipo | Riesgo | Archivos principales |
|---|---|---|---|---|
| 1 | Sin plazos no hay meses sin intereses (y tres correcciones de la comisión) | Dominio | Bajo | `src-tauri/src/domain/quote.rs` |
| 2 | Hoja y notas cuando no hay meses | Frontend + mock | Bajo | `src/views/hoja.ts`, `quote_text.ts`, `quote.ts`, `direct_quote_view.ts`, `sale.ts`, `direct_note.ts`, `settings.ts`, `src/mock.ts`, `src/types.ts` |
| 3 | Dominio de los módulos de la descripción | Dominio (archivo nuevo) | Bajo | `src-tauri/src/domain/quote_modules.rs`, `domain/mod.rs` |
| 4 | Guardar los módulos y entregarlos con cada cotización | Backend + mock | Medio | `store.rs`, `commands.rs`, `lib.rs`, `src/api.ts`, `src/mock.ts`, `src/types.ts` |
| 5 | La hoja imprime los módulos | Frontend | Medio | `src/views/hoja.ts`, `quote_text.ts`, `quote.ts`, `direct_quote_view.ts` |
| 6 | Ajustes → Cotización: interruptor de meses, módulos y promoción | Frontend | Medio | `src/views/settings.ts`, `src/views/quote_modules_ui.ts` (nuevo), `src/styles.css` |
| 7 | Cierre: README | Docs | — | `README.md` |

---

## 2. Decisiones ya tomadas (no re-abrir)

| # | Decisión | Valor |
|---|---|---|
| A | Cómo se apagan los meses sin intereses | **Sin plazos activos = apagados.** No existe un interruptor aparte en los datos: la casilla de la interfaz destilda todos los plazos. Los datos viejos siempre traen plazos, así que nada cambia solo. |
| B | Precio sin meses | La hoja va al **precio base de Ganancias**, renglón por renglón. Sin recargo, sin descuento de contado y **sin redondeo a la centena** aunque esté encendido (el redondeo es «del precio final con MSI»). |
| C | «Cómo pagar» sin meses | Los dos párrafos de introducción y una sola fila: «Total a pagar de contado · 1 pago · total». No sale «Con tarjeta también puedes pagar a meses:», ni la nota de meses, ni el renglón del descuento. La nota de IVA queda en «Los precios ya incluyen IVA.» |
| D | Notas de venta sin meses | Solo existe el importe «De contado». El «A meses (como en la hoja)» no se ofrece. |
| E | Alcance del apagado | **Global.** No hay ajuste por cotización: la hoja ya muestra el total de contado junto al de meses. |
| F | Módulos | Cinco fijos: **Qué incluye, Cómo pagar, Tiempo de entrega, Vigencia, Garantía**. Se agregan hasta 10 propios. Cada uno tiene: activo, título, alcance (todas las cotizaciones / solo equipos armados / solo productos), formato (viñetas o párrafos) y textos por variante y trato. |
| G | Qué no se edita de los fijos | Su alcance y su formato (están atados a la hoja). Su símbolo, su título, si están activos y sus textos sí. Los fijos no se pueden quitar; los propios sí. |
| H | Orden | Los fijos conservan su orden; los propios salen después de «Garantía» y antes de la despedida. |
| I | Promoción de 2 años | Un interruptor: «Promoción vigente: 2 años de garantía en equipos armados», **encendido**. Adentro de los textos, `{garantia}` dice «2 años (730 días naturales)» y `{garantia_corta}` dice «2 años». Apagada: «1 año (365 días naturales)» y «1 año». Las cotizaciones de productos sueltos no cambian (sus textos no llevan la marca). |
| J | Marcas dentro de los textos | `{garantia}`, `{garantia_corta}`; una línea que empieza con `{solo-msi}` solo se imprime con meses activos; una línea `{tabla}` marca dónde va la tabla de pagos (solo en «Cómo pagar»). |
| K | Textos por variante y trato | «Equipos armados» y «productos sueltos» (hoy: si la cotización tiene procesador o no), cada uno en «tú» y «usted». «Garantía» trae además el aviso para cuando hay piezas usadas. |
| L | Cotizaciones ya exportadas | Nada: son archivos. Una cotización vieja que se vuelva a abrir se imprime con los módulos y la promoción de hoy (ya pasa así con el trato y el precio). |
| M | Qué puede quedar vacío | Apagar todos los módulos está permitido: la hoja termina en los totales y la despedida. |
| N | Guardar en Ajustes | Un solo botón «Guardar» para la pestaña Cotización. Guarda primero los módulos y después los pagos. |

**Las que puedes cambiar sin afectar a las demás:** B (mantener el redondeo aunque no haya meses), H (dejar reordenar), I (el texto sin promoción) y el tope de 10 módulos de F. Las demás son la forma más simple de cumplir lo pedido.

---

## 3. Tareas

### Tarea 1 — Sin plazos no hay meses sin intereses

**Qué.** `QuoteSettings` admite `meses` vacío y significa «sin meses sin intereses». De paso se corrigen tres defectos de la comisión (auditoría, §6).

Cambios en `src-tauri/src/domain/quote.rs`:

1. **Comisión 0 % se conserva.** `load` (líneas 152-155): hoy `.filter(|t| *t > Decimal::ZERO)` descarta el 0 y regresa al 1 %. Cambiar a `>= Decimal::ZERO`.
2. **Plazos (líneas 156-159):** distinguir tres casos.

   | La llave `quote_meses`… | Significa | `meses` queda |
   |---|---|---|
   | no existe | nunca se guardó | `[3, 6]` |
   | existe y está vacía (`""`) | apagados a propósito | `[]` |
   | existe pero no trae ningún número | dato corrupto | `[3, 6]` |

3. **`validate` (246-270):** quitar el rechazo de lista vacía (253-256). Agregar, después de revisar el rango: si `comision_pct()` da 100 o más, devolver `Err("La comisión cargada (mensual × plazo más largo) debe ser menor al 100%.")`.
4. **`PrecioLista.plazo_referencia` (línea 310):** pasa a `Option<u32>`; `None` = sin meses. Actualizar su comentario de documentación.
5. **`precio_lista_con_redondeo` (395-471):**
   - `plazo` = `settings.plazo_referencia()`; quitar el `ok_or_else("Activa al menos un plazo…")` (403-405).
   - `comision` = `settings.comision_pct().unwrap_or(Decimal::ZERO)` (quita el `expect` de 406-408).
   - el redondeo efectivo es `redondear && !meses.is_empty()`.

   Con comisión 0 el resto del cálculo **debería** dar lo esperado (renglones redondeados a centavos, `descuento` 0, `pagos` vacío). Compruébalo con las pruebas de abajo; no lo asumas.
6. **Pruebas existentes que cambian de regla:** `ejemplo_del_documento` (495-514: `p.plazo_referencia == 6` pasa a `Some(6)`), `validaciones_de_captura` (813: ya no hay error por lista vacía) y `ajustes_guardan_y_cargan` (846-908) si ejercita la comisión 0 o plazos vacíos.

**Pruebas nuevas** (en `mod tests` de `quote.rs`):

| Nombre | Qué prueba |
|---|---|
| `sin_meses_la_hoja_va_al_precio_base` | base `[100.00, 50.50]`, `meses = []`, comisión 1.7: comisión 0, recargo 0, renglones iguales a la base, los tres totales iguales, descuento 0, `pagos` vacío, `plazo_referencia == None` |
| `sin_meses_el_redondeo_no_aplica` | el mismo caso con `redondear = true` y base `9056.00`: total `9056.00`, `ajuste_redondeo` 0 |
| `comision_cero_se_conserva_al_guardar_y_al_cargar` | comisión 0 con `meses = [3]`: `to_settings` guarda `"0"`, `load` lo lee como 0 y la comisión cargada es 0 |
| `meses_vacios_se_guardan_como_apagados` | `to_settings` guarda `""`; `load(None)` da `[3, 6]`; `load(Some(""))` da `[]`; `load(Some("abc"))` da `[3, 6]` |
| `comision_cargada_de_cien_o_mas_se_rechaza_al_capturar` | 20 % con 18 meses da el error nuevo; 1.7 % con 6 meses da `Ok` |

**Verificación.** `cargo test`: 201 passed, 1 ignored. `npm run build` verde (esta tarea no toca TypeScript).
**Commit.** `feat: sin plazos activos la hoja va al precio base y se conservan la comisión 0 y el tope del 100%`

---

### Tarea 2 — Hoja y notas cuando no hay meses

**Qué.** La interfaz y el simulador entienden una cotización sin meses. No hay pruebas automáticas del frontend: la compuerta es `tsc` (dentro de `npm run build`) y el humo en navegador con el simulador.

1. `src/types.ts:486`: `plazo_referencia: number | null`.
2. `src/views/quote_text.ts:79` y `:101-102`: `notaIva(conMsi: boolean, descuento: string)`. Con meses, el texto de hoy; sin meses: `'Los precios ya incluyen IVA.'`.
3. `src/views/hoja.ts`:
   - Línea 192: `tx.notaIva(precio.pagos.length > 0, pct(precio.comision_pct))`.
   - Líneas 201-238 («Cómo pagar»): `const conMeses = precio.pagos.length > 0;`
     - con meses: igual que hoy;
     - sin meses: la tabla de pagos queda en **una fila** (option y monto con `q-strong`): «Total a pagar de contado» · «1 pago» · total. Van `tx.pagar1` y `tx.pagar2`; no van `tx.pagar3` ni el `p.q-pay-note`.
4. **Resumen bajo la hoja:** `src/views/quote.ts:248-252` y `src/views/direct_quote_view.ts:190-195`. Sin meses: `Precio en la cotización: ${mxn(precio.total_lista)} · sin meses ni descuento de contado.`
5. **Notas de venta:** `src/views/sale.ts:483-492` y `src/views/direct_note.ts:317-326`. La opción «A meses (como en la hoja)» solo se ofrece con meses; sin ellos, `importe` siempre es `'contado'`. Revisar que los renglones (`sale.ts:88-96`) toman el precio de contado.
6. **Vista previa de Ajustes:** `src/views/settings.ts:716-727` (`filasDeVista`) y `:783-785` (`hoy`). Sin meses muestra dos filas: «Meses sin intereses: apagados» y «Precio en la cotización: …». El texto de ayuda (810-818) dice «sin meses sin intereses» en vez de «sin plazos activos». (El interruptor de la interfaz llega en la tarea 6; aquí solo se evita que una lista vacía rompa: `Math.max()` de una lista vacía da `-Infinity`.)
7. **`src/mock.ts`, las mismas reglas:** `validarAjustes` (178-194) acepta la lista vacía, rechaza la comisión cargada de 100 % o más y admite dos decimales con tolerancia `1e-6` en vez de igualdad exacta (hoy rechaza 0.07, 1.1…); `ajustesDesde` (156-175) conserva `"0"` y la lista vacía; `precioLista` (238-309) sin plazos da comisión 0, sin pagos, sin redondeo y `plazo_referencia: null`.

**Verificación.** `npm run build` verde. En el navegador (`npm run dev`): Ajustes → Cotización → destildar 3 y 6 meses → Guardar: la vista previa dice «apagados»; una cotización de ensamble y una individual muestran «Cómo pagar» de una fila; sus notas de venta solo ofrecen «De contado». Volver a encender 3 y 6: todo como antes. `cargo test` sigue en 201.
**Commit.** `feat: la hoja y las notas se imprimen sin meses ni descuento cuando no hay plazos activos`

---

### Tarea 3 — Dominio de los módulos de la descripción

**Qué.** Un módulo nuevo de dominio, puro, con los cinco módulos fijos (los textos de hoy, con las marcas de la decisión J), la promoción de 2 años y la función que resuelve qué se imprime. No se conecta a nada todavía.

**Archivo nuevo `src-tauri/src/domain/quote_modules.rs`** (registrarlo en `src-tauri/src/domain/mod.rs`, después de `pub mod quote;`).

```rust
//! Módulos de la descripción final de la hoja: los bloques que van después
//! de los precios. Cada uno se apaga, se edita y sale según la variante.
use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};
use super::quote::Trato;

/// Llave de `settings` donde se guardan, como JSON.
pub const KEY_MODULOS: &str = "quote_modulos";
/// Módulos que no se pueden quitar, en su orden de fábrica.
pub const IDS_FIJOS: [&str; 5] = ["incluye", "pagar", "entrega", "vigencia", "garantia"];
pub const MAX_MODULOS_NUEVOS: usize = 10;

/// Las dos hojas que existían: la del equipo armado y la de productos sueltos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VarianteHoja { Ensamble, Productos }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlcanceModulo { Ambos, Equipos, Productos }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuloHoja {
    pub id: String,
    pub titulo: String,
    pub activo: bool,
    pub alcance: AlcanceModulo,
    /// `true`: cada línea se imprime como viñeta.
    pub lista: bool,
    /// Textos por variante y trato; un párrafo por línea. Claves:
    /// `ensamble.tu`, `ensamble.usted`, `ensamble.usado`, `productos.tu`,
    /// `productos.usted`, `productos.usado`, `tu`, `usted`.
    #[serde(default)]
    pub textos: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModulosHoja {
    /// Promoción vigente de 2 años de garantía en equipos armados.
    #[serde(default = "default_true")]
    pub garantia_dos_anos: bool,
    pub modulos: Vec<ModuloHoja>,
}

/// Lo que recibe la hoja: un bloque ya resuelto (sin marcas).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BloqueHoja {
    pub id: String,
    pub titulo: String,
    pub lista: bool,
    /// El bloque lleva la tabla de pagos (solo «Cómo pagar»).
    pub con_tabla: bool,
    /// Líneas antes de la tabla (todas, si no lleva).
    pub introduccion: Vec<String>,
    /// Líneas después de la tabla.
    pub cierre: Vec<String>,
}
```

**API pública** (todas puras):

| Función | Qué hace |
|---|---|
| `ModulosHoja::por_defecto() -> Self` | Los cinco módulos con los textos de abajo y la promoción encendida |
| `ModulosHoja::load(get: impl Fn(&str) -> Option<String>) -> Self` | Lee la llave `KEY_MODULOS`; si falta o no se puede leer, devuelve `por_defecto()` |
| `ModulosHoja::to_json(&self) -> String` | El JSON que se guarda |
| `ModulosHoja::normalizada(&self) -> Self` | Recorta espacios; si falta algún fijo lo agrega con sus textos de fábrica; a los fijos les restituye su alcance y su formato; los fijos van primero y en su orden, los demás después |
| `ModulosHoja::validar(&self) -> Result<(), String>` | Las reglas de abajo |
| `ModulosHoja::bloques(&self, variante, trato, con_msi: bool, hay_usado: bool) -> Vec<BloqueHoja>` | Resuelve qué se imprime |

**`bloques`, regla exacta.** Para cada módulo, en orden:

1. No se imprime si `activo` es falso, o si el alcance no corresponde a la variante (`Ambos` corresponde a las dos).
2. Se busca el texto en `"{variante}.{trato}"` (por ejemplo `ensamble.usted`); si no existe, en `"{trato}"`. Si no existe ninguno, el módulo no se imprime en esa variante.
3. El texto se parte por renglones; cada línea se recorta y las vacías se descartan.
4. Una línea igual a `{tabla}` marca dónde va la tabla: lo de arriba va en `introduccion`, lo de abajo en `cierre`, y `con_tabla` es verdadero. Si no está la marca, todo va en `introduccion`. Si la marca está más de una vez, gana la primera y las demás se descartan.
5. Una línea que empieza con `{solo-msi}` se descarta si `con_msi` es falso; si no, solo se quita la marca.
6. En cada línea se reemplazan las marcas de garantía:

   | Variante y promoción | `{garantia}` | `{garantia_corta}` |
   |---|---|---|
   | Equipos armados, promoción encendida | `2 años (730 días naturales)` | `2 años` |
   | Equipos armados, promoción apagada | `1 año (365 días naturales)` | `1 año` |
   | Productos sueltos (siempre) | `365 días naturales` | `365 días` |

7. Si `hay_usado` es verdadero y existe el texto `"{variante}.usado"`, sus líneas (mismas reglas 3, 5 y 6) se agregan al final de `cierre`.

**`validar`, reglas y mensajes:**

| Regla | Mensaje de error |
|---|---|
| Título vacío o solo espacios | `Escribe el título del módulo.` |
| Título de más de 60 caracteres | `El título del módulo admite hasta 60 caracteres.` |
| Algún texto de más de 2,000 caracteres, de más de 30 líneas, o con una línea de más de 400 caracteres | `Un módulo admite hasta 30 líneas de 400 caracteres.` |
| Módulo que no es fijo y todos sus textos están vacíos | `El módulo «{título}» no tiene texto: escribe al menos uno o quítalo.` |
| `{tabla}` en un módulo que no es `pagar` | `La tabla de pagos ({tabla}) solo puede ir en «Cómo pagar».` |
| Más de `MAX_MODULOS_NUEVOS` módulos que no son fijos | `No se pueden agregar más de 10 módulos.` |
| Identificador fuera de `^[a-z0-9-]{1,40}$`, o repetido | `El identificador del módulo debe tener entre 1 y 40 letras minúsculas, números o guiones.` / `Hay dos módulos con el mismo identificador.` |

**Textos de fábrica** (son los de hoy, de `src/views/quote_text.ts`, con las marcas). Cópialos tal cual:

| id · título · alcance · formato | Clave | Texto |
|---|---|---|
| `incluye` · Qué incluye · Equipos · viñetas | `ensamble.tu` | Ensamble y acomodo de cables ⏎ Instalación y actualización de Windows 11 Pro ⏎ Pruebas de estrés y temperatura antes de enviar ⏎ Empaque con protección para envío ⏎ Envío gratis a todo México con número de guía para rastrearlo ⏎ Factura a tu nombre ⏎ {garantia_corta} de garantía por escrito |
| | `ensamble.usted` | igual, con «Factura a su nombre» |
| `pagar` · Cómo pagar · Ambos · párrafos | `tu` | El pago es completo al ordenar: con él compramos tus piezas y reservamos el precio. ⏎ Transferencia, efectivo en OXXO o tarjeta por enlace de pago. ⏎ {solo-msi}Con tarjeta también puedes pagar a meses: ⏎ {tabla} ⏎ {solo-msi}A meses el total es el mismo: no pagas intereses. |
| | `usted` | El pago es completo al ordenar: con él compramos sus piezas y reservamos el precio. ⏎ Transferencia, efectivo en OXXO o tarjeta por enlace de pago. ⏎ {solo-msi}Con tarjeta también puede pagar a meses: ⏎ {tabla} ⏎ {solo-msi}A meses el total es el mismo: no paga intereses. |
| `entrega` · Tiempo de entrega · Equipos · viñetas | `ensamble.tu` | Armado: 2 días hábiles a partir de tu pago. ⏎ Envío: 5 días hábiles más, con número de guía para rastrearlo. ⏎ Te enviamos fotos de la compra de tus piezas y del armado. |
| | `ensamble.usted` | Armado: 2 días hábiles a partir de su pago. ⏎ Envío: 5 días hábiles más, con número de guía para rastrearlo. ⏎ Le enviamos fotos de la compra de sus piezas y del armado. |
| `vigencia` · Vigencia · Ambos · párrafos | `tu` y `usted` (igual) | Los precios se mantienen fijos durante los 15 días naturales de vigencia. ⏎ Las piezas están sujetas a la existencia de nuestros proveedores. |
| `garantia` · Garantía · Ambos · párrafos | `ensamble.tu` | Tu equipo está cubierto por {garantia} de garantía por Nykniu sobre el ensamble, además de la garantía del fabricante de cada componente. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa. |
| | `ensamble.usted` | Su equipo está cubierto por {garantia} de garantía por Nykniu sobre el ensamble, además de la garantía del fabricante de cada componente. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa. |
| | `ensamble.usado` | Las piezas marcadas como usadas o reacondicionadas tienen 6 meses de garantía sobre esa pieza; el resto del equipo conserva sus {garantia_corta}. |
| | `productos.tu` | Tus productos están cubiertos por 365 días naturales de garantía por Nykniu, además de la garantía del fabricante de cada uno. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa. |
| | `productos.usted` | Sus productos están cubiertos por 365 días naturales de garantía por Nykniu, además de la garantía del fabricante de cada uno. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa. |
| | `productos.usado` | Las piezas marcadas como usadas o reacondicionadas tienen 6 meses de garantía sobre esa pieza; el resto conserva sus 365 días. |

(⏎ = salto de línea. Los cinco nacen activos.)

**Pruebas nuevas** (en `mod tests` de `quote_modules.rs`):

| Nombre | Qué prueba |
|---|---|
| `por_defecto_reproduce_los_textos_de_hoja` | Con todo encendido, `bloques` devuelve en `introduccion` y `cierre` **exactamente** los párrafos que hoy arma `construirHoja`, para los cuatro casos: equipos en tú, equipos en usted, productos en tú, productos en usted |
| `promocion_de_dos_anos_cambia_garantia_lista_y_usadas` | Con la promoción apagada: «Qué incluye» termina en «1 año de garantía por escrito», «Garantía» dice «1 año (365 días naturales)» y el aviso de usadas dice «sus 1 año». Encendida: «2 años…» en los tres. En productos sueltos no cambia nada |
| `solo_msi_desaparece_sin_meses` | Sin meses, «Cómo pagar» pierde «Con tarjeta también puedes pagar a meses:» y la nota de meses, y conserva la marca de tabla |
| `modulo_apagado_o_fuera_de_alcance_no_se_imprime` | Un módulo apagado no sale; «Qué incluye» y «Tiempo de entrega» no salen en productos sueltos |
| `la_tabla_parte_el_texto` | En «Cómo pagar», lo anterior a `{tabla}` va en `introduccion`, lo posterior en `cierre` y `con_tabla` es verdadero |
| `aviso_de_usadas_solo_con_piezas_usadas` | El texto `ensamble.usado` solo aparece cuando `hay_usado` es verdadero |
| `validacion_rechaza_modulos_incompletos` | Título vacío, módulo propio sin texto, `{tabla}` fuera de «Cómo pagar», línea de más de 400 caracteres e identificador repetido dan su mensaje |
| `normalizada_recompone_los_fijos_que_faltan` | Si se borra «Vigencia» o se cambia el alcance de un fijo, `normalizada` lo restituye y conserva los módulos propios al final |

**Verificación.** `cargo test`: 209 passed, 1 ignored.
**Commit.** `feat: dominio de módulos para la descripción final de la hoja, con la promoción de 2 años`

---

### Tarea 4 — Guardar los módulos y entregarlos con cada cotización

**Qué.** Los módulos se guardan en `settings`, se editan por tres comandos nuevos y cada cotización los recibe ya resueltos, listos para imprimir.

**`src-tauri/src/store.rs`** (junto a `quote_settings` / `set_quote_settings`, líneas 342-355):

```rust
pub fn quote_modules(&self) -> ModulosHoja { /* ModulosHoja::load sobre db::get_setting */ }
pub fn set_quote_modules(&mut self, m: ModulosHoja) -> Result<ModulosHoja, String> {
    let m = m.normalizada();
    m.validar()?;
    // db::set_setting(KEY_MODULOS, &m.to_json()); error de base → Err(String)
    Ok(m)
}
```

**`src-tauri/src/commands.rs`:**

```rust
#[derive(Serialize)]
pub struct ModulosHojaDto {
    pub garantia_dos_anos: bool,
    pub modulos: Vec<ModuloHoja>,
    /// Los textos de fábrica: para el botón «Restaurar texto original».
    pub originales: ModulosHoja,
}

#[tauri::command(async)]
pub fn get_quote_modulos(state: State<'_, SharedState>) -> CmdResult<ModulosHojaDto>

#[tauri::command(async)]
pub fn set_quote_modulos(state: State<'_, SharedState>, modulos: ModulosHoja) -> CmdResult<ModulosHojaDto>

/// Resuelve qué se imprimiría, sin guardar nada. Puro: no toma el estado.
#[tauri::command(async)]
pub fn quote_modules_vista(
    modulos: ModulosHoja,
    variante: Option<String>,   // "ensamble" | "productos"; sin valor, "ensamble"
    trato: Option<String>,      // "tu" | "usted"; sin valor, "tu"
    con_msi: bool,
) -> CmdResult<Vec<BloqueHoja>>
```

- `originales` siempre es `ModulosHoja::por_defecto()`.
- Registrar los tres en `src-tauri/src/lib.rs:60-128` (`tauri::generate_handler!`).

**`QuoteData` (commands.rs:1093-1100) gana `pub modulos: Vec<BloqueHoja>`,** que llenan los dos constructores:

| Constructor | Variante | `hay_usado` |
|---|---|---|
| `quote_data` (1102-1125) | `Ensamble` si la cotización tiene al menos una partida en el slot `cpu`; si no, `Productos` (misma regla que `src/views/quote.ts:100`) | alguna partida, de cualquier slot, con `used == true` |
| `direct_quote_data` (920-950) | `Productos` siempre | alguna partida con `used == true` |

`con_msi` es `!precio.pagos.is_empty()`; `trato` es `settings.trato`. La fecha de vencimiento, el trato y los módulos se leen en el mismo instante que el precio.

**Frontend y simulador:**

1. `src/types.ts`: tipos `AlcanceModulo` (`'ambos' | 'equipos' | 'productos'`), `ModuloHoja`, `ModulosHoja`, `ModulosHojaDto` (los módulos más `originales`), `BloqueHoja`; `QuoteData` gana `modulos: BloqueHoja[]`. Los identificadores de Rust llegan en `snake_case` (`ambos`, `equipos`).
2. `src/api.ts`: `getQuoteModulos`, `setQuoteModulos(modulos)` (argumento `{ modulos }`) y `quoteModulosVista(modulos, variante, trato, conMsi)` (argumentos `{ modulos, variante, trato, conMsi }`).
3. `src/mock.ts`: los tres comandos; `normalizada`, `validar` y `bloques` con las mismas reglas (comentario `// Misma regla que…`); los módulos guardados en memoria; y `modulos` en las respuestas de `quoteData` y `directQuoteData`.

**Pruebas nuevas** (en `src-tauri/src/store.rs`):

| Nombre | Qué prueba |
|---|---|
| `modulos_se_guardan_y_se_releen_completos` | Se guarda un módulo propio y al menos un fijo apagado; `quote_modules()` los devuelve; un `AppState` nuevo sobre la misma base los lee igual |
| `set_quote_modules_rechaza_invalidos_y_no_guarda` | Un módulo propio sin texto da error y lo guardado no cambia |
| `quote_data_trae_los_bloques_resueltos` | (a) ensamble con procesador, con meses y promoción encendida: cinco bloques con los títulos de fábrica y «2 años» en Garantía; (b) sin meses: «Cómo pagar» pierde las líneas de meses; (c) con una partida usada: el aviso llega en `cierre`; (d) ensamble sin procesador: variante productos, sin «Qué incluye»; (e) `direct_quote_data`: variante productos |

**Verificación.** `cargo test`: 212 passed, 1 ignored. `npm run build` verde. Si existe en esta máquina, correr el auditor de argumentos: `python3 -I "data/raw/cva-feed-2026-12-05/clasificador-v2/auditar_argumentos.py" "<raíz del repo>"` → 0 discrepancias.
**Commit.** `feat: los módulos de la hoja se guardan en ajustes y viajan resueltos con cada cotización`

---

### Tarea 5 — La hoja imprime los módulos

**Qué.** `construirHoja` deja de armar los cinco bloques fijos y recorre `op.modulos`. Con los módulos de fábrica el resultado debe ser idéntico al de hoy.

1. **`src/views/hoja.ts:26-40`:** `OpcionesHoja` gana `modulos: BloqueHoja[]`.
2. **`src/views/hoja.ts:256-269`:** cambiar los cinco `block(...)` fijos por un recorrido de `op.modulos`. Cada bloque sigue siendo un hijo directo de `.quote-sheet` con la clase `q-cut` (así la paginación no cambia):
   - `el('h3', { class: 'q-block-title' }, b.titulo)`;
   - `introduccion`: si `b.lista`, un `ul.q-list` con un `li` por línea; si no, un `p` por línea;
   - si `b.con_tabla`: la tabla de pagos (la de la tarea 2) y, en un solo `p.q-pay-note`, las líneas de `cierre` seguidas de los ajustes de centavos con asterisco (como hoy en 236-238);
   - si no lleva tabla: un `p` por cada línea de `cierre`.
3. **`src/views/quote_text.ts`:** `QuoteTexts` se queda con `factura`, `notaIva`, `descuentoContado`, `mesesSinIntereses`, `ultimoPago` y `despedida` (ninguno depende de la variante: `quoteTexts` pierde su segundo parámetro). De `ROTULOS` salen `incluye`, `pagar`, `entrega`, `vigencia` y `garantia` (los títulos ahora vienen de los módulos). `VarianteHoja` se conserva solo si alguien lo sigue usando.
4. **`src/views/quote.ts:146-154` y `src/views/direct_quote_view.ts:74-76`:** pasar `modulos: data.modulos`.

**Verificación.** `npm run build` verde. En el navegador: antes de la tarea, exporta el PNG de una cotización de ensamble y el de una individual; después de la tarea, exporta los mismos: **idénticos**. Para probarlo, apaga un módulo desde la consola con `set_quote_modulos` (o espera a la tarea 6).
**Commit.** `feat: la hoja arma su descripción final a partir de los módulos`

---

### Tarea 6 — Ajustes → Cotización: interruptor de meses, módulos y promoción

**Qué.** La pestaña Cotización de Ajustes gana el interruptor de meses y una tarjeta de módulos. Referencia visual: `docs/propuestas/cotizaciones.html?vista=promociones` (imagen: `docs/propuestas/cotizaciones-promociones.png`). Los textos de la interfaz son los de esa propuesta.

**A. Interruptor de meses** (tarjeta «Pagos a meses», `src/views/settings.ts:787-819`):

1. Primera fila: casilla **«Ofrecer meses sin intereses»**, marcada si `cfg.meses.length > 0`. Ayuda debajo: «Apagado: la hoja va al precio de Ganancias, en un solo pago, sin descuento de contado.»
2. Sin marca: destilda todos los plazos y deshabilita los plazos, la comisión, el redondeo y su alcance. **Guardan su valor**: `leer()` (692-704) manda `meses: []` solo cuando el interruptor está apagado; la comisión y el redondeo se mandan como estén.
3. Al volver a marcar: se rehabilitan los controles y se restauran los plazos que había; si no había ninguno, 3 y 6.
4. `paintMeses` (625-630): con cero marcados dice « (apagados)».
5. Ayuda final (810-818): reescribir en tres frases: el precio trae cargada la comisión del plazo más largo activo (hoy N × X % = Y %); sin plazos no hay carga ni descuento y se paga en una sola exhibición; el redondeo solo aplica con meses activos.

**B. Módulos** (tarjeta nueva **«Módulos de la descripción»**, entre «Pagos a meses» y «Datos que salen en la cotización»: hoy el corte está en las líneas 819-820). Va en un archivo nuevo, `src/views/quote_modules_ui.ts`, para no engordar `settings.ts`:

```ts
export function seccionModulos(
  cfg: ModulosHojaDto,
  ctx: { trato: () => Trato; conMsi: () => boolean },
): { node: HTMLElement; leer: () => ModulosHoja }
```

Contenido de la tarjeta:

1. **Promoción:** casilla «Promoción vigente: 2 años de garantía en equipos armados» + «Apagada, la hoja imprime "1 año (365 días naturales)".»
2. **Lista de módulos**, un renglón por módulo: interruptor de activo, título, alcance en letras («Solo equipos armados» / «Solo productos sueltos» / «Todas las cotizaciones»), «Editar» y, en los propios, «Quitar». Los fijos no tienen «Quitar». El renglón en edición se resalta.
3. **«＋ Agregar módulo»:** crea uno propio activo, con título «Nuevo módulo», alcance «todas», formato párrafos, sin textos e identificador `modulo-` + `Date.now().toString(36)`; abre su editor. Sin texto no pasa la validación, así que «Guardar» avisa hasta que se escriba algo.
4. **Editor del módulo elegido:**
   - Título (máximo 60 caracteres).
   - «Sale en» y «Formato»: radios solo en los módulos propios; en los fijos, texto fijo.
   - «Texto para»: un selector con las combinaciones que el módulo admite. Garantía: equipos en tú, equipos en usted, aviso de usadas, productos en tú, productos en usted y aviso de usadas (productos). «Qué incluye» y «Tiempo de entrega»: equipos en tú y en usted. «Cómo pagar» y «Vigencia»: tú y usted. Propios: tú y usted. Al abrir, se selecciona la del trato actual.
   - Un `textarea`: un párrafo por línea.
   - Ayuda del módulo: en Garantía, «`{garantia}` toma el plazo de la promoción: ahora "2 años (730 días naturales)".»; en «Cómo pagar», «Una línea `{tabla}` marca dónde va la tabla de pagos. Las líneas que empiezan con `{solo-msi}` solo salen con meses sin intereses activos.»; en los demás, «Un párrafo por línea.»
   - «Restaurar texto original»: solo en los fijos; repone los textos de `cfg.originales` para ese módulo.
5. **«Así queda al final de la hoja»:** vista previa de los bloques que devolvería `quoteModulesVista(leer(), variante, tratoActual, conMsiActual)`, con un selector «Equipos armados / Productos sueltos». Se pinta en una caja blanca que reutiliza las clases de la hoja (`q-block`, `q-block-title`, `q-list`); el bloque con tabla muestra «(aquí va la tabla de pagos)». Con pausa de 200 ms y «gana la última respuesta», igual que `repintarVista` (731-744).
6. **Guardar** (botón único, 759-781): primero `api.setQuoteModulos(modulos.leer())` y después `api.setQuoteSettings(leer())`. Si los módulos dan error: se muestra, no se guardan los pagos y el editor sigue abierto. El mensaje de éxito no cambia.
7. **`src/styles.css`:** reutilizar `.card`, `.form-row`, `.input`, `.filter-check`, `.group-details` y `.rate-rows`. Agregar solo lo de la lista de módulos (`.mod-row`, `.mod-editor`) y la caja de vista previa (`.sheet-preview`), con los tokens y radios existentes.

**Verificación.** `npm run build` verde. En el navegador: cada punto de la sección 4 que se pueda hacer con el simulador (los puntos 1, 3, 5 al 12).
**Commit.** `feat: ajustes de cotización con interruptor de meses sin intereses, módulos editables y promoción de garantía`

---

### Tarea 7 — Cierre: README

1. Insignia de pruebas (`README.md:13`): 196 → 212.
2. Donde explica los meses sin intereses (`README.md:320-343` y el diagrama de 286): decir que se apagan dejando sin plazos, y que entonces la hoja va al precio de Ganancias en un solo pago.
3. Subsección nueva «Módulos de la descripción y promociones»: los cinco módulos, las marcas (`{garantia}`, `{garantia_corta}`, `{solo-msi}`, `{tabla}`), la promoción de 2 años y dónde se edita.
4. Si el README afirma en algún lugar que la comisión mínima es mayor que 0 o que los plazos no pueden quedar vacíos, corregirlo.

**Verificación.** `cargo test` y `npm run build` en verde; los números del README coinciden.
**Commit.** `docs: meses sin intereses apagables y descripción por módulos`

---

## 4. Smoke de escritorio (lo hace el usuario)

**Antes:** respaldar `presupuestos.db`. Este plan no migra, pero si todavía no has abierto una compilación con el catálogo unificado, la app migrará a v14 al arrancar.

1. Ajustes → Cotización: «Ofrecer meses sin intereses» está marcada y la vista previa coincide con la de hoy.
2. «Guardar» sin tocar nada: la hoja del paso 3 queda idéntica (mismos bloques, mismos textos, mismo precio).
3. Apagar los meses → Guardar: la vista previa dice «apagados». Una cotización de ensamble muestra «Cómo pagar» de una fila y «Los precios ya incluyen IVA.»; su total es el de Ganancias. Exporta el PDF.
4. La nota de venta de esa cotización solo ofrece «De contado».
5. Volver a encender: se restauran 3 y 6 y la hoja vuelve a cargar la comisión.
6. Apagar la promoción → Guardar: un equipo armado dice «1 año (365 días naturales)» y «1 año de garantía por escrito»; una cotización de productos sueltos sigue en 365 días. Volver a encender.
7. Apagar «Tiempo de entrega»: desaparece de la hoja y el PDF repagina sin cortar un bloque.
8. Agregar un módulo propio con texto: sale al final, antes de la despedida. Quitarlo.
9. Cambiar el título de «Vigencia» a «Validez de precios»: aparece con el nuevo título en la hoja.
10. Editar el texto de «Garantía» y pulsar «Restaurar texto original».
11. Una cotización con pieza usada: sale el aviso con «2 años».
12. **Corrección:** comisión 0 % → Guardar → salir y volver a entrar a Ajustes: sigue en 0.
13. **Corrección:** comisión 20 con 18 meses → Guardar: rechaza con «La comisión cargada (mensual × plazo más largo) debe ser menor al 100%.»

---

## 5. Fuera de alcance

- **Meses sin intereses por cotización** (decisión E). Si llega a hacer falta, es una columna en `assemblies` y `direct_quotes` y un interruptor en el paso Cotización.
- **Reordenar los módulos** (decisión H).
- **Las leyendas de la nota de venta**: siguen fijas en `src/views/sale.ts:38-43` y `direct_note.ts`, con su contradicción de garantía. Trabajarlas es otro plan.
- **Que cada cotización guarde cómo se imprimió** (textos, trato, precio). Hoy, como siempre, se imprime con lo de hoy.
- **La vigencia impresa**: la hoja sigue diciendo «15 días» para todas las cotizaciones.
