<div align="center">

<img src="src/assets/nykniu-logo.png" alt="Generador de Presupuestos" width="110">

# ⚙️ Generador de Presupuestos

**Cotiza, arma y vende equipos de cómputo — con inventario multi-proveedor en tiempo real.**

![Rust](https://img.shields.io/badge/Rust-estable-DEA584?logo=rust&logoColor=3b4252)
![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri&logoColor=3b4252)
![TypeScript](https://img.shields.io/badge/TypeScript-3178C6?logo=typescript&logoColor=white)
![SQLite](https://img.shields.io/badge/SQLite-WAL%20·%203FN-003B57?logo=sqlite&logoColor=white)
![Tests](https://img.shields.io/badge/tests-231%20%E2%9C%94-3FB950)
![Licencia](https://img.shields.io/badge/licencia-GPL--3.0-A42E2B?logo=gnu&logoColor=white)

Aplicación de escritorio para cotizar y vender computadoras armadas **y
productos individuales**, con inventario multi-proveedor (arroba y CVA),
cálculo de ganancias, notas de venta exportables a PDF/PNG y base de datos
SQLite normalizada.

</div>

---

## 🚀 Compilar y ejecutar

| Requisito | Nota |
|---|---|
| [Rust](https://rustup.rs) | canal estable |
| [Node.js](https://nodejs.org) 18+ | |

Los Excel del proveedor (`.xlsx` y también `.xls`) los lee `calamine` dentro
de la propia app: no hace falta LibreOffice ni ningún otro programa.

```bash
npm install
npm run tauri dev     # desarrollo
npm run tauri build   # producción (.app / .dmg / .msi según tu SO)
```

## 📥 Primera corrida (importante)

La aplicación **no incluye catálogo de productos**: cada instalación genera
el suyo desde el Excel de su proveedor. Dos caminos:

### Opción A — Importar Excel directo ✅ (recomendada)

1. Abre la app → pestaña **Ajustes**.
2. Botón **"⤒ Importar Excel del proveedor (.xlsx)"** y elige la lista.
3. La app detecta el formato por sus encabezados (CVA, arroba o genérico)
   y hace UPSERT por SKU.

Para actualizar precios después, simplemente importa la lista nueva: los
productos existentes se actualizan (conservando su identidad) y los nuevos
se agregan. No hace falta recompilar. Al terminar, la app muestra un
**informe de existencias** con los componentes que quedaron agotados y
están vigentes en un preensamble o personalizado.

### Opción B — Semilla JSON (avanzada)

```bash
python3 scripts/extract_catalog.py "ruta/a/lista.xlsx"
# genera data/catalog_seed.json (ignorado por git)
```

La app la detecta automáticamente al arrancar (busca en el directorio de
datos, en los recursos del paquete y en `data/`).

> [!WARNING]
> **`data/catalog_seed.json` no se publica en el repositorio** porque
> contiene precios de proveedores. Si no existe, la app compila y arranca
> con catálogo vacío.

## 🏭 Proveedores (`src-tauri/src/suppliers.rs`)

Cada formato de lista es un **adaptador** (`SupplierAdapter`): nombre,
detección por firma de encabezados y valores por defecto. La lectura del
Excel (calamine), el mapeo de columnas por nombre (insensible a orden,
acentos y mayúsculas) y la tabla de reglas de clasificación son compartidos;
cada proveedor entra a esa tabla por su propio campo (CVA por su grupo,
arroba por su departamento; ver «Taxonomía del catálogo»).

| Adaptador | Formato |
|---|---|
| `arroba` | Lista actual: departamento, moneda, promoción, almacenes A-CEN/AVE-2/CEDIS/CMAL/GDL y fila de T.C |
| `cva` | `.xls` o `.xlsx`: Clave, **Codigo de Fabricante** (SKU), Marca, Grupo, Precio, Moneda, Promos, **Disp** y **Disp CD**, UPC. El **SKU es lo que va antes de la primera coma**; lo que sigue solo se guarda si es un **código de barras** (un trozo de 12 a 14 dígitos). La **Clave** de CVA queda con la oferta |
| `generico` | Fallback: SKU + descripción + costo; el tipo se infiere de la descripción |
| captura manual | Sin lista: alta a mano desde la app (Catálogo o el picker de ensambles), con existencia propia. Incluye al proveedor **PCH** |

Para agregar un proveedor nuevo: implementa `SupplierAdapter` con su
`detect()` y agrégalo a `adapters()` (específicos antes que genéricos).

### 🌐 Feed XML de CVA

`src-tauri/src/cva_feed.rs` consulta e importa directo del servicio XML de
CVA (`lista_precios.xml`). Configura tu **número de cliente** en
**Ajustes → Feed XML de CVA** y recuerda **dar de alta la IP** del equipo
en el portal de CVA. El **catálogo completo** (`grupo=%`) solo responde de
**19:01 a 08:59** — fuera de ese horario devuelve la lista vacía (la app lo
avisa). Por grupo y por SKU el servicio responde **todo el día**.

- **Importar grupos de ensamble**: los 12 grupos de interés con
  `sucursales=1&promos=1&subgpo=1`. Cada artículo queda en una subcategoría
  de la taxonomía (ver «Taxonomía del catálogo»), elegida por su grupo
  y el texto de su descripción, y hereda el tipo de ensamble de esa
  subcategoría. Lo que no tiene tipo de ensamble (USB, flash, UPS…) se
  importa como tipo «otro» — vendible en venta individual y como **extra**
  de una cotización; no entra a los slots del equipo.
- **Un código, un producto**: si CVA publica el mismo SKU varias veces con
  la misma descripción, se importa una sola vez (la publicación más barata
  que tenga existencia). Si el mismo SKU trae descripciones distintas, cada
  una es un producto y su SKU lleva la clave de CVA entre corchetes
  (`COD-2 [AC-1]`). Los artículos sin código no se importan.
- **Precio efectivo = precio de promoción** cuando existe
  (`PrecioDescuento`); la promo queda registrada (descripción, vencimiento,
  unidades) en `offer_promos` como referencia.
- **Marcas canónicas**: «ASUS (OEM)» se importa como ASUS (se recorta lo
  que va entre paréntesis).
- Los importes **parciales no barren** existencias; el import **completo**
  (`grupo=%`, todas las categorías y marcas, para crear el catálogo entero)
  sí agota los SKU ausentes — disponible por comando, pensado para la
  ventana nocturna.

### 🗂️ Catálogos de atributos (Ajustes)

Marca, Socket, DDR, Factor de forma y Formato de memoria RAM son
**catálogos normalizados** (tablas `brands` y `spec_options`): los
formularios de alta usan listas desplegables, nunca texto libre, para
evitar problemas de normalización. Valores nuevos se agregan desde
**Ajustes → "Catálogos del producto"** (su propio menú, uno por catálogo).
Los imports de listas también registran automáticamente cualquier valor
nuevo que traigan.

## 🗂️ Taxonomía del catálogo

Cada producto tiene una **subcategoría** dentro de una taxonomía fija de
**16 categorías y 123 subcategorías** (`src-tauri/src/domain/taxonomy.rs`):
Componentes de cómputo, Periféricos, Pantallas y proyección, Almacenamiento,
Energía, Redes y telefonía, Impresión y digitalización, Software y servicios,
Servidores, Seguridad y videovigilancia, Accesorios de cómputo, Punto de
venta, Equipo armado, Gaming y mobiliario, Hogar y consumo y Otros.

- **El tipo de ensamble sale de la subcategoría**: 24 subcategorías traen un
  tipo de ensamble (procesador, tarjeta madre, memoria…) y el producto lo
  hereda. Las demás son tipo «otro»: se venden por separado y pueden ir como
  extra de una cotización, pero no entran a los slots del equipo. Todos los
  monitores son tipo monitor, cada uno en su subcategoría; los discos
  externos y los servidores tienen las suyas.
- **Navegación**: el Catálogo filtra por categoría y por subcategoría
  además de por tipo y texto, y cada renglón muestra su subcategoría. El
  selector de cada slot filtra por las subcategorías de su tipo, y el de
  Extras por categoría y subcategoría.

**Cómo se clasifica.** El texto de la descripción decide; el grupo de CVA (o
el departamento de arroba) solo acota a un bloque de reglas, y en CVA el
subgrupo y la solución solo desempatan. Las reglas están en
`src-tauri/src/domain/classification_rules.rs` (322 reglas sobre texto
normalizado: mayúsculas, sin acentos, solo letras y dígitos, un espacio
entre palabras). Dentro de cada bloque gana la primera regla que cumple.

| Origen | Con qué clasifica |
|---|---|
| CVA (feed XML) | Grupo + descripción; subgrupo y solución para desempatar |
| CVA (Excel) | Grupo + descripción |
| arroba | Departamento + descripción |
| Proveedor genérico | Solo la descripción |
| Captura manual y PCH | Solo la descripción, como **sugerencia** |

- **CVA manda**: si un SKU está en arroba y en CVA, la clasificación (tipo,
  subcategoría, especificaciones y departamento) es la de CVA; arroba solo
  clasifica los SKU que le son propios. Título y marca siguen como siempre:
  arroba los actualiza, CVA no.
- **Sin regla, sin clasificar**: lo que no cumple ninguna regla queda en
  «Sin clasificar», que se localiza con el filtro de subcategoría del
  Catálogo y se corrige a mano.
- **Las correcciones manuales se respetan**: el tipo, la subcategoría o una
  especificación editados en el formulario de un SKU de lista se guardan
  aparte (`overrides`) y ninguna importación los pisa. En la captura manual,
  al escribir la
  descripción la app sugiere subcategoría, tipo y especificaciones, y todo
  se puede cambiar antes de guardar.
- **Especificaciones desde el texto**: el socket (dicho de forma explícita
  `LGA1700` o `AM4`, en la forma de CVA `S-1700`, o deducido del chipset de
  la tarjeta madre o de la generación del procesador), si un gabinete
  incluye fuente y de cuántos watts, y el tipo de disco (SSD o HDD) salen de
  la subcategoría y de la descripción.

**Mantenimiento** (Ajustes → Avanzado → Mantenimiento del catálogo). Las dos
herramientas se **simulan** antes de **aplicarse**, y al aplicar la app deja
una copia de respaldo de la base junto a ella
(`presupuestos.respaldo-<fecha>-<hora>.db`):

- **Fusionar SKU duplicados**: los SKU de CVA que se importaron con coma (con
  la versión anterior) se unifican con su producto: sus ofertas, su código
  de barras y los renglones de las cotizaciones pasan al SKU sin coma.
- **Reclasificar catálogo**: vuelve a clasificar los productos de lista con
  la taxonomía. Importa antes la lista completa de CVA: la reclasificación
  sale del grupo que guarda cada importación, y lo que se importó con la
  versión anterior no lo trae.

## 📦 Inventario multi-proveedor

```mermaid
flowchart LR
    XLS["📊 Excel del proveedor"] --> UPSERT
    FEED["🌐 Feed XML CVA"] --> UPSERT["⤓ UPSERT por SKU"]
    PCH["✍️ Captura manual / PCH"] --> UPSERT
    UPSERT --> DB[("SQLite 💾")]
    DB --> ENS["🖥️ Ensamble<br/>Disp + Retail CDMX + CDM Méx"]
    DB --> IND["🛒 Venta individual<br/>cualquier producto, cualquier sucursal"]
```

- El mismo SKU puede existir en varios proveedores con precio y
  existencias distintos (`product_offers`, clave `(sku, supplier)`).
- El catálogo muestra siempre el **menor precio disponible** con su
  procedencia (chip @ o CVA).
- **Inventario desglosado** por proveedor en la vista Catálogo.
- **Stock por flujo** (una sola regla, calculada sobre el desglose por
  almacén):
  - Ensamble: arroba → CEN+AVE-2+CEDIS; CVA → **disponible + CD México +
    Retail CDMX**.
  - Venta individual: arroba → igual; CVA → **la suma de todas las
    sucursales** (incluye disponible y disponible CD).
  - Con el Excel de CVA, que no trae sucursales, la regla da lo mismo que
    siempre: ensamble = Disp; venta = Disp + Disp CD.
- **Venta individual = cualquier producto con existencias** 🛒 (cámaras,
  cables, memorias USB…): la búsqueda incluye los tipo «otro» y tiene
  **filtro por marca** además del texto (SKU, modelo, descripción o marca).
- Los artículos **solo-CD** (CVA) van bloqueados en el picker de ensambles
  con la marca "SOLO CD · no ensamble".

<details>
<summary><b>🔒 Existencias, edición y correcciones protegidas</b></summary>

- **Sin existencia no se ensambla**: el picker bloquea los agotados
  ("SIN EXISTENCIA"), el botón `+` de cantidad no pasa del disponible y un
  renglón que pide más de lo que hay es **error de validación**
  (`out_of_stock`) — el ensamble no se puede confirmar ni vender hasta
  corregirlo. Reducir o quitar siempre se permite.
- **SKU ausente del Excel**: si un SKU que estaba en la lista de arroba o
  CVA ya no viene en la lista nueva, se interpreta como **agotado** — su
  oferta conserva el último precio conocido pero su existencia queda en 0
  (la genérica puede ser parcial y no barre).
- **Edición del catálogo**: botón ✎ por renglón. El maestro (descripción,
  marca, tipo, subcategoría, condición, specs) se edita siempre. Precio y existencia se
  corrigen por oferta: manual/PCH se escriben directo; en ofertas de lista
  (arroba/cva) quedan como **corrección protegida del import** — útil
  cuando el Excel trae datos incompletos (p. ej. CVA). Con varias ofertas
  se elige cuál editar; "↺ usar lista" revierte al valor importado. Solo
  se protege lo que difiere del valor vigente: si se guarda igual a la
  lista, la próxima importación vuelve a mandar.
- **Correcciones protegidas del import**: al editar el tipo, la subcategoría
  o las specs de un SKU de lista (p. ej. marcar que un gabinete sí/no incluye
  fuente), el
  cambio vive en `overrides` y **ningún import lo pisa**. Solo se protegen
  las claves que difieren de la lista (🔒); el botón "usar lista" regresa
  al valor original y desprotege la clave.
- **Informe post-import**: al importar un Excel se listan los componentes
  sin existencia suficiente en ensambles vigentes, marcando los que se
  acaban de agotar y en qué cotizaciones (preensamble/personalizado) se
  usan.
- **Captura PCH sobre un SKU existente**: registra/actualiza únicamente la
  oferta PCH (precio y existencia) sin tocar el maestro — el alta manual
  genérica sobre un SKU existente se rechaza.
- En el picker puedes **ver los precios de los demás proveedores** y
  cambiar de proveedor en cualquier partida sin importar quién sea el más
  barato.
- **Alta desde el picker**: cada lista desplegable tiene el botón
  "＋ Agregar [slot] nuevo" para capturar un producto al instante y
  usarlo de inmediato (útil para proveedores sin Excel como PCH).
- **Advertencia PCH en fabricación**: al marcar "En fabricación" un
  ensamble que contiene productos de PCH aparece un banner con cada uno
  (descripción y SKU) pidiendo verificar existencia manualmente.

</details>

## ⚖️ Reglas de negocio

```mermaid
flowchart LR
    subgraph ensambles ["🖥️ Flujo ensambles"]
        direction LR
        A["Ensamble"] --> B["Ganancias<br/>10/20/30% · objetivo"] --> C["Cotización<br/>DDMMAA-NC"] --> D["Nota de venta<br/>DDMMAAAA-NC · PDF/PNG"]
    end
    subgraph individual ["🛒 Flujo ventas individuales"]
        direction LR
        E["Carrito<br/>cotización individual"] --> C2["Cotización<br/>meses sin intereses"] --> F["Nota de venta<br/>contado o a meses"]
    end
```

> Los meses sin intereses se **apagan** en Ajustes → Cotización dejando la
> casilla «Ofrecer meses sin intereses» sin marca (o destildando todos los
> plazos): entonces la hoja va al **precio base de Ganancias, en un solo
> pago**, sin descuento de contado ni redondeo, y las notas solo ofrecen
> «De contado».

- **Tipo de cambio**: USD→MXP con el T.C **redondeado hacia arriba al
  entero** (18.52 → 19). El T.C de referencia es siempre **el más elevado**
  entre las listas importadas.
- **Costo del ensamble**: precios a MXN, suma (subtotal), IVA 16% —
  subtotal + IVA = total, en vivo.
- **Ganancias**: presets 10/20/30% o % libre por componente. Precio
  objetivo: la diferencia se reparte equitativamente ajustando la ganancia
  y el IVA se recalcula — Subtotal + IVA = Total siempre coincide.
- **Validación de ensamble**: mínimos por slot, compatibilidad de socket
  CPU↔MOBO, DDR RAM↔MOBO y factor de forma gabinete↔MOBO (si faltan datos
  del gabinete se marca advertencia para revisión manual). SODIMM
  excluida de los slots del equipo (sí puede ir como extra). Renglones con
  más cantidad que la existencia disponible: error `out_of_stock` (bloquea
  confirmar y nota de venta).
- **Software en el ensamble**: slot opcional para licencias y add-ons
  (Windows, Office…), con tipo de producto «software» propio; en equipo
  completo la hoja añade la fila fija de Windows 11 Pro «Incluido».
- **Extras en la cotización**: sección «Extras» en Ensamble (paso 1) para
  agregar **cualquier producto del catálogo** — incluidos los tipo «otro» y
  lo que no se puede ensamblar — con cantidad, marca de usado y filtro por
  categoría y subcategoría. Se venden con la existencia de la venta
  individual, usan la mejor
  oferta y entran al costo, a Ganancias, a la hoja (al final de la tabla,
  antes de la fila de Windows) y a la nota de venta, donde su número de
  serie es opcional.
- **Cotizaciones**: número DDMMAA-NC consecutivo por día; tipos
  **preensamble** (plantilla; caduca el día 1 del mes siguiente; si se
  genera el último día del mes, 15 días naturales) y **personalizado**
  (15 días naturales). Tres campos con nombre claro: **Cliente** (a quién
  va; se imprime bajo «Para:»), **Atiende** (quién vende; se imprime bajo
  «Atiende:», prellenado con Ajustes) y **Referencia** (cómo encontrarla
  en la lista; no se imprime). Estados: vigente, en fabricación (no
  caduca), caducada y **archivada**. La lista trae pestañas **Vigentes ·
  Vencidas · Archivadas** con conteo y buscador por folio, cliente o
  referencia sin mayúsculas ni acentos.
- **Vencidas y archivadas**: una vencida ya no se puede confirmar, asignar
  folio ni exportar (el aviso sugiere «genera una nueva desde aquí»); sí
  se puede editar y marcar «En fabricación», que la revive. **Archivar**
  no borra nada: las archivadas salen de la lista principal y de los
  avisos de agotados, se restauran con un clic (conservan folio y
  confirmación) y siguen pudiendo exportarse y editarse; no se pueden
  confirmar, tomar folio, fabricar ni emitir nota. «Archivar todas las
  vencidas» solo toma personalizadas caducadas (las plantillas se renuevan
  con «Actualizar») y pide confirmación. **Eliminar** pide confirmación
  con folio y cliente y no se puede deshacer; las que tienen nota de venta
  emitida no se pueden borrar.
- **Nueva desde aquí** reemplaza a «Duplicar»: copia partidas y marcas de
  usado; nace sin folio ni confirmación ni archivado. Un personalizado
  hereda cliente y atiende; una plantilla nace sin cliente y con la
  referencia «{nombre} (personalizado)». Las cotizaciones viejas no se
  renombran solas: el paso Cotización ofrece «Nombre anterior: «X» ·
  Usarlo como cliente» en las personalizados sin cliente.
- **Hoja de cotización**: muestra UN precio que ya trae cargada la comisión
  del proveedor de pagos para el plazo más largo activo de meses sin
  intereses (`c = comisión mensual × plazo`). A meses se paga en partes
  iguales, sin intereses; de contado se descuenta ese mismo `c` y queda el
  precio base de Ganancias. Para que el descuento regrese exacto al precio
  base, este se carga **dividiendo** entre `1 − c` (con 6%: recargo de
  +6.38% y descuento de 6%). Con el interruptor apagado (sin plazos
  activos) no hay carga ni descuento: la hoja va al precio base en un solo
  pago. Opcionalmente (**Ajustes → Cotización**) el
  precio final con MSI se **redondea a la centena superior** (ej. `$9,056 →
  $9,100`), prorrateado entre los renglones y manteniendo el porcentaje
  exacto del descuento de contado sobre el total redondeado; se puede
  aplicar a **preensambles**, a **personalizados** o a **ambos** (las
  ventas individuales no se redondean); el redondeo solo aplica con meses
  activos. Se configura
  en **Ajustes → Cotización**: interruptor de meses sin intereses,
  comisión mensual (admite 0 %), plazos (3, 6, 9, 12 y 18
  meses; 3 y 6 encendidos de fábrica; sin plazos = apagados), razón
  social, RFC y trato (tú/usted).
  El PDF pagina por bloques con pie y numeración; las hojas cortas se
  compactan para caber en una página. Piezas usadas: marca por partida con
  garantía de 6 meses.
- **Módulos de la descripción y promociones**: los bloques que la hoja
  imprime después de los precios son editables en **Ajustes → Cotización →
  Módulos de la descripción**. Hay cinco fijos (**Qué incluye, Cómo pagar,
  Tiempo de entrega, Vigencia, Garantía**) —se pueden apagar y editar,
  pero no quitar— y hasta 10 módulos propios con título, alcance (todas /
  solo equipos / solo productos), formato (viñetas o párrafos) y textos
  por variante y trato. Marcas dentro de los textos: `{garantia}` y
  `{garantia_corta}` toman el plazo de la **promoción vigente de 2 años de
  garantía en equipos armados** (encendida de fábrica; apagada dicen
  «1 año (365 días naturales)» y «1 año»; los productos sueltos siempre
  dicen 365 días), `{solo-msi}` al inicio de línea solo sale con meses sin
  intereses activos, y `{tabla}` marca dónde va la tabla de pagos (solo en
  «Cómo pagar»). Con los cinco módulos de fábrica y la promoción
  encendida, la hoja es idéntica a la de siempre.
- **Notas de venta**: número propio DDMMAAAA-NC, ligadas a su cotización
  con precios coincidentes; un renglón por unidad con su número de serie;
  exportación a PDF y PNG con tipografía única monospace. El **importe se
  elige al emitir**: de contado (el total de contado de la hoja: el precio
  base de Ganancias, o el total redondeado menos el descuento cuando el
  redondeo a la centena aplica al tipo de esa cotización) o a meses (el
  cargado en la hoja, con la comisión de los meses sin intereses).
- **Flujo de ventas individuales** 🛒: Carrito → Cotización → Nota de venta.
  El carrito vive en una **cotización individual guardada** (cliente + folio
  DDMMAA-N del mismo contador que los ensambles, para que no se repita entre
  flujos); su hoja es la de **productos**: sin bloques de armado, garantía
  de 365 días y «Atiende» propio (con valor por defecto configurable en
  Ajustes). Al emitir la nota queda ligada a la cotización, que a partir de
  ahí no se puede borrar.
- **Títulos con IA** (opcional): guarda tu clave API de Z.ai en Ajustes y
  normaliza los títulos del catálogo en lotes de 100. Los ya normalizados
  quedan excluidos de las corridas siguientes.
- **Actualizar cotización** 🔄: botón en toda cotización (preensamble y
  personalizado). El asistente muestra el conteo por proveedor y luego:
  **CVA** se consulta por **feed XML SKU por SKU** para actualizar precios y
  existencias (disponible + CD México + Retail CDMX para ensamble, todas las
  sucursales para venta; si no hay componentes CVA se omite sin error); **arroba** pide
  **cargar el XLSX solo si la lista del día no está cargada** (la última
  carga completa se registra con su hora; si ya es de hoy, se usa esa lista
  y el asistente lo avisa; puedes cancelar el archivo y continuar);
  **PCH/captura manual** exige aprobar que verificaste su existencia a mano.
  Si el preensamble está **caducado**, además lo renueva (nueva vigencia; hay
  que re-confirmarlo); un **personalizado caducado** actualiza precios pero
  no se renueva ni se puede vender. La cotización conserva su estado de
  confirmación. Al final muestra el resultado por SKU (precio efectivo con
  promo, existencias) y qué ensambles vigentes quedaron afectados.

## 🗂️ Estructura

```
src-tauri/src/
├── db.rs           SQLite (v14): maestro + ofertas + existencias 3FN/BCNF,
│                   overrides manuales y promos protegidos del import,
│                   datos de la hoja (cliente y marca de usado por partida),
│                   cotizaciones individuales con su carrito,
│                   claves foráneas de partidas, folio único e índices,
│                   subcategoría del producto y clave del proveedor
├── cva_feed.rs     Consultas e importación al feed XML de CVA
├── domain/         Dominio puro: componente, dinero, ensamble, costo,
│                   ganancias, carrito, notas de venta, precio de la
│                   cotización (comisión cargada y meses sin intereses),
│                   cotizaciones individuales, taxonomía del catálogo
│                   (taxonomy.rs) y clasificador por reglas de texto
│                   (classification.rs y classification_rules.rs, generado)
├── suppliers.rs    Importación de Excel por proveedor (calamine)
├── catalog/        Catálogo en memoria (mejor oferta por SKU)
├── store.rs        Estado de la app y persistencia
├── commands.rs     Comandos Tauri (frontera hacia la GUI)
├── ai.rs           Normalización de títulos con Z.ai
└── lib.rs          Composición

src/                GUI (TypeScript + Vite, sin framework)
docs/esquema.mmd    Diagrama de la base (Mermaid)
docs/propuestas/    Maqueta de la hoja de cotización (HTML autocontenido)
scripts/            extract_catalog.py (semilla JSON opcional)
```

## ⚡ Rendimiento

La app está pensada para responder al instante aunque el catálogo tenga
miles de SKUs:

- **Lista de productos ligera.** `list_components` manda renglones ligeros
  (`ComponentRow`): sin código de barras, departamento, existencias por
  almacén ni campos de corrección; las especificaciones viajan solo con
  valor y el desglose de ofertas solo cuando hay más de una. Con la base
  del usuario la lista pesa una fracción de los ≈16 MB del DTO completo.
  El detalle completo (`get_component`) se pide solo al abrir el
  formulario de producto.
- **Guardar un producto recarga solo ese renglón**
  (`get_component_row`); los importes, el cambio de T.C., los lotes de IA
  y el mantenimiento siguen recargando el catálogo entero.
- **Descargas sin candado.** El feed de CVA y el lote de IA siguen el
  patrón *preparar → descargar → aplicar*: mientras baja la información,
  la app sigue usable y puedes cambiar de apartado. La IA tiene un tope
  de **90 s por llamada** para no colgar la app.
- **Un clic, dos viajes.** Cada cambio en una cotización responde con
  `assembly_tick`: cotización + validación + costo + lista en una sola
  llamada, y las respuestas se ordenan por secuencia (gana la última que
  se pidió).
- **Catálogo paginado.** La tabla muestra 50 renglones por página con
  pausa de 150 ms al teclear; la búsqueda y los filtros siguen aplicando
  sobre todo el catálogo.
- **Panel «Rendimiento»** en **Ajustes → Rendimiento**: últimas
  operaciones de la app y de la interfaz con su duración (se reinicia al
  cerrar). Si algo se siente lento, copia la tabla y mándala.

## 🧪 Tests

```bash
cd src-tauri
cargo test
```

Los fixtures de prueba (`tests/fixtures/`) contienen **datos sintéticos**;
las listas reales de proveedores no se publican en el repositorio.

## 💾 Persistencia

SQLite en modo WAL: `presupuestos.db` en el directorio de datos de la app
(macOS: `~/Library/Application Support/com.harunoyukki.generador-presupuestos/`).
Migraciones automáticas con control de versión (`PRAGMA user_version`,
esquema actual: **v15** — la v13 trajo claves foráneas de partidas con
borrado en cascada, folio de cotización único e índices secundarios; la
v14 agrega la subcategoría de catálogo del producto y la clave propia del
proveedor en la oferta; la v15 agrega quién atiende en los ensambles y la
fecha de archivado de ensambles y cotizaciones individuales). El diagrama
completo está en [docs/esquema.mmd](docs/esquema.mmd). Antes de abrir por
primera vez una versión que migra la base (como la v15), copia
`presupuestos.db` a un lugar seguro.

## 📄 Licencia

[GPL-3.0-or-later](LICENSE) — © 2026 HaruNoYukki.

Este programa es software libre: puedes usarlo, estudiarlo, modificarlo y
redistribuirlo bajo los términos de la **GNU General Public License v3**
(o, a tu elección, cualquier versión posterior). Si distribuyes una versión
modificada, debe publicarse bajo la misma licencia. Sin garantía: el
programa se distribuye "tal cual" (secciones 15–16 de la licencia).
