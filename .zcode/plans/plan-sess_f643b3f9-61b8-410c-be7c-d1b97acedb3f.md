# Cotización individual: flujo de «Ventas» en 3 pasos

## Contexto

Hoy «Venta individual» es una sola pantalla (`src/views/sale_direct.ts`) con búsqueda, carrito, ganancia, números de serie y la nota de venta. El carrito vive solo en la sesión (`state.cart` de `main.ts`) y se pierde al cerrar la app; la nota se emite sin cotización ligada y siempre al precio base (de contado). Los clientes que pagan con tarjeta a meses no tienen cómo ver meses sin intereses ni el descuento de contado en una hoja.

Con tus cuatro decisiones: la sección **«Ventas»** pasa a ser un flujo con barra de pasos — **1 Carrito → 2 Cotización → 3 Nota de venta** —; las cotizaciones individuales **se guardan** con folio y cliente; su hoja **no lleva bloques de armado**; y la nota lleva **el importe elegido al emitir** (de contado o a meses), en ambos flujos.

## Cómo queda

**Barra lateral**
```
VENTAS
  ① Carrito
  ② Cotización
  ③ Nota de venta
```
Barra de pasos: «Paso N de 3 · #folio · cliente». Los parámetros de ganancia se siguen compartiendo con Ganancias.

**Paso 1 · Carrito**
- Selector de cotizaciones individuales en dos grupos: «Sin nota emitida» y «Con nota emitida», con búsqueda por folio o cliente.
- «Nueva cotización» pide el cliente (obligatorio, como el Personalizado de ensambles). Todo lo demás es lo de hoy: búsqueda por marca y texto, tabla con cantidades, ganancia y desglose. Se añade el chip «USADO» por renglón; un producto dado de alta como usado nace marcado.

**Paso 2 · Cotización**: la misma hoja que la de ensamble, con estas diferencias.

| Parte | Ensamble | Individual |
|---|---|---|
| «Qué incluye», «Tiempo de entrega», fila de Windows | sí | **no** |
| Garantía | 2 años sobre el ensamble | **365 días** sobre los productos |
| «Atiende» | nombre del ensamble | campo propio de la cotización |

Textos propuestos para la garantía de productos (ajústalos si quieres):
- «Tus productos están cubiertos por 365 días naturales de garantía por Nykniu, además de la garantía del fabricante de cada uno. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa.»
- Con piezas usadas: «Las piezas marcadas como usadas o reacondicionadas tienen 6 meses de garantía sobre esa pieza; el resto conserva sus 365 días.»

Encabezado, tabla con «Costo con IVA», totales, «Cómo pagar», «Vigencia», despedida, pie y paginación son los mismos. Sin los bloques de armado la hoja es más corta: aquí sí entra en juego el modo compacto y una cotización de pocos productos cabe en una página.

**Paso 3 · Nota de venta**: lo de hoy (números de serie opcionales, número de nota, emitir, exportar) más un interruptor **«Importe de la nota: ( ) De contado ( ) A meses»**, con la suma al lado en cada caso. Al emitir, la nota queda ligada al folio de la cotización.

**Nota de ensamble** (paso 4 del otro flujo): recibe el mismo interruptor. Hoy va siempre al precio base; con «A meses» va al precio cargado de la hoja.

## Plan de implementación

### 1. Hoja compartida (refactor sin cambio de comportamiento)
- Sacar de `src/views/quote.ts` a un módulo nuevo `src/views/hoja.ts`: la construcción de la hoja, la paginación por bloques (`unidadesDe`, `iniciosDePagina`), el modo compacto y los exports. `quote.ts` queda delgado y ambos flujos usan lo mismo.
- `quote_text.ts`: textos de la variante «productos» (garantía y su párrafo de usados).

### 2. Cotización individual: dominio, base y comandos (migración v12)
- **Dominio** (`domain/direct_quote.rs`): `DirectQuote { id, quote_number, client_name, attended_by, created_at, updated_at, items, note_number }` con `DirectQuoteItem { component_id, quantity, used }`.
- **Base**: tablas `direct_quotes` y `direct_quote_items` (con llave foránea y borrado en cascada); `sale_notes.direct_quote_id` para ligar la nota.
- **Estado** (`store.rs`): alta, lista, lectura, partidas (tope por existencia vendible, como el carrito de hoy), cliente, quién atiende, folio con el **mismo contador** de cotizaciones (DDMMYY-N, así no se repite entre flujos) y borrado — bloqueado si ya tiene nota emitida.
- **Comandos**: los anteriores más `direct_quote_data(id, percent, target)`, que devuelve en una llamada ganancias + ajustes + precio cargado, igual que `quote_data`. `record_sale_note` recibe la cotización individual y le registra su nota.
- **Pruebas**: ida y vuelta en base, tope de existencia, folio consecutivo compartido, nota ligada, borrado bloqueado con nota.

### 3. Flujo de 3 pasos
- `main.ts`: la sección «Ventas» se declara como flujo; la barra de pasos se generaliza para el flujo que contenga la pestaña activa. El carrito de sesión (`state.cart`) desaparece: la selección es la cotización individual.
- `sale_direct.ts` se parte en tres vistas: `direct_cart.ts` (paso 1, con selector y alta), `direct_quote_view.ts` (paso 2) y `direct_note.ts` (paso 3).

### 4. Importe de la nota
- Ambas notas reparten el precio del renglón entre las unidades con el último absorbiendo centavos (misma regla que hoy), tomando el precio base o el cargado según el interruptor.

### 5. Quién atiende
- Ajuste nuevo y opcional en Ajustes → Cotización: «Atiende por defecto (cotizaciones individuales)». Se copia al crear cada cotización y se edita en el paso 2.

### 6. Cierre
Mock del navegador al día, `docs/esquema.mmd` (v12), README, `graphify update .` y memoria del proyecto.

## Decisiones que tomé (dime si cambias alguna)
- Las cotizaciones individuales **no caducan** internamente; la hoja imprime su vigencia de 15 días igual que la de ensamble.
- El selector las agrupa por «con o sin nota emitida», no por tipo o vigencia.
- «Atiende» default viene de Ajustes en vez de pedirse en cada alta.
- El primer paso se llama «Carrito»; «Venta individual» deja de ser el nombre de la pantalla.

## Commits
Uno por paso (1 a 6), en español estilo conventional, con push y `graphify update .` después de cada uno; `git add` explícito. No compilo hasta que me digas.

## Verificación (cuando digas)
- `npm run build`, `cargo check` y `cargo test` (hoy 94 en verde).
- En el navegador con el mock: crear una cotización individual con un monitor, un producto usado y una licencia; ver en el paso 2 la hoja de una página sin bloques de armado y con la garantía de 365 días; exportar el PDF con pie; en el paso 3 cambiar el interruptor y comprobar que la nota cambia de importe y queda ligada al folio; repetir el interruptor en la nota de ensamble; y que la cotización de ensamble siga saliendo idéntica tras el refactor.