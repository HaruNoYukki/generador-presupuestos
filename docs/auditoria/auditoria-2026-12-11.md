# Auditoría del Generador de Presupuestos — 11 de diciembre de 2026

> **Examen de solo lectura** sobre el commit `52ffb74` (rama `main`). No se compiló ni se ejecutó nada.
>
> **De dónde salen las cifras.** Las de la base del usuario vienen de abrirla en modo solo lectura (`file:…?mode=ro`), sin nombres de clientes en este documento. El tamaño de los mensajes entre Rust y la interfaz se calculó con un script en Python que imita la serialización de Rust sobre esas mismas filas (aproximado al ±5 %). Los **tiempos son estimaciones por leer el código**, marcadas como tales: nadie los midió en la máquina del usuario.

---

## 1. Lo que importa primero

| # | Hallazgo | Evidencia | Se corrige en |
|---|---|---|---|
| 1 | **El carrito de ventas se rompe si un resultado está agotado.** Lee un campo `stock` que el backend ya no envía; al no encontrarlo lanza un error y los resultados nunca se pintan. | `src/views/direct_cart.ts:119`, `src/types.ts:174` | Plan de rendimiento, tarea 1 |
| 2 | **Todas las órdenes pasan por un solo candado y las descargas de CVA y la llamada a la IA se hacen sin soltarlo.** Mientras corren, la app entera espera. La llamada a la IA no tiene límite de tiempo: puede colgar hasta reiniciar. | `src-tauri/src/store.rs:1753`, `commands.rs:283` y `:990`, `store.rs:450` y `:913`, `ai.rs:35-38` | Plan de rendimiento, tarea 3 |
| 3 | **La lista de productos pesa ≈16.4 MB y se reenvía completa al arrancar y cada vez que se guarda un producto.** Un 93 % son llaves, nulos y datos duplicados. | `commands.rs:139-157`, `src/main.ts:282-293` | Plan de rendimiento, tarea 6 |
| 4 | **En el Catálogo se reconstruyen hasta 400 renglones por cada tecla**, sin pausa, y la tabla se pinta dos veces al abrir. | `src/views/catalog.ts:122-175`, `:182-189`, `:255-263` | Plan de rendimiento, tarea 5 |
| 5 | **Tras «Actualizar cotización» la app no recarga el catálogo**: precios y existencias quedan viejos en todos los apartados hasta el siguiente importe. | `src/views/assembly.ts:844-860` | Plan de rendimiento, tarea 2 |
| 6 | **«Eliminar» borra de verdad, sin confirmación, junto a «Renombrar».** Si falla, no se entera. Una cotización con nota de venta también se borra y la nota queda apuntando a nada. No existe archivar ni deshacer. | `assembly.ts:1138-1143`, `store.rs:1038-1044`, `db.rs:2440-2442` | Plan de cotizaciones |
| 7 | **El campo «Nombre» de la cotización se imprime como «Atiende:».** De las 46 cotizaciones, 26 tienen nombre de persona y 30 no tienen cliente. | `src/views/quote.ts:151`, `src/views/hoja.ts:252` | Plan de cotizaciones |
| 8 | **Los meses sin intereses no se pueden apagar.** Además: la comisión de 0 % no se guarda, y una comisión cargada de 100 % o más deja todas las hojas en blanco sin avisar al guardar. | `domain/quote.rs:253-256`, `:152-155`, `:403-411` | Plan de MSI y módulos, tarea 1 |
| 9 | **La fecha «Vence» de la hoja ignora la cotización**: siempre imprime hoy + 15 días. Una cotización vencida se exporta con aspecto de vigente. | `src/views/hoja.ts:136-137`, `src/views/quote_text.ts:15` | Plan de cotizaciones (decisión K: la vencida ya no se exporta) |
| 10 | **La garantía se contradice entre documentos**: la hoja promete 2 años al equipo armado y la nota de venta imprime «un año… 365 días». | `quote_text.ts:145-147`, `src/views/sale.ts:38-43` | Fuera de alcance por ahora (§9) |
| 11 | **Los botones no se deshabilitan mientras trabajan**: un doble clic crea dos cotizaciones, quema dos folios o paga dos tandas de la IA. Y las respuestas de dos clics rápidos pueden llegar cruzadas. | `assembly.ts:1061-1074`, `:1092-1096`, `src/views/quote.ts:203-219`, `settings.ts:966-982` | Plan de rendimiento, tareas 4 y 7 |
| 12 | **La app instalada es del 4 de diciembre**: no trae los 14 cambios del catálogo unificado (del 9 al 11 de diciembre). | `/Applications/Generador de Presupuestos.app`, compilada el 4-dic 19:20 | Recompilar al terminar |

---

## 2. Cómo se examinó

- **Grafo del código** con graphify (1,982 nodos, 4,977 aristas) para ubicar módulos, y lectura directa de cada archivo citado.
- **Cuatro repasos de solo lectura** (nombres de la cotización, ciclo de vida, meses sin intereses y textos, rendimiento). Las líneas que citan los planes se volvieron a comprobar una por una sobre `52ffb74`.
- **La base del usuario, en solo lectura**, para dimensionar: cuántas cotizaciones hay, cuántas están vencidas, cuántos nombres parecen de persona y cuánto pesa la lista de productos.
- **Lo que no se hizo a propósito:** no se abrió la app de escritorio (migraría la base a v14), no se ejecutaron pruebas y no se midió en la máquina real.

---

## 3. La base del usuario (solo lectura, 11 de diciembre)

| Qué | Cuánto |
|---|---|
| Versión del esquema | **13** (aún no ha abierto una compilación con la migración v14 del catálogo unificado) |
| Productos / ofertas | 9,493 / 9,853 (arroba 1,046 · CVA 8,785 · PCH 22) |
| Cotizaciones | **46**: 38 personalizadas (**26 vencidas**, 12 vigentes) y 8 preensambles vigentes |
| Renglones de cotización / cotizaciones individuales / notas | 319 / 1 (sin folio ni renglones) / 0 |
| Ajustes de cotización | comisión 1.7 %, meses 3 y 6, trato «usted», redondeo a la centena encendido en ambos |
| Nombres | Las 46 tienen nombre; **30 no tienen cliente**; 26 tienen nombre que parece de persona; 20 parecen descripción o alias |

**Lo que esto dice.** Más de la mitad de las cotizaciones de la lista (26 de 46) están vencidas. En la mayoría de las personalizadas el usuario escribió el nombre de una persona donde la app decía «Nombre de la cotización», y el cliente quedó vacío: la hoja de esas cotizaciones imprime a la persona bajo «Atiende:» y «—» bajo «Para:».

**La lista de productos.** El mensaje de `list_components` con estas filas mide ≈16.4 MB: 1,723 bytes por producto de promedio (máximo 2,876). La descripción y la marca juntas —el texto real— suman 1.09 MB. El resto son las 15 especificaciones en null (dos veces: las corregidas y las de la lista), la oferta repetida dentro y fuera de `offers[]`, y campos que ninguna lista lee.

---

## 4. Cotizaciones: por qué los nombres confunden

| Problema | Dónde |
|---|---|
| La hoja recibe el nombre de la cotización como quien atiende | `src/views/quote.ts:146-154` (`atiende: asm.name`) |
| El alta pide «Nombre de la cotización (p. ej. Oficina Básica)» y debajo «Nombre del cliente», sin rótulo en el primero | `src/views/assembly.ts:1015-1081` |
| El ejemplo del campo es una cosa («Oficina Básica») pero el valor se imprime como si fuera una persona | `assembly.ts` (alta) → `quote.ts:151` → `hoja.ts:252` |
| «Cliente» tiene tres nombres según la pantalla: «Cliente» (alta), «Cliente para esta cotización» (paso Cotización), «Atiende por defecto (cotizaciones individuales)» (Ajustes) | `assembly.ts`, `quote.ts:181-197`, `settings.ts:828` |
| «Quién atiende» solo existe como dato propio en las ventas individuales; en las cotizaciones de ensamble nunca se captura | `domain/quote.rs:78-81`, `store.rs:763-781` |
| Un preensamble se queda con el último cliente al que se le exportó | `quote.ts:195` |
| «Duplicar» añade «(personalizado)» al nombre aunque el origen ya sea personalizado, y se puede apilar | `store.rs:790` |
| Las listas, la barra de pasos y Ganancias muestran el nombre, no el cliente; el buscador solo encuentra por folio | `assembly.ts:970-975`, `src/main.ts:162-166`, `src/views/profit.ts:223` |

**Conclusión del diagnóstico.** Hay tres conceptos distintos compartiendo dos campos. El plan los separa: **Cliente** (a quién va: «Para:»), **Atiende** (quién vende: «Atiende:») y **Referencia** (cómo encontrarla en la lista; no se imprime). En las plantillas la referencia es el «Nombre de la plantilla».

## 5. Cotizaciones: cómo viven, vencen y se borran hoy

| Hallazgo | Dónde |
|---|---|
| No existe «archivada»: la tabla no tiene ninguna columna de estado | `src-tauri/src/db.rs:79-89` |
| El estado se calcula (nunca se guarda): personalizado vence 15 días después del alta; preensamble el día 1 del mes siguiente; «En fabricación» no vence | `src-tauri/src/domain/assembly.rs:169-188`, `:252-261` |
| Vencida solo impide una cosa: emitir la nota de venta | `assembly.rs:263-266`, `store.rs:1243-1251` |
| Confirmar y asignar folio no revisan si está vencida | `store.rs:1002-1012`, `:1312` |
| «En fabricación» revive una vencida sin avisar | `store.rs:809-819` |
| Renovar una plantilla solo se alcanza desde el asistente «Actualizar», borra la fecha de alta y decide con el estado que tenía la cotización **al abrir** el asistente | `store.rs:825-843`, `src/views/assembly.ts:782` |
| El selector es un menú nativo con cuatro grupos fijos; las vencidas están a la vista; el buscador solo encuentra por folio; al borrar, se elige la primera de cualquier estado | `assembly.ts:683-688`, `:968-998`, `:690-694`, `:53-56` |
| La lista no tiene límite ni paginación, y cada cambio vuelve a validar todas las cotizaciones | `db.rs:2444-2450`, `commands.rs:384-387` |
| «Vence» impreso es siempre hoy + 15 días, aunque la cotización sea una plantilla con otra vigencia o ya esté vencida | `src/views/hoja.ts:136-137`, `src/views/quote_text.ts:171-176` |
| La fecha de vencimiento se muestra en formato ISO en la interfaz y con fecha larga en la hoja | `assembly.ts:734`, `hoja.ts:249-251` |
| «Hoy» se toma en hora local y la fecha de alta está en UTC: cerca de medianoche puede diferir un día | `store.rs:833`, `assembly.rs:248` |
| La nota de venta guarda el id de la cotización sin llave foránea: borrar la cotización no toca la nota | `db.rs:90`, `db.rs:2440-2442` |
| En la venta individual «Eliminar» tampoco pide confirmación, y avisa al resto de la app **antes** de recargar: con un id que ya no existe | `src/views/direct_cart.ts:216-227`, `src/main.ts:233-238` |
| Ninguna prueba cubre `delete_assembly` | `store.rs:1038-1044` |

## 6. Meses sin intereses y textos de la hoja

| Hallazgo | Dónde |
|---|---|
| No se pueden apagar: la validación rechaza la lista vacía, al cargar se restauran 3 y 6, y el precio falla sin plazos | `domain/quote.rs:253-256`, `:156-159`, `:403-405` |
| Una comisión de 0 % pasa la validación pero al cargar se descarta y regresa al 1 % | `quote.rs:152-155` |
| Una comisión **cargada** de 100 % o más no se revisa al guardar (20 % × 18 meses = 360 %): «Guardar» dice que sí y después ninguna hoja se puede calcular | `quote.rs:246-270` contra `:409-411` |
| El simulador del navegador rechaza comisiones válidas de dos decimales (0.07, 1.1…) por redondeo de coma flotante | `src/mock.ts:183` |
| La descripción final está escrita en el código: cinco bloques fijos más la despedida; nada de eso se puede apagar ni editar | `src/views/hoja.ts:256-269`, `src/views/quote_text.ts:97-156` |
| «2 años» de garantía aparece en tres textos distintos, que habría que cambiar a mano si la promoción termina | `quote_text.ts:110`, `:145-147`, `:151` |
| Ninguna cotización guarda cómo se imprimió: si mañana cambian el trato, un texto o el precio, la misma cotización se imprime distinta | `src/views/hoja.ts:133-137` |
| La hoja promete 2 años al equipo armado; la nota de venta imprime «garantía de un año… 365 días naturales» y «todos nuestros componentes son completamente nuevos» aunque haya piezas usadas | `quote_text.ts:145-147`, `src/views/sale.ts:38-43` |
| La nota de venta no lee los ajustes (no lleva cliente, RFC ni fechas) y sus leyendas mezclan «su» con «tu» | `sale.ts:38-43` |
| «1 meses sin intereses» no tiene singular | `quote_text.ts:120` |

## 7. Rendimiento: hallazgos

«Verificado» = leído en el código. «Estimado» = tiempo que nadie midió.

| ID | Dónde | Qué pasa | Confianza |
|---|---|---|---|
| R01 | `store.rs:1753`, `commands.rs:283`, `:990`, `:659`, `store.rs:450`, `:913`, `:712`, `ai.rs:35-38` | Un único `Mutex` envuelve toda la app y se sostiene durante cada descarga HTTP (CVA por grupo y por SKU, la IA). CVA permite hasta 120 s por consulta (`cva_feed.rs:253`) y la IA no tiene tope | Verificado |
| R02 | `src/views/direct_cart.ts:119`, `src/types.ts:174` | `c.stock` ya no existe en lo que manda Rust; con existencia 0 la expresión lanza y la búsqueda o el carrito dejan de pintarse. El simulador sigue mandando `stock`, por eso en el navegador no se ve | Verificado (no ejecutado) |
| R03 | `commands.rs:139-157`, `:36-41`, `src/api.ts:137-142`, `src/main.ts:282-293`, `:311-314` | 16.4 MB al arrancar y tras cada importe, cambio de T.C., tanda de IA y **cada vez que se guarda un producto**. Cada llamada clona todo el catálogo, lo serializa, lo copia por IPC y lo parsea en JS | Verificado; costo en tiempo estimado |
| R04 | `src/views/catalog.ts:83-107`, `:122-175`, `:182-189`, `:255-263` | Hasta 400 renglones con chips e íconos por tecla, sin pausa, y la tabla se pinta dos veces al abrir | Verificado; 60–200 ms por tecla estimado |
| R05 | `src/views/assembly.ts:844-860` | El asistente actualiza precios en la base pero no recarga la lista compartida | Verificado |
| R06 | `assembly.ts:78-113`, `:518-523` | Cada clic en una cantidad dispara 5 viajes; sin estado de ocupado; los botones de ± leen una cantidad capturada antes del clic | Verificado |
| R07 | `src/views/direct_cart.ts:260-310`, `:492` | Al agregar un producto se reconstruye la vista entera, incluido el campo de búsqueda | Verificado |
| R08 | `src/views/hoja.ts:276-279`, `:383-385` | Exportar corre `html2canvas` de forma síncrona: la ventana se congela (0.5–1.5 s estimado) y los botones siguen activos | Verificado |
| R09 | `store.rs:616-629`, `commands.rs:609` | La importación hace unas 18 sentencias por producto y parsea el Excel con el candado puesto | Verificado; 2–6 s estimado por importe |
| R10 | `src/main.ts:71-76`, `:303-306`, `src/views/settings.ts:112-125` | Cada cambio de pestaña reconstruye la vista; el arranque de Ajustes encadena ~9 lecturas en serie | Verificado |
| R11 | `src/ui.ts:52-73`, `assembly.ts:1138-1143` | Los modales no reaccionan a Escape ni ponen el foco; varios clics no tienen `try/catch` y sus errores se pierden | Verificado |
| R12 | `src-tauri/Cargo.toml:44`, `store.rs:779`, `:1018`, `:1041` | `panic = "abort"` más `.expect` en escrituras: un fallo de base tumba la app sin mensaje | Verificado |
| R13 | `src/views/catalog.ts:30-51`, `:122-175` | Tres halos de `blur(120px)` a pantalla completa y dos barras con `backdrop-filter` | Verificado; impacto estimado |

**Los que se quedan para una segunda vuelta** (bajo impacto o alto riesgo): recarga puntual al editar un producto, mapas en memoria para la importación, halos de CSS, cambiar `.expect` por errores, y mover el trabajo de base a un hilo aparte.

---

## 8. El plan de Fase 1 que seguía sin ejecutarse

`docs/auditoria/plan-fase-1-cva-y-ux.md` fue escrito sobre `e2656e8` con 112 pruebas. Ya está desfasado y varias de sus tareas se hicieron o se traslapan con estos planes. Estado de sus 11 tareas:

| Tarea de Fase 1 | Estado | A dónde va |
|---|---|---|
| A1 · `fetch_items` deja de culpar al horario | Pendiente | Plan de rendimiento, tarea 3 |
| A2 · SKUs con coma: consultar por la base | **Hecha** (el catálogo unificado trajo `query_code`) | — |
| A3 · Un SKU no encontrado no tumba la actualización | **Hecha** (ya cuenta «no encontrados» y sigue) | — |
| A4 · Asistente «Actualizar»: estado al momento | Pendiente | Plan de rendimiento, tarea 2 |
| A5 · Consultas de CVA fuera del candado | Pendiente | Plan de rendimiento, tarea 3 |
| A6 · Corregir la afirmación del horario | Pendiente | Plan de rendimiento, tarea 3 |
| B7 · Confirmación antes de eliminar | Pendiente | Plan de cotizaciones, tarea 8 |
| B8 · Diálogos accesibles | Pendiente | Plan de rendimiento, tarea 8 |
| B9 · Catálogo con paginación y pausa | Pendiente | Plan de rendimiento, tarea 5 |
| C10 · Errores visibles | Pendiente | Plan de rendimiento, tarea 8 |
| 11 · Cierre | — | Cada plan trae el suyo |

**Por eso conviene no lanzar Fase 1:** se marcó al inicio del documento como absorbido, con esta misma tabla.

---

## 9. Fuera de alcance de los tres planes

1. **Las leyendas de la nota de venta** (`sale.ts:38-43`, repetidas en `direct_note.ts`): siguen fijas y con la contradicción de la garantía. Dejarlas editables es un trabajo aparte, con la nota ya emitida de por medio.
2. **Meses sin intereses por cotización.** Se apagan globalmente. La hoja ya muestra el total de contado junto al de meses.
3. **Reordenar los módulos** con flechas. Los fijos conservan su orden y los nuevos salen al final.
4. **Borrar todas las archivadas de una vez.** Cada eliminación pide confirmación.
5. **Vigencias impresas por tipo de cotización.** La hoja seguirá imprimiendo «15 días» para todas; lo que cambia es que una vencida ya no se podrá exportar.
6. **Unificar «ensamble» y «cotización» en todos los mensajes viejos.** Los mensajes nuevos dicen «cotización»; los anteriores no se tocan.
7. **Lo ya anotado en la memoria del catálogo unificado**: clasificación por solo texto débil, importe genérico roto, el feed sigue en 12 grupos.
8. **Lo de la auditoría de nube** (usuarios, omnicanal): sin cambios.

---

## 10. Cómo medir en la máquina del usuario

Los planes dejan un panel **Ajustes → Rendimiento** con números reales. Para el humo:

| Antes (hoy, estimado o calculado) | Después (objetivo) |
|---|---|
| Lista de productos: ≈16.4 MB | Unos 6 MB (tope de 650 bytes por producto) |
| Guardar un producto: reenvía la lista completa | Solo se actualiza ese producto |
| Un clic en una cantidad: 5 viajes | 2 viajes |
| Catálogo: hasta 400 renglones por tecla | 50 por página, con pausa de 150 ms |
| Descarga de CVA o IA: la app espera | La app responde mientras descarga |
| Carrito con un agotado en los resultados: no pinta | Pinta, con «vendible: 0» |

El diagnóstico fino (dónde se va el tiempo en una exportación, cuánto tarda un importe) solo se puede ver en la máquina real: el que ejecute los planes trabaja con el simulador en el navegador y no debe abrir la base del usuario.
