<div align="center">

<img src="src/assets/nykniu-logo.png" alt="Generador de Presupuestos" width="110">

# ⚙️ Generador de Presupuestos

**Cotiza, arma y vende equipos de cómputo — con inventario multi-proveedor en tiempo real.**

![Rust](https://img.shields.io/badge/Rust-estable-DEA584?logo=rust&logoColor=3b4252)
![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri&logoColor=3b4252)
![TypeScript](https://img.shields.io/badge/TypeScript-3178C6?logo=typescript&logoColor=white)
![SQLite](https://img.shields.io/badge/SQLite-WAL%20·%203FN-003B57?logo=sqlite&logoColor=white)
![Tests](https://img.shields.io/badge/tests-126%20%E2%9C%94-3FB950)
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
acentos y mayúsculas) y la clasificación de tipos son compartidos.

| Adaptador | Formato |
|---|---|
| `arroba` | Lista actual: departamento, moneda, promoción, almacenes A-CEN/AVE-2/CEDIS/CMAL/GDL y fila de T.C |
| `cva` | `.xls` o `.xlsx`: Clave, **Codigo de Fabricante** (SKU), Marca, Grupo, Precio, Moneda, Promos, **Disp** y **Disp CD**, UPC |
| `generico` | Fallback: SKU + descripción + costo; el tipo se infiere de la descripción |
| captura manual | Sin lista: alta a mano desde la app (Catálogo o el picker de ensambles), con existencia propia. Incluye al proveedor **PCH** |

Para agregar un proveedor nuevo: implementa `SupplierAdapter` con su
`detect()` y agrégalo a `adapters()` (específicos antes que genéricos).

### 🌐 Feed XML de CVA

`src-tauri/src/cva_feed.rs` consulta e importa directo del servicio XML de
CVA (`lista_precios.xml`). Configura tu **número de cliente** en
**Ajustes → Feed XML de CVA** y recuerda **dar de alta la IP** del equipo
en el portal de CVA. El servicio solo responde de **19:01 a 08:59** — fuera
de ese horario devuelve la lista vacía (la app lo avisa).

- **Importar grupos de ensamble**: los 11 grupos de interés con
  `sucursales=1&promos=1&subgpo=1`. Dentro de memorias y energía, lo que no
  es de ensamble (USB, flash, UPS…) se importa como tipo «otro» — vendible
  en venta individual y como **extra** de una cotización; no entra a los
  slots del equipo.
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

## 📦 Inventario multi-proveedor

```mermaid
flowchart LR
    XLS["📊 Excel del proveedor"] --> UPSERT
    FEED["🌐 Feed XML CVA"] --> UPSERT["⤓ UPSERT por SKU"]
    PCH["✍️ Captura manual / PCH"] --> UPSERT
    UPSERT --> DB[("SQLite 💾")]
    DB --> ENS["🖥️ Ensamble<br/>Retail CDMX + CDM Méx"]
    DB --> IND["🛒 Venta individual<br/>cualquier producto, cualquier sucursal"]
```

- El mismo SKU puede existir en varios proveedores con precio y
  existencias distintos (`product_offers`, clave `(sku, supplier)`).
- El catálogo muestra siempre el **menor precio disponible** con su
  procedencia (chip @ o CVA).
- **Inventario desglosado** por proveedor en la vista Catálogo.
- **Stock por flujo**:
  - Ensamble: arroba → CEN+AVE-2+CEDIS; CVA → **Disp** (feed XML: Retail
    CDMX + CDM México).
  - Venta individual: arroba → igual; CVA → **Disp + Disp CD** (feed XML:
    **cualquier sucursal**).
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
  marca, tipo, condición, specs) se edita siempre. Precio y existencia se
  corrigen por oferta: manual/PCH se escriben directo; en ofertas de lista
  (arroba/cva) quedan como **corrección protegida del import** — útil
  cuando el Excel trae datos incompletos (p. ej. CVA). Con varias ofertas
  se elige cuál editar; "↺ usar lista" revierte al valor importado. Solo
  se protege lo que difiere del valor vigente: si se guarda igual a la
  lista, la próxima importación vuelve a mandar.
- **Correcciones protegidas del import**: al editar el tipo o las specs de
  un SKU de lista (p. ej. marcar que un gabinete sí/no incluye fuente), el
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
  tipo. Se venden con la existencia de la venta individual, usan la mejor
  oferta y entran al costo, a Ganancias, a la hoja (al final de la tabla,
  antes de la fila de Windows) y a la nota de venta, donde su número de
  serie es opcional.
- **Cotizaciones**: número DDMMAA-NC consecutivo por día; tipos
  **preensamble** (caduca el día 1 del mes siguiente; si se genera el
  último día del mes, 15 días naturales) y **personalizado** (15 días
  naturales). Estados: vigente, en fabricación (no caduca) y caducada (no
  genera nota de venta).
- **Hoja de cotización**: muestra UN precio que ya trae cargada la comisión
  del proveedor de pagos para el plazo más largo activo de meses sin
  intereses (`c = comisión mensual × plazo`). A meses se paga en partes
  iguales, sin intereses; de contado se descuenta ese mismo `c` y queda el
  precio base de Ganancias. Para que el descuento regrese exacto al precio
  base, este se carga **dividiendo** entre `1 − c` (con 6%: recargo de
  +6.38% y descuento de 6%). Opcionalmente (**Ajustes → Cotización**) el
  precio final con MSI se **redondea a la centena superior** (ej. `$9,056 →
  $9,100`), prorrateado entre los renglones y manteniendo el porcentaje
  exacto del descuento de contado sobre el total redondeado; se puede
  aplicar a **preensambles**, a **personalizados** o a **ambos** (las
  ventas individuales no se redondean). Se configura
  en **Ajustes → Cotización**: comisión mensual, plazos (3, 6, 9, 12 y 18
  meses; 3 y 6 encendidos de fábrica), razón social, RFC y trato (tú/usted).
  El PDF pagina por bloques con pie y numeración; las hojas cortas se
  compactan para caber en una página. Piezas usadas: marca por partida con
  garantía de 6 meses.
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
  existencias (Retail CDMX + CDM México para ensamble, todas las sucursales
  para venta; si no hay componentes CVA se omite sin error); **arroba** pide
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
│                   cotización (comisión cargada y meses sin intereses)
│                   y cotizaciones individuales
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
esquema actual: **v14** — claves foráneas de partidas con borrado en
cascada, folio de cotización único e índices secundarios; la v14 agrega la
subcategoría de catálogo del producto y la clave propia del proveedor en la
oferta). El diagrama
completo está en [docs/esquema.mmd](docs/esquema.mmd).

## 📄 Licencia

[GPL-3.0-or-later](LICENSE) — © 2026 HaruNoYukki.

Este programa es software libre: puedes usarlo, estudiarlo, modificarlo y
redistribuirlo bajo los términos de la **GNU General Public License v3**
(o, a tu elección, cualquier versión posterior). Si distribuyes una versión
modificada, debe publicarse bajo la misma licencia. Sin garantía: el
programa se distribuye "tal cual" (secciones 15–16 de la licencia).
