# Requerimientos — Catálogo unificado: taxonomía, SKU y existencia de CVA

> **Documento de requerimientos** derivado del análisis del feed XML completo de CVA (descargado el 5 de diciembre de 2026) y de las decisiones del usuario del 8 y el 9 de diciembre de 2026. Es la entrada del plan de ejecución `plan-catalogo-unificado.md`, que reemplaza a `plan-clasificacion-catalogo.md`. No se versiona.

## 1. Objetivo

Que entre al catálogo **todo** lo que publican los proveedores, organizado en grupos generales y subgrupos, y que dejen de repetirse tres defectos:

1. Piezas de equipo que caen en «otro» por un clasificador frágil: un «USB» en la descripción convertía una tarjeta madre en «otro», y la lista Excel de CVA trae departamentos (`MOUSE`, `TECLADOS`, `GABINETES`, `VENTILADORES`…) que el clasificador no conocía.
2. SKU con coma en CVA que producen productos duplicados y que la actualización de cotizaciones no encuentra.
3. Dos reglas de existencia de CVA que se contradicen entre la vía Excel y la vía XML.

## 2. Hallazgos medidos

### 2.1 En el feed de CVA (8,526 artículos del 2026-12-05)

| Hallazgo | Dato |
|---|---|
| Códigos con coma | 423. Lo que sigue a la coma: en 237 artículos es un código de barras de 12–14 dígitos; en 154 es un código alterno del fabricante; en 22 es un número de 8 dígitos que **forma parte del modelo** (`…N-DPS,02121881`), no un código de barras. |
| Artículos sin código | 5: cuatro con «N/A» y uno con «NA» (pólizas, cubrebocas y un servicio). |
| Códigos repetidos | 50 códigos base ocupan 157 publicaciones. En 32 la descripción es la misma (variantes «-CTO», «LOCAL»); en 18 es distinta. Con la regla de RF-02 quedan 8,488 productos a partir de 8,521 publicaciones. |
| Existencia | Con la regla unificada (RF-03) 1,873 artículos tienen existencia para ensamble; con la regla actual del XML (CD México + Retail CDMX) solo 839. `disponible` trae valores negativos en 23 artículos y `disponibleCD` en 119. |
| Moneda | 4,434 artículos en dólares y 4,092 en pesos. Ningún código repetido mezcla monedas. |
| Grupos | 75 grupos; los tres más grandes son Accesorios de cómputo (1,284 artículos), Redes y telefonía (1,123) e Impresión y digitalización (936). Solo 370 son Componentes de cómputo. |

### 2.2 Clasificador nuevo, validado con esos datos

- **El texto manda, el grupo acota, y el subgrupo y la solución de CVA solo desempatan.** 322 reglas ordenadas en 76 ámbitos (75 grupos de CVA y el de solo texto); gana la primera que cumple.
- Coincide con la clasificación por subgrupo de CVA en el 90.5 % de los artículos cuando dispone de subgrupo y solución (vía XML) y en el 88.0 % cuando solo tiene grupo y descripción (vía Excel, arroba, PCH). Las diferencias revisadas son casos en que CVA tiene mal el subgrupo.
- 0 artículos sin clasificar. 1,454 quedan con tipo de ensamble; 7,072 sin tipo (se venden sueltos o como extras).
- 1,373 palabras clave, todas en la forma del texto normalizado (mayúsculas, sin acentos).

### 2.3 En la base del usuario (solo lectura, 2026-12-09)

| Dato | Valor |
|---|---|
| Productos | 9,493 |
| SKU con coma | 215; en 166 la parte antes de la coma ya existe como otro producto (duplicados) |
| Con corrección manual protegida | 12 |
| Cambios de tipo esperados al reclasificar | ≈1,406 |
| Sin clasificar con las reglas nuevas | 3 |

Cambios de tipo más frecuentes: 527 artículos de red dejan de ser «tarjeta de expansión»; 228 licencias pasan de «otro» a software; 135 mouse, 77 gabinetes, 66 teclados, 65 kits, 46 tarjetas madre y 31 monitores salen de «otro»; 37 discos de servidor y 27 Xeon dejan de ser piezas de PC; 20 kits de ventiladores dejan de ser enfriadores de CPU; 12 gabinetes que hoy están como fuente de poder pasan a gabinete.

### 2.4 En el código

1. **Argumentos de comando.** Tauri recibe los argumentos de la interfaz en camelCase (`includeOther`, `quoteNumber`). Dos de las 61 llamadas de `src/api.ts` los envían en snake_case: `list_components` (`include_other`) y `record_sale_note` (`quote_number`, `assembly_id`, `direct_quote_id`). En escritorio esos argumentos llegan vacíos: la lista compartida nunca trajo los productos tipo «otro» (el carrito y los extras no los veían), y una nota de venta nunca queda ligada a su cotización. En el navegador funciona porque el mock lee las claves en snake_case. Es la razón por la que el arreglo del 4 de diciembre «no se veía».
2. **Alta PCH sobre un SKU existente.** Guarda la oferta pero no recarga el catálogo en memoria: la oferta no aparece hasta reiniciar o importar.
3. **Precedencia.** Hoy el que clasifica es el último: arroba sobrescribe tipo, departamento y especificaciones; CVA solo clasifica un SKU la primera vez.
4. **Títulos con IA.** Al cambiar un título, la normalización reescribe tipo, departamento y especificaciones con los valores *efectivos* (ya con la corrección manual encima), con lo que la corrección deja de distinguirse de la lista.
5. **Socket.** El extractor no lee la forma de CVA para Intel (`S-1700`, `S-1851`, `S-1200`); esas tarjetas madre y procesadores quedan sin socket y la validación no los revisa.

## 3. Decisiones del usuario

Literales, en orden cronológico. Son reglas de negocio: no se re-abren.

**8 de diciembre de 2026**

> «1.- Alcance, todo, pero debe de organizarse adecuadamente cuanto menos en grupos generales.
> 2.- Para el modulo de ensambles si, aun asi debe de entrar todo en los demas apartados segun lo definido en 1
> 3.- Todos pero igualmente hay que definir subgrupos
> 4.- Reitero los discos externos deberian tener su propia subcategoria.
> 5.- Servidor aparte
> 6.- Si
> 7.- Si
> 8.- El sku es un apartado especifico del xml ¿Que ejemplos tienen comas?
> 9.- CVA y Arroba tienen listas diferentes por favor separa la logica, en el caso de cva Disp es Retail CDMX + CD Mexico, y para ventas individuales cuentan todas
> 10.- Pon ejemplos»

(6 = socket por texto y por chipset; 7 = «fuente incluida» del gabinete por texto.)

**9 de diciembre de 2026**

> «1.- Si, pero considera que lo que sigue después de la primera coma parece ser upc, códigos de barras u otra información que no es del todo relevante
> 2.- Dale
> 3.- Estoy revisando el XML, hagamos esto: vas a unificar los campos del XML, es decir "disponible", "Centro de distribución México" y "Retail_CDMX"
> 4.- Dale
> 5.- Los copio de la página web de PCH, se acepta la recomendación»

Lo que aprueba cada número:

| # | Decisión |
|---|---|
| 1 | El SKU es lo que va antes de la primera coma. |
| 2 | Misma descripción = un solo producto con la publicación más barata que tenga existencia. Descripción distinta = productos distintos y **el SKU lleva la clave de CVA entre corchetes**. Los artículos sin código no se importan. |
| 3 | Existencia para ensamble en CVA = `disponible` + CD México + Retail CDMX (sustituye a «Disp = Retail CDMX + CD México» del 8 de diciembre). Para venta individual cuentan todas las sucursales. |
| 4 | Si un SKU está en arroba y en CVA, manda la clasificación de CVA; si solo está en arroba, manda arroba. Una corrección manual nunca se sobrescribe. |
| 5 | El SKU y la descripción de PCH se copian de su página. Si el SKU ya existe hereda tipo y especificaciones; si es nuevo se clasifica por descripción. |

## 4. Requerimientos funcionales

Cada uno trae sus criterios de aceptación (CA). Los ejemplos usan datos inventados con la misma forma que los reales.

### RF-01 — Identidad del SKU

El SKU de un artículo de CVA es el texto antes de la primera coma del «Codigo de Fabricante», sin espacios en los extremos. Aplica a las dos vías (el Excel lo trae limpio, pero pasa por la misma función).

- **CA-1.** `ABC-1,7501234567890` → SKU `ABC-1`, código de barras `7501234567890`.
- **CA-2.** `MODELO-X,ALTERNO-1` → SKU `MODELO-X`, sin código de barras (lo que sigue no es un UPC).
- **CA-3.** `MOD-8,02121881` → SKU `MOD-8`, **sin** código de barras: 8 dígitos forman parte del modelo.
- **CA-4.** `P/2,0123456789012,ALT` → SKU `P/2`, código de barras `0123456789012` (el primer trozo de 12–14 dígitos; los demás se ignoran).
- **CA-5.** Sin coma, el SKU es el código completo.
- **CA-6.** Un artículo sin código (vacío, `N/A`, `NA`) no se importa y se cuenta en los omitidos.
- **CA-7.** Lo que sigue a la coma y no es código de barras no se guarda.
- **CA-8.** Las listas de arroba y las capturas manuales no se tocan.

### RF-02 — Códigos repetidos en CVA

Al importar el feed, antes de convertir artículos en productos:

1. Se agrupa por SKU (sin distinguir mayúsculas) y dentro por descripción normalizada (mayúsculas, sin acentos, un solo espacio).
2. Un grupo con varias publicaciones deja **una**: la más barata entre las que tienen existencia para venta individual; si ninguna tiene, la más barata. Empate: la clave menor. Si mezcla monedas, gana la publicada en pesos.
3. Un SKU con dos o más descripciones distintas produce un producto por descripción, con SKU `«código» [«clave»]`.
4. La clave de CVA de la publicación elegida se guarda en la oferta (`supplier_key`).

- **CA-1.** Dos publicaciones `COD-1` / `COD-1-CTO`, misma descripción, $1,000 sin existencia y $1,050 con existencia → un producto `COD-1` con la de $1,050.
- **CA-2.** Tres publicaciones sin existencia → la más barata.
- **CA-3.** `COD-2` con descripción A (clave `AC-1`) y descripción B (clave `AC-2`) → dos productos: `COD-2 [AC-1]` y `COD-2 [AC-2]`.
- **CA-4.** Las publicaciones absorbidas se cuentan en el informe de importación.
- **CA-5.** Con el feed del 2026-12-05: 8,521 publicaciones con código → 8,488 productos; 5 omitidas.

### RF-03 — Existencia de CVA

Una sola regla, calculada al cargar el catálogo a partir del desglose por almacén:

| Flujo | Regla |
|---|---|
| Ensamble | `disponible` + CD México + Retail CDMX |
| Venta individual | Suma de todos los almacenes (incluye `disponible` y `disponibleCD`) |
| Solo CD | Existencia de ensamble 0 y de venta mayor que 0 |

- El feed guarda además `disponible` y `disponibleCD` como almacenes `disp` y `disp_cd`. Los negativos se recortan a 0.
- El Excel de CVA no trae sucursales: sigue guardando `disp` y `disp_cd`, y con la regla única da lo mismo que hoy (ensamble = Disp; venta = Disp + Disp CD).
- **CA-1.** Artículo con `disponible` 3, CD México 0, Retail CDMX 0 → ensamble 3 (hoy la vía XML daría 0).
- **CA-2.** `disponible` −5, CD México 10 → ensamble 10.
- **CA-3.** Un artículo que solo tiene en una sucursal de estado → ensamble 0, venta mayor que 0, marcado solo-CD.
- **CA-4.** El desglose que ve el usuario muestra los tres números.

### RF-04 — Taxonomía

16 categorías y 123 subcategorías (anexo A). Cada subcategoría tiene un código estable, una etiqueta y, en 24 casos, un tipo de ensamble.

- Todo artículo queda en una subcategoría; si ninguna regla aplica queda en **Sin clasificar** (`other.unclassified`), que la interfaz debe dejar localizar.
- Todos los monitores son tipo monitor, cada uno en su subcategoría. Los discos externos tienen subcategoría propia. Servidores y redes no entran al selector de ensamble pero sí a los demás apartados.
- El tipo de ensamble de un producto es el de su subcategoría, o «otro» si no tiene.
- **CA-1.** 16 categorías, 123 subcategorías, códigos únicos; el código serializado es el del anexo.
- **CA-2.** Cada tipo de ensamble existente tiene una subcategoría por defecto, para productos que llegan sin clasificar (semilla, captura manual, migración).

### RF-05 — Motor de reglas

- El texto de la descripción decide; el grupo (o departamento) solo acota a un **ámbito** de reglas; el subgrupo y la solución de CVA solo sirven para desempatar y solo los usa la vía XML.
- Dentro de un ámbito gana la **primera** regla que cumple. Las reglas por texto van antes que las que usan subgrupo o solución; cada ámbito termina en su regla por defecto.
- Una regla exige todas sus condiciones: empieza por (cualquier prefijo) **y** cada grupo de palabras (basta una en cada grupo) **y** ninguna de las excluidas. Un espacio al inicio o al final de una palabra clave exige límite de palabra en ese lado.
- El texto se normaliza antes de comparar: mayúsculas, sin acentos, solo letras y dígitos, un espacio entre palabras. Cualquier otro carácter separa palabras (`S-1700` → `S 1700`).
- Cuando un producto trae varios ámbitos (departamentos de arroba que abarcan varios grupos) no aplican las reglas por defecto; si ninguna regla de texto cumple, se usa el destino del departamento si lo tiene.
- **CA-1.** Un gabinete cuya descripción dice «SIN FUENTE DE PODER» queda en Gabinetes (hoy sale como fuente de poder).
- **CA-2.** Una tarjeta madre cuya descripción menciona «USB» queda en Tarjetas madre.
- **CA-3.** Un kit de 3 ventiladores queda en Ventiladores de gabinete, no en enfriador de CPU.
- **CA-4.** Un Xeon queda en Procesadores de servidor; un disco SAS de servidor en Discos de servidor.
- **CA-5.** Con el feed del 2026-12-05, el puerto a Rust reproduce la clasificación del prototipo en las 8,526 filas, en ambos modos.

### RF-06 — Entrada por lista

| Origen | Con qué clasifica |
|---|---|
| CVA, feed XML | grupo + descripción, con subgrupo y solución para desempatar. El departamento guardado es el grupo de CVA. |
| CVA, Excel | grupo + descripción. |
| arroba | departamento + descripción, con la tabla de departamentos (anexo C). |
| Proveedor genérico, departamento desconocido | Solo la descripción. |
| Captura manual y PCH | Solo la descripción, como sugerencia (RF-10). |

- Las reglas de CVA y las de arroba no comparten lógica: CVA entra por grupo, arroba por departamento. Comparten la misma tabla de reglas de texto.
- Un grupo de CVA sin reglas en la tabla se clasifica como solo texto.

### RF-07 — Precedencia entre listas y correcciones manuales

- La clasificación (tipo, subcategoría, especificaciones y departamento) la escribe **CVA siempre**; arroba solo cuando el SKU no tiene oferta de CVA.
- El título y la marca siguen como hoy: arroba los actualiza, CVA no.
- Una corrección manual (tipo, subcategoría o especificación editada) se guarda aparte y se aplica encima de la lista al cargar. Ninguna importación la pisa.
- La normalización de títulos con IA solo toca la descripción.
- **CA-1.** SKU solo en arroba: toma la clasificación de arroba.
- **CA-2.** SKU en ambas listas: una importación de arroba posterior no cambia su tipo, subcategoría, especificaciones ni departamento.
- **CA-3.** SKU en ambas, clasificado hoy por arroba: la siguiente importación de CVA lo reclasifica con los datos de CVA.
- **CA-4.** Un producto con el tipo corregido a mano conserva la corrección tras importar las dos listas y tras reclasificar.

### RF-08 — Especificaciones

Salen de la subcategoría y del texto:

- **Almacenamiento:** el tipo (SSD o HDD) y «interno» vienen de la subcategoría, no del departamento.
- **Socket:** se leen `AM4`, `AM5`, `LGA1700`, `LGA1851`, `LGA1200`, `LGA1151`, la forma de CVA (`S-1700`, `S-AM4`) y cualquier otro `LGA` de 3–4 dígitos. Si el texto no lo trae: por chipset en tarjetas madre y por generación en procesadores Intel de escritorio. Los valores son los canónicos de la lista de opciones.
- **Gabinete:** «SIN FUENTE» → no incluye. «CON FUENTE» o «INCLUYE FUENTE» → incluye, con los watts que sigan a la palabra FUENTE. Si no se dice nada → no incluye.
- Lo demás se conserva igual que hoy (DDR, capacidad, pulgadas, vatiaje, disipador incluido, factor de forma, VRAM).
- **CA-1.** «MB PRUEBA B760 S-1700 / MICRO ATX» → socket `LGA1700`, factor de forma Micro ATX.
- **CA-2.** «PROCESADOR INTEL CORE I5-12400 2.5GHZ» → socket `LGA1700` (sin que lo diga el texto).
- **CA-3.** «PROCESADOR INTEL CORE I5-1135G7» → sin socket (es de laptop; no se adivina).
- **CA-4.** Un SSD en un departamento que se llama «DISCO DURO» → SSD interno.
- **CA-5.** «GABINETE ATX SIN FUENTE DE PODER» → no incluye fuente, y no es fuente de poder.

### RF-09 — Mantenimiento del catálogo ya guardado

Dos herramientas en Ajustes, las dos con **simulación** primero y **aplicar** después. Al aplicar, la app hace una copia de respaldo de la base junto a ella, en una sola transacción.

- **Fusionar SKU duplicados.** Recorre los productos cuyo SKU tiene coma:
  - si existe otro producto con el SKU limpio, lo conserva y le pasa las ofertas que le falten, el código de barras y la corrección manual; los renglones de cotizaciones y notas de venta apuntan al conservado; borra el duplicado;
  - si no existe, solo le quita la coma al SKU.
  - Informe: fusiones, cambios de SKU, ofertas movidas y correcciones descartadas.
- **Reclasificar catálogo.** Vuelve a clasificar cada producto con lista a partir del departamento y la descripción guardados, y rellena la subcategoría de los que no tienen. Las correcciones manuales se respetan. Informe: cuántos cambian de tipo o de subcategoría, cuántos quedan sin clasificar y el detalle.
- **CA-1.** Simular no escribe nada.
- **CA-2.** Aplicar deja una copia `presupuestos.respaldo-<fecha>-<hora>.db` junto a la base y la ruta en el informe.
- **CA-3.** Una cotización que usaba el producto con coma sigue abierta y usa el conservado, con la misma cantidad.
- **CA-4.** Con la base del 2026-12-09 se esperan del orden de 166 fusiones, 49 cambios de SKU y 1,406 cambios de tipo.

### RF-10 — Captura manual y PCH

- Al capturar, mientras se escribe la descripción la app **sugiere** subcategoría, tipo y especificaciones con las mismas reglas de texto. El usuario puede cambiarlas antes de guardar.
- En un formulario con tipo fijo (alta desde un slot del ensamble) la sugerencia solo se aplica si su tipo está entre los admitidos.
- SKU de PCH existente: registra o actualiza solo su oferta (precio y existencia), hereda tipo, subcategoría y especificaciones, y la oferta aparece de inmediato.
- SKU de PCH nuevo: producto nuevo con lo que eligió el formulario.
- En la edición de un producto, la subcategoría se puede cambiar y queda protegida igual que el tipo.
- **CA-1.** Descripción «TECLADO MECANICO PRUEBA TKM-1» → sugiere Teclados y tipo teclado.
- **CA-2.** En el alta desde el slot de procesador, esa misma descripción no cambia el tipo.
- **CA-3.** Tras capturar PCH sobre un SKU existente, la oferta de PCH aparece en el catálogo sin reiniciar.

### RF-11 — Interfaz

- **Catálogo:** filtros de categoría y subcategoría, además de los de tipo y texto. Con «Sin clasificar» localizable. Se mantiene el filtro por tipo para las piezas de ensamble.
- **Selector de ensamble:** filtro por subcategoría de las del slot.
- **Extras:** filtro por categoría y subcategoría en lugar del de tipo.
- **Formulario de producto:** lista de subcategorías agrupada por categoría; al elegir una con tipo de ensamble se fija ese tipo.
- **Ajustes → Avanzado:** las dos herramientas de RF-09, cada una con «Simular», el informe y «Aplicar».
- Los productos tipo «otro» llegan al carrito de venta individual y a los extras también en escritorio (corrección de 2.4.1).
- **CA-1.** Elegir la categoría Impresión lista sus productos aunque no sean de ensamble.
- **CA-2.** En el catálogo sin filtros se sigue viendo solo lo armable.
- **CA-3.** Sin categoría elegida, la lista de subcategorías trae todas.

### RF-12 — Actualizar cotizaciones con CVA

- La consulta por SKU usa el código sin coma y localiza la publicación por clave guardada; si el producto no tiene clave (dato antiguo), por código.
- Una publicación que ya no existe se reporta como no encontrada; no se sustituye por otra.

### RF-13 — Documentación

- El `README.md` describe la taxonomía, la regla de SKU, la regla de existencia y las herramientas de mantenimiento, y actualiza la versión del esquema.

## 5. Reglas transversales

1. **La base del usuario no se toca desde el código de prueba.** Las herramientas de RF-09 las ejecuta el usuario desde la app.
2. **Sin datos de proveedores en el repositorio:** los fixtures son sintéticos. El feed, el prototipo y la tabla de verificación viven en `data/raw/cva-feed-2026-12-05/`, excluida de git.
3. **Sin red en las pruebas.** Sin dependencias nuevas.
4. **Esquema:** una migración (v14) que agrega `products.subcategory` y `product_offers.supplier_key`.
5. **Compatibilidad:** una base v13 abre y migra sola; una base sin clasificar no rompe ninguna vista.

## 6. Lo que no cambia

- Tipos de ensamble y slots. La validación de compatibilidad. El cálculo de cotizaciones.
- Título, marca y condición del maestro; el flujo de títulos con IA (salvo que deja de tocar la clasificación).
- Las listas de arroba y su regla de existencia (CEN + AVE-2 + CEDIS).
- El carrito de venta individual sigue buscando por texto y marca.
- El cortado a 400 renglones del catálogo.

## 7. Fuera de alcance (se anota, no se hace)

- Resto de `plan-fase-1-cva-y-ux.md`: horario del feed, no abortar al primer error, consultas fuera del candado global, accesibilidad.
- La tarjeta madre no extrae DDR (empezaría a validar combinaciones que hoy pasan).
- El Excel de CVA como vía: se mantiene; no se decide si deja de usarse.
- Qué campo es el SKU definitivo para PCH más allá de copiarlo de su página, y qué pasa si PCH y arroba comparten un SKU con descripciones distintas.

## Anexo

Generado por `exportar_reglas_md.py` a partir del prototipo. Es la referencia humana de la taxonomía, las reglas y la tabla de departamentos; el Rust generado (`generado/taxonomy.rs`, `generado/classification_rules.rs`) es su copia exacta.

### Anexo generado desde el prototipo (borrador 2)

Generado por `exportar_reglas_md.py`. Una palabra clave con ␣ al inicio o al final exige límite de palabra en ese lado.

#### A. Taxonomía

Las palabras clave van sin acentos (el texto se normaliza a mayúsculas sin acentos antes de comparar).

| Categoría | Código de subcategoría | Etiqueta | Tipo de ensamble |
|---|---|---|---|
| Accesorios de cómputo | `cables` | Cables | — |
| Accesorios de cómputo | `usb_adapters` | Adaptadores y hubs USB | — |
| Accesorios de cómputo | `mounts` | Soportes | — |
| Accesorios de cómputo | `computer_accessory` | Accesorio de cómputo | — |
| Accesorios de cómputo | `bags` | Mochilas y fundas | — |
| Accesorios de cómputo | `cleaning` | Limpieza y mantenimiento | — |
| Accesorios de cómputo | `chargers` | Cargadores | — |
| Accesorios de cómputo | `laptop_accessory` | Accesorios de laptop | — |
| Accesorios de cómputo | `mouse_pads` | Mouse pads | — |
| Accesorios de cómputo | `drive_enclosures` | Carcasas para disco | — |
| Almacenamiento | `internal_ssd` | SSD internos | storage |
| Almacenamiento | `internal_hdd` | Discos duros internos | storage |
| Almacenamiento | `external_drives` | Discos externos | — |
| Almacenamiento | `nas` | NAS | — |
| Almacenamiento | `usb_drives` | Memorias USB | — |
| Almacenamiento | `memory_cards` | Tarjetas de memoria | — |
| Almacenamiento | `backup_units` | Unidades de respaldo | — |
| Almacenamiento | `nas_memory` | Memoria para NAS | — |
| Componentes de cómputo | `cases` | Gabinetes | case |
| Componentes de cómputo | `motherboards` | Tarjetas madre | motherboard |
| Componentes de cómputo | `ram` | Memoria RAM | ram |
| Componentes de cómputo | `cpus` | Procesadores | cpu |
| Componentes de cómputo | `liquid_coolers` | Enfriadores líquidos | cooler_liquid |
| Componentes de cómputo | `gpus` | Tarjetas de video | gpu |
| Componentes de cómputo | `case_fans` | Ventiladores de gabinete | — |
| Componentes de cómputo | `air_coolers` | Enfriadores de aire | cooler_air |
| Componentes de cómputo | `optical_drives` | Unidades ópticas | — |
| Componentes de cómputo | `expansion_cards` | Tarjetas de expansión | expansion_card |
| Energía | `ups` | No-breaks | — |
| Energía | `regulators` | Reguladores y supresores | — |
| Energía | `ups_batteries` | Baterías para no-break | — |
| Energía | `psus` | Fuentes de poder | psu |
| Energía | `power_cables` | Cables de corriente | — |
| Energía | `specific_psus` | Fuentes de uso específico | — |
| Energía | `pdus` | PDU y multicontacto | — |
| Energía | `power_accessories` | Accesorios de energía | — |
| Energía | `solar` | Energía solar | — |
| Equipo armado | `laptops` | Laptops | — |
| Equipo armado | `desktop_pcs` | PC de escritorio | — |
| Equipo armado | `tablets` | Tabletas | — |
| Equipo armado | `workstations` | Workstations | — |
| Equipo armado | `mini_pcs` | Mini PC | — |
| Equipo armado | `all_in_ones` | PC todo en uno | — |
| Equipo armado | `gaming_laptops` | Laptops gamer | — |
| Equipo armado | `gaming_pcs` | PC gamer | — |
| Gaming y mobiliario | `furniture` | Sillas y mobiliario | — |
| Gaming y mobiliario | `controllers` | Controles y gamepad | — |
| Gaming y mobiliario | `desks` | Escritorios | — |
| Gaming y mobiliario | `consoles` | Consolas | — |
| Hogar y consumo | `smart_home` | Hogar inteligente | — |
| Hogar y consumo | `smartwatches` | Relojes inteligentes | — |
| Hogar y consumo | `appliances` | Electrodomésticos | — |
| Hogar y consumo | `pets` | Mascotas | — |
| Hogar y consumo | `robots` | Robots | — |
| Hogar y consumo | `digital_cameras` | Cámaras digitales | — |
| Hogar y consumo | `desk_fans` | Ventiladores de escritorio | — |
| Impresión y digitalización | `printer_supplies` | Consumibles de impresión | — |
| Impresión y digitalización | `printers` | Impresoras | — |
| Impresión y digitalización | `multifunction` | Multifuncionales | — |
| Impresión y digitalización | `scanners` | Escáneres | — |
| Impresión y digitalización | `printer_3d_supplies` | Insumos de impresión 3D | — |
| Impresión y digitalización | `printer_accessories` | Accesorios de impresora | — |
| Impresión y digitalización | `plotters` | Plotters | — |
| Otros | `tools` | Herramientas | — |
| Otros | `spare_parts` | Refacciones | — |
| Otros | `misc` | Otros | — |
| Otros | `unclassified` | Sin clasificar | — |
| Pantallas y proyección | `monitors` | Monitores de computo | monitor |
| Pantallas y proyección | `signage_monitors` | Monitores de señalización digital | monitor |
| Pantallas y proyección | `projectors` | Videoproyectores | — |
| Pantallas y proyección | `tvs` | Televisores | — |
| Pantallas y proyección | `touch_monitors` | Monitores táctiles e interactivos | monitor |
| Pantallas y proyección | `projector_accessories` | Accesorios de proyector | — |
| Pantallas y proyección | `interactive_displays` | Pantallas interactivas | — |
| Pantallas y proyección | `pos_monitors` | Monitores de punto de venta | monitor |
| Pantallas y proyección | `interactive_modules` | Módulos para pantalla interactiva | — |
| Pantallas y proyección | `videowalls` | Videowalls | — |
| Pantallas y proyección | `gaming_monitors` | Monitores gamer | monitor |
| Periféricos | `headsets` | Audífonos y micrófonos | — |
| Periféricos | `mice` | Mouse | mouse |
| Periféricos | `webcams` | Cámaras web y de videoconferencia | — |
| Periféricos | `keyboard_mouse_kits` | Kits de teclado y mouse | keyboard_mouse_kit |
| Periféricos | `keyboards` | Teclados | keyboard |
| Periféricos | `speakers` | Bocinas y audio | — |
| Periféricos | `numeric_keypads` | Teclados numéricos | — |
| Periféricos | `presenters` | Presentadores | — |
| Punto de venta | `barcode_scanners` | Lectores de códigos de barras | — |
| Punto de venta | `pos_terminals` | Terminales punto de venta | — |
| Punto de venta | `cash_drawers` | Cajones de dinero | — |
| Punto de venta | `kiosks` | Kioscos | — |
| Punto de venta | `scales` | Básculas | — |
| Redes y telefonía | `switches` | Switches | — |
| Redes y telefonía | `network_accessories` | Accesorios de red | — |
| Redes y telefonía | `network_cables` | Cables de red | — |
| Redes y telefonía | `routers` | Routers | — |
| Redes y telefonía | `network_cards` | Tarjetas de red | expansion_card |
| Redes y telefonía | `access_points` | Access points | — |
| Redes y telefonía | `phones` | Teléfonos | — |
| Redes y telefonía | `repeaters` | Repetidores | — |
| Redes y telefonía | `gpon_fiber` | GPON y fibra | — |
| Redes y telefonía | `ap_controllers` | Controladoras de access point | — |
| Redes y telefonía | `pbx` | Conmutadores telefónicos | — |
| Seguridad y videovigilancia | `surveillance_cameras` | Cámaras de vigilancia | — |
| Seguridad y videovigilancia | `recorders` | Grabadores DVR y NVR | — |
| Seguridad y videovigilancia | `camera_accessories` | Accesorios de cámara | — |
| Seguridad y videovigilancia | `access_control` | Control de acceso | — |
| Seguridad y videovigilancia | `alarms` | Alarmas | — |
| Servidores | `server_drives` | Discos de servidor | — |
| Servidores | `server_accessories` | Accesorios de servidor | — |
| Servidores | `servers` | Servidores | — |
| Servidores | `racks` | Racks y gabinetes | — |
| Servidores | `server_memory` | Memorias de servidor | — |
| Servidores | `server_cpus` | Procesadores de servidor | — |
| Servidores | `server_cooling` | Enfriamiento de servidor | — |
| Servidores | `controller_cards` | Tarjetas controladoras | — |
| Servidores | `datacenter_cooling` | Climatización de data center | — |
| Software y servicios | `warranties` | Pólizas de garantía | — |
| Software y servicios | `software_licenses` | Licencias de software | software |
| Software y servicios | `infrastructure_licenses` | Licencias de infraestructura | — |
| Software y servicios | `support_services` | Servicio y soporte | — |
| Software y servicios | `operating_systems` | Sistemas operativos | software |
| Software y servicios | `office_licenses` | Ofimática | software |
| Software y servicios | `security_licenses` | Antivirus y seguridad | software |

#### B. Reglas, en orden

Gana la **primera** regla del ámbito que cumple. «Por defecto» = se aplica si ninguna anterior del ámbito cumplió; no aplica cuando el producto trae varios ámbitos.


##### Ámbito `TARJETA MADRE`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `TARJETA MADRE`, `MOTHERBOARD`, `PLACA MADRE`, `MAINBOARD`, `MOTHER` | `motherboards` (Componentes de cómputo › Tarjetas madre) |
| 2 | por defecto | `motherboards` (Componentes de cómputo › Tarjetas madre) |

##### Ámbito `VIDEO`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `TARJETA DE VIDEO`, `TARJETA GRAFICA`, `GRAFICA`, `GEFORCE`, `RADEON`, `GTX`, `RTX`, `GRAPHICS`, `NVIDIA`, `VIDEO NVIDIA`, `VIDEO AMD` | `gpus` (Componentes de cómputo › Tarjetas de video) |
| 2 | por defecto | `gpus` (Componentes de cómputo › Tarjetas de video) |

##### Ámbito `MOUSE`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `MOUSEPAD`, `MOUSE PAD`, `TAPETE`, `ALFOMBRILLA`, `DESK PAD` | `mouse_pads` (Accesorios de cómputo › Mouse pads) |
| 2 | contiene: `MOUSE`, `RATON` | `mice` (Periféricos › Mouse) |
| 3 | por defecto | `mice` (Periféricos › Mouse) |

##### Ámbito `TECLADO Y MOUSE`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `TECLADO Y MOUSE`, `MOUSE Y TECLADO`, `KIT TECLADO`, `KIT MOUSE`, `COMBO`, `TECLADO MOUSE`, `TECLADO CON MOUSE`, `KIT DE TECLADO` | `keyboard_mouse_kits` (Periféricos › Kits de teclado y mouse) |
| 2 | por defecto | `keyboard_mouse_kits` (Periféricos › Kits de teclado y mouse) |

##### Ámbito `TECLADOS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `TECLADO Y MOUSE`, `TECLADO Y RATON`, `MOUSE Y TECLADO`, `KIT TECLADO`, `KIT MOUSE`, `COMBO TECLADO`, `TECLADO CON MOUSE`, `TECLADO MOUSE`, `KIT DE TECLADO` | `keyboard_mouse_kits` (Periféricos › Kits de teclado y mouse) |
| 2 | contiene: `NUMERICO`, `NUMPAD` | `numeric_keypads` (Periféricos › Teclados numéricos) |
| 3 | contiene: `TECLADO` | `keyboards` (Periféricos › Teclados) |
| 4 | por defecto | `keyboards` (Periféricos › Teclados) |

##### Ámbito `PROCESADORES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `XEON`, `EPYC` | `server_cpus` (Servidores › Procesadores de servidor) |
| 2 | solución: `SERVIDORES` | `server_cpus` (Servidores › Procesadores de servidor) |
| 3 | contiene: `PROCESADOR`, `CORE I`, `RYZEN`, `INTEL CORE`, `CORE ULTRA`, `PENTIUM`, `CELERON` | `cpus` (Componentes de cómputo › Procesadores) |
| 4 | por defecto | `cpus` (Componentes de cómputo › Procesadores) |

##### Ámbito `GABINETES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `RACK`, `MURAL`, `INTELLINET` | `racks` (Servidores › Racks y gabinetes) |
| 2 | contiene: `CARCASA`, `ENCLOSURE`, `GABINETE EXTERNO`, `USB A SSD`, `USB A SDD`, `PARA SSDS`, `M 2 NVME Y SATA`, `GABINETE ADAPTADOR`, `GABINETE DE DISCO`, `ESTACION DE ACOPLAMIENTO` | `drive_enclosures` (Accesorios de cómputo › Carcasas para disco) |
| 3 | contiene: `DECARGA`, `DE CARGA`, `GABINETE MULTIMEDIA`, `GABINETE PARA CAMARAS`, `GABINETE PARA CCTV`, `GABINETE PARA UPS` | `computer_accessory` (Accesorios de cómputo › Accesorio de cómputo) |
| 4 | contiene: `GABINETE`, `CASE`, `CHASIS`, `TORRE` | `cases` (Componentes de cómputo › Gabinetes) |
| 5 | por defecto | `cases` (Componentes de cómputo › Gabinetes) |

##### Ámbito `GABINETE DE RACK`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `racks` (Servidores › Racks y gabinetes) |

##### Ámbito `VENTILADORES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `HEAT SINK`, `PROLIANT`, `PARA SERVIDOR`, `HPE␣`, `ML350`, `DL380`, `DL360`, `PARA RACK`, `REDUNDANTES`, `PARA SWITCH` | `server_cooling` (Servidores › Enfriamiento de servidor) |
| 2 | contiene: `BASE ENFRIADORA`, `COOLING PAD`, `PARA LAPTOP`, `PARA NOTEBOOK` | `laptop_accessory` (Accesorios de cómputo › Accesorios de laptop) |
| 3 | contiene: `ESCRITORIO`, `SOBREMESA`, `VENTILADOR DE MESA`, `MINI VENTILADOR` | `desk_fans` (Hogar y consumo › Ventiladores de escritorio) |
| 4 | contiene: `LIQUIDO`, `LIQUIDA`, `LIQUID`, `WATER COOL`, `AIO` | `liquid_coolers` (Componentes de cómputo › Enfriadores líquidos) |
| 5 | contiene: `ENFRIAMIENTO DE AIRE`, `DISIPADOR DE AIRE`, `DISIPADOR`, `COOLER`, `TORRE DE ENFRIAMIENTO`, `ENFRIADOR` | `air_coolers` (Componentes de cómputo › Enfriadores de aire) |
| 6 | contiene: `VENTILADOR`, `FAN`, `ARGB`, `KIT DE 3`, `KIT 3` | `case_fans` (Componentes de cómputo › Ventiladores de gabinete) |
| 7 | solución: `SERVIDORES` | `server_cooling` (Servidores › Enfriamiento de servidor) |
| 8 | por defecto | `case_fans` (Componentes de cómputo › Ventiladores de gabinete) |

##### Ámbito `DISCOS DUROS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `EXTERNO`, `EXTERNA`, `PORTATIL`, `PORTABLE`; y no: `SERVID` | `external_drives` (Almacenamiento › Discos externos) |
| 2 | contiene: `SERVID`, `SAS`, `DATACENTER`, `DATA CENTER`, `THINKSYSTEM`, `XFUSION`, `HPE␣`, `ULTRASTAR`, `EXOS`, `CONSTELLATION`, `HUS7`, `INTENSIVE`, `OR ABOVE` | `server_drives` (Servidores › Discos de servidor) |
| 3 | contiene: `SSD`, `ESTADO SOLIDO`, `NVME` | `internal_ssd` (Almacenamiento › SSD internos) |
| 4 | solución: `SERVIDORES` | `server_drives` (Servidores › Discos de servidor) |
| 5 | subgrupo: `UNIDAD DE ESTADO SOLIDO` | `internal_ssd` (Almacenamiento › SSD internos) |
| 6 | contiene: `DISCO DURO`, `␣HDD`, `DD INTERNO`, `HARD DRIVE`, `DISCO INTERNO` | `internal_hdd` (Almacenamiento › Discos duros internos) |
| 7 | por defecto | `internal_hdd` (Almacenamiento › Discos duros internos) |

##### Ámbito `MEMORIAS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `USB`; y no: `SERVID`, `ARRANQUE`, `PCI` | `usb_drives` (Almacenamiento › Memorias USB) |
| 2 | contiene: `MICRO SD`, `MICROSD`, `SDHC`, `SDXC`, `CFEXPRESS`, `COMPACT FLASH`, `XQD`, `FLASH CARD`, `MEMORY CARD`, `TARJETA SD`, `CFAST`, `PICTURE CARD`, `PRO DUO` | `memory_cards` (Almacenamiento › Tarjetas de memoria) |
| 3 | contiene: `ECC`, `RDIMM`, `LRDIMM`, `REGISTRAD`, `SMART MEMORY`, `SMART KIT`, `PARA SERVIDOR`, `THINKSYSTEM`, `DATACENTER`, `HPE␣`, `PROLIANT`, `LOAD REDUCED`, `SERVID`; y no: `NON ECC`, `NO ECC` | `server_memory` (Servidores › Memorias de servidor) |
| 4 | contiene: `NAS`, `SYNOLOGY`, `QNAP` | `nas_memory` (Almacenamiento › Memoria para NAS) |
| 5 | contiene: `DDR`, `SODIMM`, `UDIMM`, `DIMM`, `MEMORIA RAM`, `RAM`, `PC3` | `ram` (Componentes de cómputo › Memoria RAM) |
| 6 | solución: `SERVIDORES` | `server_memory` (Servidores › Memorias de servidor) |
| 7 | subgrupo: `MEMORIA FLASH USB` | `usb_drives` (Almacenamiento › Memorias USB) |
| 8 | subgrupo: `MEMORIA FLASH CARD` | `memory_cards` (Almacenamiento › Tarjetas de memoria) |
| 9 | contiene: `MEMORIA RAM`, `MEMORIA DDR`, `DDR3`, `DDR4`, `DDR5`, `SODIMM`, `UDIMM`, `DIMM`, `RAM` | `ram` (Componentes de cómputo › Memoria RAM) |
| 10 | por defecto | `ram` (Componentes de cómputo › Memoria RAM) |

##### Ámbito `ENERGIA`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `CARGADOR` | `chargers` (Accesorios de cómputo › Cargadores) |
| 2 | contiene: `FUENTE DE PODER`, `FUENTE DE ALIMENTACION`, `POWER SUPPLY`, `FUENTES DE PODER`; y no: `CAMARA`, `MINIPRINTER`, `PROYECTOR`, `NOTEBOOK`, `LAPTOP`, `PORTATIL`, `SWITCH`, `ROUTER`, `ACCESS POINT`, `SERVID`, `HPE␣`, `ARUBA`, `LENOVO`, `DATACENTER`, `CCTV`, `12VDC`, `12 VDC`, `12VCC`, `HOT PLUG`, `FLEX SLOT`, `THINKSYSTEM`, `PROLIANT`, `KIT DE FUENTE` | `psus` (Energía › Fuentes de poder) |
| 3 | contiene: `FUENTE DE PODER`, `FUENTE DE ALIMENTACION`, `POWER SUPPLY`, `FUENTES DE PODER` | `specific_psus` (Energía › Fuentes de uso específico) |
| 4 | empieza por: `BATERIA`, `BATERIAS`, `BATERA`, `BANCO DE`, `BANCO EXTERNO`, `CARTUCHO`, `PAQUETE DE BATERIA`, `MODULO DE BATERIA`, `KIT DE BATERIA`, `APC REPLACEMENT BATTERY`, `BATTERY PACK`, `PAQUETE DE`, `EXTENSION DE BATERIA`, `MODULO DE BATER`, `MDULO DE BATER`, `REEMPLAZO DE BATER`, `REEMPLAZO DE BATERA`, `EXTENSOR DE BATERIA` | `ups_batteries` (Energía › Baterías para no-break) |
| 5 | empieza por: `REGULADOR`, `SUPRESOR`, `ACONDICIONADOR`, `PROTECTOR`, `TRANSFORMADOR`, `ESTABILIZADOR` | `regulators` (Energía › Reguladores y supresores) |
| 6 | empieza por: `PDU`, `MULTICONTACTO`, `POWER STRIP`, `CLAVIJA`, `BYPASS`, `PANEL DE DERIVACION`, `REGLA`, `CARGADOR PARED`; y no: `NO BREAK`, `NOBREAK` | `pdus` (Energía › PDU y multicontacto) |
| 7 | contiene: `DERIVACION DE MANTENIMIENTO`, `POWER STRIP`, `PDU␣`, `MULTICONTACTO`, `REGLETA`; y no: `NO BREAK`, `NOBREAK`, `␣UPS␣` | `pdus` (Energía › PDU y multicontacto) |
| 8 | contiene: `NO BREAK`, `NOBREAK`, `␣UPS␣`, `ALIMENTACION ININTERRUMPIDA`, `␣SAI` | `ups` (Energía › No-breaks) |
| 9 | empieza por: `GENERADOR`, `MODULO DE POTENCIA`, `MDULO`, `MODULO`, `ACCESORIO`, `KIT DE`, `CABLE`, `SENSORES`, `SNMP` | `power_accessories` (Energía › Accesorios de energía) |
| 10 | contiene: `SOLAR` | `solar` (Energía › Energía solar) |
| 11 | subgrupo: `BATERIA` | `ups_batteries` (Energía › Baterías para no-break) |
| 12 | subgrupo: `REGULADOR`, `SUPRESOR DE PICOS`, `TRANSFORMADOR`, `MODULO DE POTENCIA` | `regulators` (Energía › Reguladores y supresores) |
| 13 | subgrupo: `PDU`, `MULTICONTACTO`, `CLAVIJAS`, `BYPASS` | `pdus` (Energía › PDU y multicontacto) |
| 14 | subgrupo: `FUENTES DE PODER` | `psus` (Energía › Fuentes de poder) |
| 15 | subgrupo: `NO BREAK` | `ups` (Energía › No-breaks) |
| 16 | por defecto | `power_accessories` (Energía › Accesorios de energía) |

##### Ámbito `ENERGIA SOLAR`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `solar` (Energía › Energía solar) |

##### Ámbito `CABLES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `CORRIENTE`, `ALIMENTACION`, `POWER CORD`, `IEC320`, `IEC 320`, `C13`, `NEMA 5`, `CABLE DE PODER`, `CABLE AC`; y no: `DATOS`, `VIDEO`, `STACKING` | `power_cables` (Energía › Cables de corriente) |
| 2 | contiene: `PATCH`, `ETHERNET`, `UTP`, `CAT 5`, `CAT5`, `CAT 6`, `CAT6`, `CAT 7`, `CAT7`, `RJ45`, `BOBINA`, `CABLE DE RED`, `SFTP`, `STP`, `␣LAN␣`, `␣DAC␣`, `SFP␣`, `FIBRA`, `OPTIC`, `STACKING`, `CISCO`, `ARUBA`, `CONSOLA`; y no: `MINISAS`, `SAS` | `network_cables` (Redes y telefonía › Cables de red) |
| 3 | subgrupo: `CABLE DE RED` | `network_cables` (Redes y telefonía › Cables de red) |
| 4 | por defecto | `cables` (Accesorios de cómputo › Cables) |

##### Ámbito `MONITORES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `PUNTO DE VENTA`, `␣POS␣`, `PARA CAJA`, `3NSTAR`, `EC LINE`, `TOUCHSCREEN` | `pos_monitors` (Pantallas y proyección › Monitores de punto de venta) |
| 2 | contiene: `INTERACTIV`, `TACTIL`, `TOUCH` | `touch_monitors` (Pantallas y proyección › Monitores táctiles e interactivos) |
| 3 | contiene: `GAMER`, `GAMING` | `gaming_monitors` (Pantallas y proyección › Monitores gamer) |
| 4 | contiene: `SENALIZACION`, `SEALIZACION`, `DIGITAL SIGNAGE`, `24 7`, `VIDEO WALL`, `VIDEOWALL`, `PANTALLA DE` | `signage_monitors` (Pantallas y proyección › Monitores de señalización digital) |
| 5 | solución: `PUNTO DE VENTA POS` | `pos_monitors` (Pantallas y proyección › Monitores de punto de venta) |
| 6 | solución: `EDUCACION` | `touch_monitors` (Pantallas y proyección › Monitores táctiles e interactivos) |
| 7 | subgrupo: `TOUCH SCREEN`, `INTERACTIVO` | `touch_monitors` (Pantallas y proyección › Monitores táctiles e interactivos) |
| 8 | solución: `GAMING` | `gaming_monitors` (Pantallas y proyección › Monitores gamer) |
| 9 | solución: `SENALIZACION DIGITAL` | `signage_monitors` (Pantallas y proyección › Monitores de señalización digital) |
| 10 | contiene: `MONITOR`, `PANTALLA` | `monitors` (Pantallas y proyección › Monitores de computo) |
| 11 | por defecto | `monitors` (Pantallas y proyección › Monitores de computo) |

##### Ámbito `VIDEOCONFERENCIA`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `PANTALLA INTERACTIVA`, `PANTALLA TACTIL` | `interactive_displays` (Pantallas y proyección › Pantallas interactivas) |
| 2 | contiene: `AUDIFON`, `DIADEMA` | `headsets` (Periféricos › Audífonos y micrófonos) |
| 3 | contiene: `VIDEOCONFERENCIA`, `WEBCAM`, `CAMARA`, `MICROFONO`, `SISTEMA DE VIDEO`, `SALAS`, `CONTROLADOR TACTIL` | `webcams` (Periféricos › Cámaras web y de videoconferencia) |
| 4 | por defecto | `webcams` (Periféricos › Cámaras web y de videoconferencia) |

##### Ámbito `ACCESO VIDEOCONFERENCIA`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `interactive_modules` (Pantallas y proyección › Módulos para pantalla interactiva) |

##### Ámbito `PIZARRON`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `interactive_displays` (Pantallas y proyección › Pantallas interactivas) |

##### Ámbito `VIDEOPROYECTOR`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `PROYECTOR`, `PANTALLA DE PROYECCION`, `PANTALLA PROYECCION` | `projectors` (Pantallas y proyección › Videoproyectores) |
| 2 | por defecto | `projectors` (Pantallas y proyección › Videoproyectores) |

##### Ámbito `PITCH LED`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `videowalls` (Pantallas y proyección › Videowalls) |

##### Ámbito `TELEVISOR`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `tvs` (Pantallas y proyección › Televisores) |

##### Ámbito `PC S`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `MINI PC`, `MINIPC`, `␣NUC␣`, `NUC␣`, `GCUBE`, `MINI COMPUTADORA` | `mini_pcs` (Equipo armado › Mini PC) |
| 2 | contiene: `ALL IN ONE`, `TODO EN UNO`, `AIO`, `IMAC` | `all_in_ones` (Equipo armado › PC todo en uno) |
| 3 | contiene: `WORKSTATION` | `workstations` (Equipo armado › Workstations) |
| 4 | contiene: `GAMER`, `GAMING`, `ALTO DESEMPENO` | `gaming_pcs` (Equipo armado › PC gamer) |
| 5 | subgrupo: `MINI PC S` | `mini_pcs` (Equipo armado › Mini PC) |
| 6 | subgrupo: `ALL IN ONE` | `all_in_ones` (Equipo armado › PC todo en uno) |
| 7 | subgrupo: `PC WORKSTATION` | `workstations` (Equipo armado › Workstations) |
| 8 | por defecto | `desktop_pcs` (Equipo armado › PC de escritorio) |

##### Ámbito `PCS ALTO DESEMPENO GAMERS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `gaming_pcs` (Equipo armado › PC gamer) |

##### Ámbito `PORTATILES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `WORKSTATION`, `PROART`, `ZBOOK`, `PRECISION`, `THINKPAD P` | `workstations` (Equipo armado › Workstations) |
| 2 | contiene: `GAMER`, `GAMING`, `TUF`, `ROG`, `LEGION`, `RAZER`, `PREDATOR`, `OMEN`, `VICTUS`, `KATANA` | `gaming_laptops` (Equipo armado › Laptops gamer) |
| 3 | subgrupo: `WORKSTATION` | `workstations` (Equipo armado › Workstations) |
| 4 | subgrupo: `GAMING` | `gaming_laptops` (Equipo armado › Laptops gamer) |
| 5 | por defecto | `laptops` (Equipo armado › Laptops) |

##### Ámbito `TABLETAS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `tablets` (Equipo armado › Tabletas) |

##### Ámbito `ALMACENAMIENTO`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `NAS`, `SYNOLOGY`, `QNAP`, `FLASHSTATION`, `BAHIA`, `SISTEMA DE ALMACENAMIENTO`, `GABINETE DAS` | `nas` (Almacenamiento › NAS) |
| 2 | subgrupo: `SISTEMA DE ALMACENAMIENTO` | `nas` (Almacenamiento › NAS) |
| 3 | por defecto | `backup_units` (Almacenamiento › Unidades de respaldo) |

##### Ámbito `REDES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | empieza por: `SWITCH DE CONSOLA`, `KVM SWITCH`, `SENSOR` | `network_accessories` (Redes y telefonía › Accesorios de red) |
| 2 | contiene: `SWITCH`; y no: `KVM` | `switches` (Redes y telefonía › Switches) |
| 3 | contiene: `CONTROLADORA SATA`, `CONTROLADORA SAS`, `CONTROLADORA RAID`, `PCIE CONTROLADORA`, `TARJETA CONTROLADORA` | `controller_cards` (Servidores › Tarjetas controladoras) |
| 4 | contiene: `ACCESS POINT`, `ACCESSPOINT`, `ACCES POINT`, `ACES POINT`, `ACESS POINT`, `PUNTO DE ACCESO`, `EAP`, `INSTANT ON` | `access_points` (Redes y telefonía › Access points) |
| 5 | contiene: `CONTROLADORA`, `CONTROLADOR` | `ap_controllers` (Redes y telefonía › Controladoras de access point) |
| 6 | contiene: `ROUTER`, `ROUTERS`, `RUTEADOR` | `routers` (Redes y telefonía › Routers) |
| 7 | contiene: `TARJETA DE RED`, `TARJETA INTERNA`, `TARJETA PCI`, `TARJETA SNMP`, `ADAPTADOR ETHERNET`, `ADAPTADOR DE RED`, `TARJETA EXTERNA`; y no: `USB` | `network_cards` (Redes y telefonía › Tarjetas de red) |
| 8 | contiene: `REPETIDOR`, `EXTENSOR`; y no: `POE` | `repeaters` (Redes y telefonía › Repetidores) |
| 9 | contiene: `GPON`, `OLT`, `ONU`, `FIBRA`, `DELTASTREAM` | `gpon_fiber` (Redes y telefonía › GPON y fibra) |
| 10 | subgrupo: `SWITCH` | `switches` (Redes y telefonía › Switches) |
| 11 | subgrupo: `ROUTER` | `routers` (Redes y telefonía › Routers) |
| 12 | subgrupo: `CONTROLADORA DE ACCESS POINT` | `ap_controllers` (Redes y telefonía › Controladoras de access point) |
| 13 | subgrupo: `ACCESS POINT` | `access_points` (Redes y telefonía › Access points) |
| 14 | y no: `USB`; subgrupo: `TARJETAS DE RED` | `network_cards` (Redes y telefonía › Tarjetas de red) |
| 15 | subgrupo: `REPETIDOR WIRELESS` | `repeaters` (Redes y telefonía › Repetidores) |
| 16 | subgrupo: `GPON` | `gpon_fiber` (Redes y telefonía › GPON y fibra) |
| 17 | por defecto | `network_accessories` (Redes y telefonía › Accesorios de red) |

##### Ámbito `TELEFONIA`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `phones` (Redes y telefonía › Teléfonos) |

##### Ámbito `CONMUTADORES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `pbx` (Redes y telefonía › Conmutadores telefónicos) |

##### Ámbito `COMUNICACIONES UNIFICADAS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `network_accessories` (Redes y telefonía › Accesorios de red) |

##### Ámbito `SOFTWARE`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `HPE␣`, `VMWARE`, `VCENTER`, `VSPHERE`, `ARUBA`, `WINDOWS SERVER`, `SQL SERVER`, `␣CAL␣`, `RDS`, `RHEL`, `RED HAT`, `SUSE`, `SYNOLOGY`, `QNAP`, `ZKBIO`, `CVSECURITY`, `X SIGN MANAGER`, `DIGITAL SIGNAGE`, `IVANTI`, `NET2PHONE`, `DATACENTER`, `DATACNTER`, `ESSENTIALS 20`, `BACKUP`, `VEEAM`, `HP ILO`, `␣ILO␣`, `SHAREPOINT SERVER`, `EXCHANGE SERVER`, `SYSTEM CENTER`, `CITRIX`, `NUTANIX`, `ESXI` | `infrastructure_licenses` (Software y servicios › Licencias de infraestructura) |
| 2 | contiene: `ANTIVIRUS`, `SECURITY`, `SEGURIDAD`, `DEFENDER`, `ESET`, `KASPERSKY`, `NORTON`, `MCAFEE`, `AVAST`, `AVIRA`, `BITDEFENDER`, `MALWARE`, `TREND MICRO`, `SAFE KIDS`, `PASSWORD` | `security_licenses` (Software y servicios › Antivirus y seguridad) |
| 3 | contiene: `WINDOWS 1`, `WINDOWS PRO`, `WINDOWS HOME`, `WINDOWS 7`, `WINDOWS 8`, `WINDOWS E3`, `WINDOWS E5`, `SISTEMA OPERATIVO`, `ESD WINDOWS`, `LINUX`, `CHROMEOS` | `operating_systems` (Software y servicios › Sistemas operativos) |
| 4 | contiene: `DYNAMICS`, `ASPEL`, `SIIGO`, `CONTPAQI`, `AUTOCAD`, `ADOBE`, `COREL` | `software_licenses` (Software y servicios › Licencias de software) |
| 5 | contiene: `OFFICE`, `365`, `PROJECT`, `VISIO`, `OUTLOOK`, `EXCHANGE ONLINE`, `TEAMS`, `SHAREPOINT`, `PLANNER`, `POWER AUTOMATE`, `POWER BI`, `ONENOTE`, `ONE NOTE`, `WORD`, `EXCEL` | `office_licenses` (Software y servicios › Ofimática) |
| 6 | solución: `REDES`, `SERVIDORES`, `ALMACENAMIENTO`, `SENALIZACION DIGITAL`, `VIDEO VIGILANCIA`, `CONTROL DE ACCESO Y ASISTENCIA`, `CIBERSEGURIDAD`, `TELEFONIA Y COMUNICACIONES UNIFICADAS`, `PUNTO DE VENTA POS`, `ENERGIA` | `infrastructure_licenses` (Software y servicios › Licencias de infraestructura) |
| 7 | por defecto | `software_licenses` (Software y servicios › Licencias de software) |

##### Ámbito `POLIZAS DE GARANTIA`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `warranties` (Software y servicios › Pólizas de garantía) |

##### Ámbito `POLIZA DE SERVICIO`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `support_services` (Software y servicios › Servicio y soporte) |

##### Ámbito `CONSUMIBLES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `FILAMENTO`, `RESINA`, `IMPRESION 3D`, `RESIN` | `printer_3d_supplies` (Impresión y digitalización › Insumos de impresión 3D) |
| 2 | por defecto | `printer_supplies` (Impresión y digitalización › Consumibles de impresión) |

##### Ámbito `IMPRESORAS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `printers` (Impresión y digitalización › Impresoras) |

##### Ámbito `MULTIFUNCIONALES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `multifunction` (Impresión y digitalización › Multifuncionales) |

##### Ámbito `SCANNER`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `scanners` (Impresión y digitalización › Escáneres) |

##### Ámbito `IMPRESORA DE AMPLIO FORMATO PLOTTER`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `plotters` (Impresión y digitalización › Plotters) |

##### Ámbito `CAMARAS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `WEBCAM`, `CAMARA WEB`, `VIDEOCONFERENCIA`, `STREAM` | `webcams` (Periféricos › Cámaras web y de videoconferencia) |
| 2 | contiene: `CANON EOS`, `NIKON`, `SONY ALPHA`, `CAMARA DIGITAL`, `MIRRORLESS`, `DSLR`, `POWERSHOT`, `GOPRO`, `GO PRO`, `REFLEX`, `LUMIX`, `FUJIFILM`, `INSTAX`, `CANON REBEL` | `digital_cameras` (Hogar y consumo › Cámaras digitales) |
| 3 | contiene: `SMART HOME`, `EZVIZ`, `TAPO`, `CASA INTELIGENTE` | `smart_home` (Hogar y consumo › Hogar inteligente) |
| 4 | subgrupo: `CAMARA WEB`, `CAMARA PARA VIDEOCONFERENCIA` | `webcams` (Periféricos › Cámaras web y de videoconferencia) |
| 5 | subgrupo: `CAMARA DIGITAL` | `digital_cameras` (Hogar y consumo › Cámaras digitales) |
| 6 | subgrupo: `CAMARA INTELIGENTE P SMART HOME` | `smart_home` (Hogar y consumo › Hogar inteligente) |
| 7 | por defecto | `surveillance_cameras` (Seguridad y videovigilancia › Cámaras de vigilancia) |

##### Ámbito `VIDEOGRABADORES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `VIDEOGRABADOR`, `GRABADOR`, `␣DVR`, `␣NVR`, `DVR␣`, `NVR␣` | `recorders` (Seguridad y videovigilancia › Grabadores DVR y NVR) |
| 2 | por defecto | `recorders` (Seguridad y videovigilancia › Grabadores DVR y NVR) |

##### Ámbito `CONTROL DE ACCESO Y ASISTENCIA`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `access_control` (Seguridad y videovigilancia › Control de acceso) |

##### Ámbito `ALARMAS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `alarms` (Seguridad y videovigilancia › Alarmas) |

##### Ámbito `SMART HOME`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `smart_home` (Hogar y consumo › Hogar inteligente) |

##### Ámbito `LECTOR DE CODIGOS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `barcode_scanners` (Punto de venta › Lectores de códigos de barras) |

##### Ámbito `TERMINAL POS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `pos_terminals` (Punto de venta › Terminales punto de venta) |

##### Ámbito `TERMINAL PORTATIL COLECTORA DE DATOS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `pos_terminals` (Punto de venta › Terminales punto de venta) |

##### Ámbito `CAJON DE DINERO`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `cash_drawers` (Punto de venta › Cajones de dinero) |

##### Ámbito `KIOSKO`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `kiosks` (Punto de venta › Kioscos) |

##### Ámbito `BASCULA`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `scales` (Punto de venta › Básculas) |

##### Ámbito `RELOJES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `smartwatches` (Hogar y consumo › Relojes inteligentes) |

##### Ámbito `ANIMALES Y MASCOTAS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `pets` (Hogar y consumo › Mascotas) |

##### Ámbito `ROBOTS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `robots` (Hogar y consumo › Robots) |

##### Ámbito `ELECTRODOMESTICOS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `appliances` (Hogar y consumo › Electrodomésticos) |

##### Ámbito `FREIDORA DE AIRE`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `appliances` (Hogar y consumo › Electrodomésticos) |

##### Ámbito `GAMES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `controllers` (Gaming y mobiliario › Controles y gamepad) |

##### Ámbito `CONTROLES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `controllers` (Gaming y mobiliario › Controles y gamepad) |

##### Ámbito `CONSOLAS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `consoles` (Gaming y mobiliario › Consolas) |

##### Ámbito `MUEBLES PARA OFICINA`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `desks` (Gaming y mobiliario › Escritorios) |

##### Ámbito `HERRAMIENTAS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `tools` (Otros › Herramientas) |

##### Ámbito `REFACCIONES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `spare_parts` (Otros › Refacciones) |

##### Ámbito `REFACCIONES GHIA HAIER`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `spare_parts` (Otros › Refacciones) |

##### Ámbito `SCOOTERS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `misc` (Otros › Otros) |

##### Ámbito `OPTICOS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `optical_drives` (Componentes de cómputo › Unidades ópticas) |

##### Ámbito `AUDIFONOS Y MICRO`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `CAMARA WEB`, `WEBCAM` | `webcams` (Periféricos › Cámaras web y de videoconferencia) |
| 2 | contiene: `AUDIFONO`, `DIADEMA`, `MICROFONO`, `HEADSET`, `HEADPHONE` | `headsets` (Periféricos › Audífonos y micrófonos) |
| 3 | por defecto | `headsets` (Periféricos › Audífonos y micrófonos) |

##### Ámbito `BOCINAS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `BOCINA`, `PARLANTE`, `SPEAKER`, `SOUNDBAR` | `speakers` (Periféricos › Bocinas y audio) |
| 2 | por defecto | `speakers` (Periféricos › Bocinas y audio) |

##### Ámbito `PRESENTADOR`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `presenters` (Periféricos › Presentadores) |

##### Ámbito `AIRE ACONDICIONADO`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `datacenter_cooling` (Servidores › Climatización de data center) |

##### Ámbito `TARJETA CONTROLADORA`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `controller_cards` (Servidores › Tarjetas controladoras) |

##### Ámbito `SERVIDORES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `servers` (Servidores › Servidores) |

##### Ámbito `PRODUCTOS DE LIMPIEZA`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `cleaning` (Accesorios de cómputo › Limpieza y mantenimiento) |

##### Ámbito `SOPORTES Y BASES P TV PROYECTORES DVD CONSOLAS BOCINAS PANTALLAS MONOTORES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `mounts` (Accesorios de cómputo › Soportes) |

##### Ámbito `BACK PACK MOCHILA`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `bags` (Accesorios de cómputo › Mochilas y fundas) |

##### Ámbito `MALETINES`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `bags` (Accesorios de cómputo › Mochilas y fundas) |

##### Ámbito `FUNDAS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | por defecto | `bags` (Accesorios de cómputo › Mochilas y fundas) |

##### Ámbito `ACCESORIOS`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `TARJETA PCI`, `TARJETA PCIE`, `PCI EXPRESS`, `TARJETA DE EXPANSION`; y no: `RED`, `SATA`, `SAS` | `expansion_cards` (Componentes de cómputo › Tarjetas de expansión) |
| 2 | contiene: `TARJETA DE RED` | `network_cards` (Redes y telefonía › Tarjetas de red) |
| 3 | empieza por: `RACK`, `GABINETE DE RACK`, `GABINETE RACK` | `racks` (Servidores › Racks y gabinetes) |
| 4 | contiene: `POWER BANK`, `POWERBANK`, `CARGADOR`; y no: `PARA CAMARA`, `SERVIDOR` | `chargers` (Accesorios de cómputo › Cargadores) |
| 5 | contiene: `TRANSCEIVER`, `SFP`, `RJ45`, `KEYSTONE`, `PATCH PANEL`, `CHAROLA`, `CONVERTIDOR DE MEDIOS`, `INYECTOR POE`, `POE`, `MODULO TRANSCEPTOR`, `FIBRA OPTICA`, `ANTENA`, `PLUG RJ45`, `FACEPLATE`, `DIRECTOR DE CABLE`, `ADMINISTRADOR DE CABLE`, `PATCH CORD`, `CONECTOR LC`, `CONECTOR SC`, `MEDIA CONVERTER`, `ARUBA`, `NETWORKING`, `PARA SWITCH`, `ADAPTADOR DE RED`, `ACCESORIO DE RED`, `GABINETE PARA RED`, `ORGANIZADOR`, `INTELLINET`, `CONEXION DIRECTA` | `network_accessories` (Redes y telefonía › Accesorios de red) |
| 6 | empieza por: `HUAWEI`; contiene: `HUAWEI` | `power_accessories` (Energía › Accesorios de energía) |
| 7 | contiene: `BATTERY PACK`, `CABLE FOR UPS`, `PARA NO BREAK`, `NETMAN`, `REEMPLAZO DE BATERIA`, `ENTORNO`, `ENVIRONMENT`, `TEMPERATURE`, `TRANSFORMADOR ISOLADO`, `PARA UPS`, `MODULO EBM`, `SENSOR DE`; y no: `SERVIDOR` | `power_accessories` (Energía › Accesorios de energía) |
| 8 | contiene: `RACK`, `19 PULGADAS`, `␣GABINETE DE 19`; y no: `RIEL`, `RAIL`, `PARA RACK`, `MONTAJE`, `TORNILLO`, `VENTILADOR`, `BANDEJA`, `CHAROLA` | `racks` (Servidores › Racks y gabinetes) |
| 9 | empieza por: `HPE␣`, `HP␣`, `LENOVO THINKSYSTEM`, `THINKSYSTEM`, `DELL POWEREDGE`, `CISCO␣`, `QNAP␣`, `SYNOLOGY␣`, `BEZL`, `KIT DE RIEL`, `RIEL`, `DISPOSITIVO DE ARRANQUE`, `KIT DE DISIPADOR` | `server_accessories` (Servidores › Accesorios de servidor) |
| 10 | contiene: `PROLIANT`, `PARA SERVIDOR`, `SERVIDOR`, `THINKSYSTEM`, `RIEL`, `RAIL`, `BEZL`, `PARA GABINETE DE RACK`, `PARA RACK`, `BATERIA PARA SERVIDOR`, `DISPOSITIVO DE ARRANQUE`, `HPE␣`, `HEAT SINK`, `PARA DL`, `PARA ML`; y no: `ARUBA`, `TRANSCEIVER` | `server_accessories` (Servidores › Accesorios de servidor) |
| 11 | empieza por: `SILLA`, `SILLON`, `BUTACA` | `furniture` (Gaming y mobiliario › Sillas y mobiliario) |
| 12 | empieza por: `ESCRITORIO`, `MESA DE`, `MESA PARA`, `MESA ERGONOMICA`, `ESTACION DE TRABAJO` | `desks` (Gaming y mobiliario › Escritorios) |
| 13 | contiene: `GAMEPAD`, `JOYSTICK`, `VOLANTE`, `CONTROL INALAMBRICO`, `CONTROL ALAMBRICO`, `CONTROL GAMER`, `DUALSHOCK`, `XBOX WIRELESS`, `CONTROL BLUETOOTH`, `CONTROL PARA` | `controllers` (Gaming y mobiliario › Controles y gamepad) |
| 14 | empieza por: `BASE CARGADOR`, `ESTACION DE CARGA`, `DOCK DE CARGA`, `ADAPTADOR DE CORRIENTE` | `chargers` (Accesorios de cómputo › Cargadores) |
| 15 | empieza por: `VIDEO BALUN`, `CAJA DE CONEXION`, `CAJA JUNCTION`, `FUENTE 12V`, `TRANSCEPTOR DAHUA`, `SOPORTE PARA CAMARA`, `CUBIERTA PARA CAMARA`, `PROBADOR` | `camera_accessories` (Seguridad y videovigilancia › Accesorios de cámara) |
| 16 | contiene: `DAHUA`, `12VDC`, `PSU1204`, `PARA CAMARA`, `PARA NVR`, `PARA DVR`, `CONECTOR BNC`, `CABLE COAXIAL`, `PARA CCTV`, `HIKVISION`, `PARA VIDEOVIGILANCIA`, `PARA CAMARAS` | `camera_accessories` (Seguridad y videovigilancia › Accesorios de cámara) |
| 17 | contiene: `PANTALLA MULTIMEDIA`, `PANTALLA DE PROYECCION`, `PANTALLA PROYECCION`, `LENTE`, `PARA PROYECTOR`, `PROYECTOR`, `TRIPIE`, `PANTALLA ELECTRICA`, `PANTALLA DE LONA` | `projector_accessories` (Pantallas y proyección › Accesorios de proyector) |
| 18 | contiene: `MOUSEPAD`, `MOUSE PAD`, `DESCANSA MUNECAS`, `DESK PAD`, `TAPETE`, `ALFOMBRILLA` | `mouse_pads` (Accesorios de cómputo › Mouse pads) |
| 19 | empieza por: `BANDEJA`, `RODILLO`, `TAMBOR`, `FUSOR`, `CAJA DE MANTENIMIENTO`, `KIT DE MANTENIMIENTO`, `CREALITY` | `printer_accessories` (Impresión y digitalización › Accesorios de impresora) |
| 20 | contiene: `PARA IMPRESORA`, `PARA MULTIFUNCIONAL`, `EXTRACTOR`, `MAINTENANCE BOX`, `PARA PLOTTER` | `printer_accessories` (Impresión y digitalización › Accesorios de impresora) |
| 21 | contiene: `CARCASA`, `ENCLOSURE`, `GABINETE EXTERNO`, `ESTACION DE ACOPLAMIENTO`, `GABINETE ADAPTADOR`, `GABINETE DE DISCO`, `DOCKING NVME`, `ADAPTADOR DE DISCO`, `CASE EXTERNO` | `drive_enclosures` (Accesorios de cómputo › Carcasas para disco) |
| 22 | empieza por: `VIDEOCONFERENCIA`, `CONTROLADOR TACTIL`, `SISTEMA DE VIDEO`, `CABINA DE SONIDO`, `SOUNDBAR`, `CAMARA DE VIDEO`, `WEBCAM`, `CAMARA WEB` | `webcams` (Periféricos › Cámaras web y de videoconferencia) |
| 23 | contiene: `WEBCAM`, `CAMARA WEB`, `MICROFONO RALLY`, `RALLY`, `TAP IP`, `ROOMMATE`, `THINKSMART`, `MEDIA BAR`, `MEETUP`, `PARA SALAS`, `HUAWEI MEDIA`, `KONFTEL`, `PARA VIDEOCONFERENCIA` | `webcams` (Periféricos › Cámaras web y de videoconferencia) |
| 24 | empieza por: `CANDADO`, `BASE ENFRIADORA`, `SOPORTE LAPTOP`, `BASE DELL`, `BASE HP`, `BASE LENOVO`, `BASE DE CONEXION`, `REPLICADOR`, `DOCK DELL`, `DOCK HP`, `DOCK LENOVO`, `DOCKING DELL`, `DOCKING LENOVO`, `DOCKING HP`, `LENOVO THINK DOCK`, `THUNDERBOLT`, `PARA LAPTOP` | `laptop_accessory` (Accesorios de cómputo › Accesorios de laptop) |
| 25 | contiene: `K SLOT`, `ANTIRROBO`, `CANDADO`, `PARA LAPTOP`, `ENFRIADORA` | `laptop_accessory` (Accesorios de cómputo › Accesorios de laptop) |
| 26 | empieza por: `ADAPTADOR`, `HUB USB`, `HUB␣`, `CONCENTRADOR`, `DOCKING STATION`, `VIDEO SPLITTER`, `CONVERTIDOR`, `MUX`, `EXTENSOR`, `REPETIDOR USB`, `SWITCH KVM`, `KVM`, `LECTOR DE TARJETAS`, `CAPTURADORA`, `SPLITTER`, `RECEPTOR`, `TRANSMISOR`, `EMISOR`, `ADAPTADORES` | `usb_adapters` (Accesorios de cómputo › Adaptadores y hubs USB) |
| 27 | contiene: `VIDEO SPLITTER`, `CONVERTIDOR`, `EXTENSOR HDMI`, `␣KVM␣`, `ADAPTADOR USB`, `HUB␣` | `usb_adapters` (Accesorios de cómputo › Adaptadores y hubs USB) |
| 28 | empieza por: `DOCKING`, `DOCK`, `PORTATIL`, `NOTEBOOK` | `laptop_accessory` (Accesorios de cómputo › Accesorios de laptop) |
| 29 | contiene: `PASTA TERMICA`, `LIMPIADOR`, `AIRE COMPRIMIDO`, `LIMPIEZA`, `ESPONJA`, `CEPILLO`, `TOALLA DE MICROFIBRA`, `DESINFECTANTE` | `cleaning` (Accesorios de cómputo › Limpieza y mantenimiento) |
| 30 | contiene: `MOCHILA`, `FUNDA`, `MALETIN`, `BACKPACK`, `BOLSO` | `bags` (Accesorios de cómputo › Mochilas y fundas) |
| 31 | empieza por: `SOPORTE`, `BASE PARA`, `MONTAJE`, `BRAZO`, `ARO DE`, `STAND`, `PORTA`, `PISO`, `PARED` | `mounts` (Accesorios de cómputo › Soportes) |
| 32 | contiene: `SOPORTE`, `MONTAJE`, `BRAZO`, `VESA` | `mounts` (Accesorios de cómputo › Soportes) |
| 33 | contiene: `CABLE`, `CABLES` | `cables` (Accesorios de cómputo › Cables) |
| 34 | subgrupo: `CAMARAS` | `camera_accessories` (Seguridad y videovigilancia › Accesorios de cámara) |
| 35 | subgrupo: `IMPRESORAS` | `printer_accessories` (Impresión y digitalización › Accesorios de impresora) |
| 36 | subgrupo: `GABINETE DE DISCOS DUROS` | `drive_enclosures` (Accesorios de cómputo › Carcasas para disco) |
| 37 | subgrupo: `PORTATIL` | `laptop_accessory` (Accesorios de cómputo › Accesorios de laptop) |
| 38 | subgrupo: `VIDEOCONFERENCIA` | `webcams` (Periféricos › Cámaras web y de videoconferencia) |
| 39 | subgrupo: `VIDEOPROYECTORES` | `projector_accessories` (Pantallas y proyección › Accesorios de proyector) |
| 40 | subgrupo: `MOUSE PADS` | `mouse_pads` (Accesorios de cómputo › Mouse pads) |
| 41 | subgrupo: `CARGADOR DE PARED`, `BASE CARGADOR`, `POWER BANK` | `chargers` (Accesorios de cómputo › Cargadores) |
| 42 | subgrupo: `ADAPTADORES`, `CONECTIVIDAD`, `HUB USB` | `usb_adapters` (Accesorios de cómputo › Adaptadores y hubs USB) |
| 43 | subgrupo: `RACK`, `REDES`, `TRANSCEIVER`, `INYECTOR POE`, `JACKS`, `COPLE` | `network_accessories` (Redes y telefonía › Accesorios de red) |
| 44 | subgrupo: `SENSORES`, `ENERGIA` | `power_accessories` (Energía › Accesorios de energía) |
| 45 | subgrupo: `SERVIDORES` | `server_accessories` (Servidores › Accesorios de servidor) |
| 46 | subgrupo: `GAMERS`, `OFICINA` | `furniture` (Gaming y mobiliario › Sillas y mobiliario) |
| 47 | subgrupo: `PASTAS TERMICAS` | `cleaning` (Accesorios de cómputo › Limpieza y mantenimiento) |
| 48 | subgrupo: `BASE` | `mounts` (Accesorios de cómputo › Soportes) |
| 49 | por defecto | `computer_accessory` (Accesorios de cómputo › Accesorio de cómputo) |

##### Ámbito `*`

| # | Condición | Subcategoría |
|---|---|---|
| 1 | contiene: `EXTERNO`, `EXTERNA`, `PORTABLE`; y no: `SERVID` | `external_drives` (Almacenamiento › Discos externos) |
| 2 | contiene: `CARCASA`, `ENCLOSURE`, `GABINETE EXTERNO`, `USB A SSD`, `USB A SDD`, `PARA SSDS`, `M 2 NVME Y SATA`, `GABINETE ADAPTADOR`, `GABINETE DE DISCO`, `ESTACION DE ACOPLAMIENTO` | `drive_enclosures` (Accesorios de cómputo › Carcasas para disco) |
| 3 | contiene: `RACK`, `GABINETE DE 19`, `GABINETE 19` | `racks` (Servidores › Racks y gabinetes) |
| 4 | contiene: `DISCO`, `SSD`, `HDD`, `UNIDAD`; contiene: `SERVIDOR`, `SAS␣`, `ENTERPRISE`, `DATACENTER`, `DATA CENTER`, `THINKSYSTEM` | `server_drives` (Servidores › Discos de servidor) |
| 5 | contiene: `XEON`, `EPYC` | `server_cpus` (Servidores › Procesadores de servidor) |
| 6 | contiene: `ECC`, `RDIMM`, `LRDIMM`, `REGISTRAD`, `SMART MEMORY`, `PARA SERVIDOR`, `THINKSYSTEM`, `PROLIANT` | `server_memory` (Servidores › Memorias de servidor) |
| 7 | contiene: `SERVIDOR`, `POWEREDGE`, `PROLIANT`, `THINKSYSTEM` | `servers` (Servidores › Servidores) |
| 8 | contiene: `␣NAS␣`, `NAS␣`, `SYNOLOGY`, `QNAP` | `nas` (Almacenamiento › NAS) |
| 9 | contiene: `MICRO SD`, `MICROSD`, `SDHC`, `SDXC`, `TARJETA SD`, `TARJETA DE MEMORIA`, `CFEXPRESS`, `COMPACT FLASH`, `FLASH CARD` | `memory_cards` (Almacenamiento › Tarjetas de memoria) |
| 10 | contiene: `MEMORIA USB`, `PENDRIVE`, `USB FLASH`, `FLASH DRIVE`, `MEMORIA FLASH`, `USB STICK`, `THUMB DRIVE` | `usb_drives` (Almacenamiento › Memorias USB) |
| 11 | contiene: `NAS`, `SYNOLOGY`, `QNAP` | `nas_memory` (Almacenamiento › Memoria para NAS) |
| 12 | contiene: `SSD`, `ESTADO SOLIDO`, `NVME`; y no: `NOTEBOOK`, `LAPTOP`, `COMPUTADORA`, `PC␣`, `GABINETE` | `internal_ssd` (Almacenamiento › SSD internos) |
| 13 | contiene: `DISCO DURO`, `␣HDD`, `DD INTERNO`, `HARD DRIVE`, `DISCO INTERNO` | `internal_hdd` (Almacenamiento › Discos duros internos) |
| 14 | contiene: `TABLET`, `IPAD`; y no: `PROCESADOR`, `INTEL CORE`, `RYZEN`, `CORE I`, `LAPTOP`, `GABINETE`, `FUENTE` | `tablets` (Equipo armado › Tabletas) |
| 15 | contiene: `WORKSTATION`, `PROART`, `ZBOOK`, `PRECISION` | `workstations` (Equipo armado › Workstations) |
| 16 | contiene: `LAPTOP GAMER`, `NOTEBOOK GAMER`, `PORTATIL GAMER`, `GAMING LAPTOP` | `gaming_laptops` (Equipo armado › Laptops gamer) |
| 17 | contiene: `LAPTOP`, `NOTEBOOK`, `MACBOOK`, `ULTRABOOK`, `PORTATIL` | `laptops` (Equipo armado › Laptops) |
| 18 | contiene: `ALL IN ONE`, `TODO EN UNO`, `AIO␣`, `IMAC` | `all_in_ones` (Equipo armado › PC todo en uno) |
| 19 | contiene: `MINI PC`, `MINIPC`, `␣NUC␣` | `mini_pcs` (Equipo armado › Mini PC) |
| 20 | contiene: `COMPUTADORA`, `DESKTOP`, `PC DE ESCRITORIO`, `PC GAMER`, `CPU␣`, `␣TORRE␣`; contiene: `GB RAM`, `GB DDR`, `SSD`, `DDR4␣`, `DDR5␣`, `␣RAM␣`; y no: `PROCESADOR`, `TARJETA MADRE`, `MOTHERBOARD`, `MONITOR` | `desktop_pcs` (Equipo armado › PC de escritorio) |
| 21 | contiene: `TARJETA MADRE`, `MOTHERBOARD`, `PLACA MADRE`, `MAINBOARD`, `B760`, `Z790`, `H610`, `B650`, `X670`, `B850`, `X870`, `A520`, `B550`, `H510`, `Z690`, `B860`, `Z890`, `H810`, `B560`, `Z590`, `Z840`, `X570`, `H670`, `Q670`, `A320`, `B460`, `H570`, `B660`, `Z490`, `B450`; y no: `RTX`, `GTX`, `RADEON`, `GEFORCE`, `FUENTE`, `GABINETE`, `MONITOR`, `TECLADO`, `MOUSE`, `SSD`, `DISCO`, `MEMORIA`, `PROCESADOR`, `NVIDIA`, `NOTEBOOK`, `LAPTOP`, `ROUTER`, `SWITCH` | `motherboards` (Componentes de cómputo › Tarjetas madre) |
| 22 | contiene: `PROCESADOR`, `CORE I3`, `CORE I5`, `CORE I7`, `CORE I9`, `RYZEN␣`, `INTEL CORE`, `CORE ULTRA`, `PENTIUM`, `CELERON` | `cpus` (Componentes de cómputo › Procesadores) |
| 23 | contiene: `TARJETA DE VIDEO`, `TARJETA GRAFICA`, `GRAFICA`, `GEFORCE`, `RADEON`, `GTX`, `RTX`, `GRAPHICS`, `NVIDIA`, `VIDEO NVIDIA`, `VIDEO AMD` | `gpus` (Componentes de cómputo › Tarjetas de video) |
| 24 | contiene: `CARGADOR`, `POWER BANK`, `ADAPTADOR DE CORRIENTE` | `chargers` (Accesorios de cómputo › Cargadores) |
| 25 | contiene: `FUENTE DE PODER`, `FUENTE DE ALIMENTACION`, `POWER SUPPLY`, `FUENTES DE PODER`; y no: `CAMARA`, `MINIPRINTER`, `PROYECTOR`, `NOTEBOOK`, `LAPTOP`, `PORTATIL`, `SWITCH`, `ROUTER`, `ACCESS POINT`, `SERVID`, `HPE␣`, `ARUBA`, `LENOVO`, `DATACENTER`, `CCTV`, `12VDC`, `12 VDC`, `12VCC`, `HOT PLUG`, `FLEX SLOT` | `psus` (Energía › Fuentes de poder) |
| 26 | contiene: `FUENTE DE PODER`, `FUENTE DE ALIMENTACION`, `POWER SUPPLY`, `FUENTES DE PODER` | `specific_psus` (Energía › Fuentes de uso específico) |
| 27 | contiene: `ENFRIAMIENTO LIQUIDO`, `DISIPADOR LIQUIDO`, `LIQUID COOLER`, `WATER COOL`, `AIO␣`, `ENFRIAMIENTO POR LIQUIDO`, `KIT DE ENFRIAMIENTO LIQUIDO` | `liquid_coolers` (Componentes de cómputo › Enfriadores líquidos) |
| 28 | contiene: `ENFRIAMIENTO DE AIRE`, `DISIPADOR DE AIRE`, `DISIPADOR DE CALOR`, `CPU COOLER`, `AIR COOLER`, `COOLER PARA`, `ENFRIADOR DE AIRE`, `DISIPADOR` | `air_coolers` (Componentes de cómputo › Enfriadores de aire) |
| 29 | contiene: `VENTILADOR`, `FAN␣`, `FANS`, `ARGB` | `case_fans` (Componentes de cómputo › Ventiladores de gabinete) |
| 30 | contiene: `MEMORIA RAM`, `MEMORIA DDR`, `DDR3`, `DDR4`, `DDR5`, `SODIMM`, `UDIMM`, `DIMM`, `RAM` | `ram` (Componentes de cómputo › Memoria RAM) |
| 31 | contiene: `GABINETE`, `CHASIS`, `CASE PARA PC`, `CASE GAMER`, `CASE ATX`, `TORRE` | `cases` (Componentes de cómputo › Gabinetes) |
| 32 | contiene: `WINDOWS SERVER`, `␣CAL␣`, `SQL SERVER`, `VMWARE`, `ESSENTIALS`, `DATACENTER` | `infrastructure_licenses` (Software y servicios › Licencias de infraestructura) |
| 33 | contiene: `ANTIVIRUS`, `ESET`, `KASPERSKY`, `NORTON`, `MCAFEE`, `AVAST`, `BITDEFENDER`, `SEGURIDAD`, `SECURITY`, `DEFENDER` | `security_licenses` (Software y servicios › Antivirus y seguridad) |
| 34 | contiene: `WINDOWS 1`, `WINDOWS PRO`, `WINDOWS HOME`, `WINDOWS 11`, `WINDOWS 10`, `SISTEMA OPERATIVO`, `LINUX UBUNTU` | `operating_systems` (Software y servicios › Sistemas operativos) |
| 35 | contiene: `OFFICE`, `365`, `PROJECT`, `VISIO`, `OUTLOOK` | `office_licenses` (Software y servicios › Ofimática) |
| 36 | contiene: `LICENCIA`, `SUSCRIPCION` | `software_licenses` (Software y servicios › Licencias de software) |
| 37 | contiene: `PANTALLA INTERACTIVA`, `PIZARRON`, `PIZARRA INTERACTIVA` | `interactive_displays` (Pantallas y proyección › Pantallas interactivas) |
| 38 | contiene: `PROYECTOR`, `VIDEOPROYECTOR` | `projectors` (Pantallas y proyección › Videoproyectores) |
| 39 | contiene: `TELEVISOR`, `TELEVISION`, `SMART TV` | `tvs` (Pantallas y proyección › Televisores) |
| 40 | contiene: `MONITOR POS`, `MONITOR PARA POS`, `MONITOR PUNTO DE VENTA`, `MONITOR DE PUNTO DE VENTA`, `MONITOR PARA CAJA` | `pos_monitors` (Pantallas y proyección › Monitores de punto de venta) |
| 41 | contiene: `MONITOR GAMER`, `MONITOR GAMING` | `gaming_monitors` (Pantallas y proyección › Monitores gamer) |
| 42 | contiene: `MONITOR TACTIL`, `MONITOR INTERACTIVO`, `MONITOR TOUCH`, `MONITOR MULTI TOUCH`, `TOUCH SCREEN MONITOR`, `MONITOR CON TOUCH` | `touch_monitors` (Pantallas y proyección › Monitores táctiles e interactivos) |
| 43 | contiene: `MONITOR`, `PANTALLA` | `monitors` (Pantallas y proyección › Monitores de computo) |
| 44 | contiene: `TECLADO Y MOUSE`, `MOUSE Y TECLADO`, `KIT TECLADO`, `KIT MOUSE`, `COMBO TECLADO`, `TECLADO MOUSE`, `TECLADO CON MOUSE` | `keyboard_mouse_kits` (Periféricos › Kits de teclado y mouse) |
| 45 | contiene: `MOUSEPAD`, `MOUSE PAD`, `DESK PAD`, `TAPETE` | `mouse_pads` (Accesorios de cómputo › Mouse pads) |
| 46 | contiene: `MOUSE`, `RATON` | `mice` (Periféricos › Mouse) |
| 47 | contiene: `TECLADO` | `keyboards` (Periféricos › Teclados) |
| 48 | contiene: `WEBCAM`, `CAMARA WEB`, `CAMARA DE VIDEOCONFERENCIA` | `webcams` (Periféricos › Cámaras web y de videoconferencia) |
| 49 | contiene: `AUDIFONO`, `DIADEMA`, `HEADSET`, `HEADPHONE`, `MICROFONO` | `headsets` (Periféricos › Audífonos y micrófonos) |
| 50 | contiene: `BOCINA`, `PARLANTE`, `SPEAKER`, `SOUNDBAR` | `speakers` (Periféricos › Bocinas y audio) |
| 51 | contiene: `NVR`, `DVR`, `VIDEOGRABADOR` | `recorders` (Seguridad y videovigilancia › Grabadores DVR y NVR) |
| 52 | contiene: `CAMARA IP`, `CAMARA DE VIGILANCIA`, `CAMARA CCTV`, `CAMARA SEGURIDAD`, `CAMARA WIFI`, `CAMARA THERMAL`, `DOME` | `surveillance_cameras` (Seguridad y videovigilancia › Cámaras de vigilancia) |
| 53 | contiene: `CONTROL DE ACCESO`, `BIOMETRICO`, `LECTOR DE HUELLAS`, `VIDEOPORTERO`, `CHECADOR` | `access_control` (Seguridad y videovigilancia › Control de acceso) |
| 54 | contiene: `ALARMA`, `SENSOR DE MOVIMIENTO`, `DETECTOR DE` | `alarms` (Seguridad y videovigilancia › Alarmas) |
| 55 | contiene: `LECTOR DE CODIGOS`, `LECTOR DE BARRAS`, `ESCANER DE CODIGO`, `BARCODE SCANNER` | `barcode_scanners` (Punto de venta › Lectores de códigos de barras) |
| 56 | contiene: `TERMINAL PUNTO DE VENTA`, `TERMINAL POS`, `TERMINAL PARA PUNTO DE VENTA` | `pos_terminals` (Punto de venta › Terminales punto de venta) |
| 57 | contiene: `FILAMENTO`, `RESINA 3D`, `RESINA PARA IMPRESION` | `printer_3d_supplies` (Impresión y digitalización › Insumos de impresión 3D) |
| 58 | contiene: `TONER`, `CARTUCHO`, `TINTA`, `CINTA␣`, `TAMBOR`, `BOTELLA DE TINTA`, `BOLSA DE TINTA` | `printer_supplies` (Impresión y digitalización › Consumibles de impresión) |
| 59 | contiene: `MULTIFUNCIONAL` | `multifunction` (Impresión y digitalización › Multifuncionales) |
| 60 | contiene: `IMPRESORA`, `PLOTTER` | `printers` (Impresión y digitalización › Impresoras) |
| 61 | contiene: `ESCANER`, `SCANNER`, `DIGITALIZADOR` | `scanners` (Impresión y digitalización › Escáneres) |
| 62 | contiene: `NO BREAK`, `NOBREAK`, `␣UPS`, `UPS␣`; y no: `BATERIA`, `BANCO DE`, `CARTUCHO` | `ups` (Energía › No-breaks) |
| 63 | contiene: `REGULADOR`, `SUPRESOR`, `ACONDICIONADOR`, `PROTECTOR CONTRA` | `regulators` (Energía › Reguladores y supresores) |
| 64 | contiene: `BATERIA`, `BANCO DE BATERIA`, `CARTUCHO DE BATERIA` | `ups_batteries` (Energía › Baterías para no-break) |
| 65 | contiene: `PDU`, `MULTICONTACTO`, `POWER STRIP`, `REGLETA` | `pdus` (Energía › PDU y multicontacto) |
| 66 | contiene: `SWITCH`; y no: `KVM` | `switches` (Redes y telefonía › Switches) |
| 67 | contiene: `ROUTER`, `RUTEADOR` | `routers` (Redes y telefonía › Routers) |
| 68 | contiene: `ACCESS POINT`, `ACCES POINT`, `PUNTO DE ACCESO` | `access_points` (Redes y telefonía › Access points) |
| 69 | contiene: `TARJETA DE RED`, `ADAPTADOR DE RED`, `ADAPTADOR ETHERNET`, `TARJETA RED`, `TARJETA WIFI`, `ADAPTADOR WIFI`; y no: `USB` | `network_cards` (Redes y telefonía › Tarjetas de red) |
| 70 | contiene: `CABLE DE RED`, `PATCH CORD`, `CABLE UTP`, `CABLE CAT`, `CABLE ETHERNET`, `RJ45` | `network_cables` (Redes y telefonía › Cables de red) |
| 71 | contiene: `TRANSCEIVER`, `SFP`, `INYECTOR POE`, `KEYSTONE`, `PATCH PANEL`, `ACCESS POINT` | `network_accessories` (Redes y telefonía › Accesorios de red) |
| 72 | contiene: `TELEFONO`, `CELULAR` | `phones` (Redes y telefonía › Teléfonos) |
| 73 | contiene: `TARJETA PCI`, `TARJETA PCIE`, `PCI EXPRESS`, `TARJETA DE EXPANSION` | `expansion_cards` (Componentes de cómputo › Tarjetas de expansión) |
| 74 | contiene: `SOPORTE`, `BASE PARA MONITOR`, `MONTAJE VESA`, `BRAZO` | `mounts` (Accesorios de cómputo › Soportes) |
| 75 | contiene: `MOCHILA`, `FUNDA`, `MALETIN` | `bags` (Accesorios de cómputo › Mochilas y fundas) |
| 76 | contiene: `PASTA TERMICA`, `LIMPIADOR`, `AIRE COMPRIMIDO` | `cleaning` (Accesorios de cómputo › Limpieza y mantenimiento) |
| 77 | contiene: `BASE ENFRIADORA`, `CANDADO`, `PARA LAPTOP`, `DOCKING`, `THUNDERBOLT` | `laptop_accessory` (Accesorios de cómputo › Accesorios de laptop) |
| 78 | contiene: `ADAPTADOR`, `HUB USB`, `HUB␣`, `CONVERTIDOR`, `SPLITTER` | `usb_adapters` (Accesorios de cómputo › Adaptadores y hubs USB) |
| 79 | contiene: `CABLE`, `CABLES` | `cables` (Accesorios de cómputo › Cables) |
| 80 | contiene: `SILLA GAMER`, `SILLA`, `ESCRITORIO GAMER` | `furniture` (Gaming y mobiliario › Sillas y mobiliario) |
| 81 | contiene: `GAMEPAD`, `JOYSTICK`, `CONTROL INALAMBRICO` | `controllers` (Gaming y mobiliario › Controles y gamepad) |
| 82 | contiene: `SMART HOME`, `ASISTENTE INTELIGENTE`, `BOMBILLA INTELIGENTE`, `CONTACTOR INTELIGENTE`, `CAMARA INTELIGENTE` | `smart_home` (Hogar y consumo › Hogar inteligente) |
| 83 | contiene: `SMARTWATCH`, `RELOJ INTELIGENTE`, `SMARTBAND`, `PULSERA` | `smartwatches` (Hogar y consumo › Relojes inteligentes) |
| 84 | contiene: `ACCESORIO`, `HUB`, `ADAPTADOR`, `BASE`, `SOPORTE`, `CABLE`, `KIT` | `computer_accessory` (Accesorios de cómputo › Accesorio de cómputo) |

#### C. Departamentos que abarcan varios ámbitos (arroba y nombres heredados)

`-` desactiva los destinos por defecto de los ámbitos. «Destino» se usa si ninguna regla de texto aplica.

| Departamento | Ámbitos, en orden | Destino |
|---|---|---|
| COMPONENTES | `TECLADO Y MOUSE`, `TECLADOS`, `MOUSE`, `GABINETES`, `ENERGIA`, `VENTILADORES`, `TARJETA MADRE`, `PROCESADORES`, `MEMORIAS`, `VIDEO`, `OPTICOS`, `REDES`, `ACCESORIOS`, `CABLES`, `CAMARAS`, `GABINETE DE RACK`, `TARJETA CONTROLADORA`, `SERVIDORES`, `IMPRESORAS`, `PRODUCTOS DE LIMPIEZA` | — |
| MEMORIA RAM | `MEMORIAS` | — |
| MEMORIAS | `MEMORIAS` | `memory_cards` |
| MOTHER BOARD | `TARJETA MADRE` | — |
| TARJETA DE VIDEO | `VIDEOPROYECTOR`, `VIDEOGRABADORES`, `VIDEOCONFERENCIA`, `ACCESO VIDEOCONFERENCIA`, `VIDEO` | `gpus` |
| PROCESADORES | `PROCESADORES` | — |
| MONITORES | `MONITORES` | — |
| SSD INTERNO | `DISCOS DUROS` | `internal_ssd` |
| SSD | `DISCOS DUROS` | `internal_ssd` |
| DD INTERNO | `DISCOS DUROS` | `internal_hdd` |
| DISCO DURO | `DISCOS DUROS` | `internal_hdd` |
| DD EXTERNO | `DISCOS DUROS` | `external_drives` |
| SSD EXTERNO | `DISCOS DUROS` | `external_drives` |
| ENFRIAMIENTO | `VENTILADORES` | `air_coolers` |
| PERIFERICOS | `TECLADO Y MOUSE`, `TECLADOS`, `MOUSE`, `AUDIFONOS Y MICRO`, `BOCINAS`, `PRESENTADOR`, `CAMARAS` | — |
| ACCESORIOS | `ACCESORIOS`, `CABLES` | `computer_accessory` |
| REDES | `REDES`, `CABLES` | `network_accessories` |
| COMPUTADORAS | `PC S` | — |
| LECTORES Y GRABADORES | `OPTICOS` | — |
| LECTORES | `OPTICOS` | — |
