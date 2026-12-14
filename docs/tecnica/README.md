# Documentación técnica — Generador de Presupuestos

Documentación técnica de la aplicación obtenida por ingeniería inversa del
código, tal como está en el commit `db55f5c` (esquema SQLite v15). Vive en un
solo proyecto [StrictDoc 0.17.1](https://github.com/strictdoc-project/strictdoc):
cada documento es un `.sdoc`, los diagramas son Mermaid dentro del texto y
todo se exporta a HTML desde aquí.

## Documentos

En el orden de la portada. Las carpetas y los archivos van numerados: ese es
el orden en que StrictDoc los lista.

| # | Documento | Archivo | UID |
|---|---|---|---|
| A1 | Glosario | `01-requisitos/00-glosario.sdoc` | `DOC-GLO` |
| A2 | Reglas de negocio y ciclo de vida de la cotización | `01-requisitos/01-reglas-de-negocio-y-ciclo-de-vida.sdoc` | `DOC-RN` |
| 1 | Especificación de requisitos | `01-requisitos/02-especificacion-de-requisitos.sdoc` | `DOC-SRS` |
| 2 | Casos de uso | `01-requisitos/03-casos-de-uso.sdoc` | `DOC-CU` |
| 4 | Requisitos no funcionales | `01-requisitos/04-requisitos-no-funcionales.sdoc` | `DOC-RNF` |
| 5 | SAD: documento de arquitectura | `02-arquitectura/01-SAD.sdoc` | `DOC-SAD` |
| 6 | ADR: decisiones de arquitectura | `02-arquitectura/02-ADR.sdoc` | `DOC-ADR` |
| 7 | SSD: diseño detallado | `02-arquitectura/03-SSD.sdoc` | `DOC-SSD` |
| A6 | Deuda técnica, riesgos y pendientes | `02-arquitectura/04-deuda-tecnica-y-riesgos.sdoc` | `DOC-HAL` |
| 8 | Modelo y diccionario de datos (+ migraciones) | `03-datos/01-modelo-y-diccionario-de-datos.sdoc` | `DOC-DAT` |
| 9 | Especificación de APIs (+ formatos de intercambio) | `03-datos/02-especificacion-de-apis.sdoc` | `DOC-API` |
| A4 | Catálogo de errores y mensajes | `03-datos/03-catalogo-de-errores-y-mensajes.sdoc` | `DOC-ERR` |
| 10 | Diseño UX/UI | `04-experiencia/01-diseno-ux-ui.sdoc` | `DOC-UX` |
| 11 | Infraestructura | `05-operacion/01-infraestructura.sdoc` | `DOC-INF` |
| 15 | Guía de instalación y despliegue | `05-operacion/02-instalacion-y-despliegue.sdoc` | `DOC-INST` |
| 16 | Observabilidad | `05-operacion/03-observabilidad.sdoc` | `DOC-OBS` |
| A7 | Seguridad y privacidad | `05-operacion/04-seguridad-y-privacidad.sdoc` | `DOC-SEC` |
| A8 | Guía de contribución y convenciones | `05-operacion/05-guia-de-contribucion.sdoc` | `DOC-CON` |
| 12 | Plan de pruebas | `06-pruebas/01-plan-de-pruebas.sdoc` | `DOC-PLAN` |
| 13 | Casos de prueba y matriz de cobertura | `06-pruebas/02-casos-de-prueba-y-cobertura.sdoc` | `DOC-TP` |
| 14 | Plan de pruebas no funcionales | `06-pruebas/03-plan-de-pruebas-no-funcionales.sdoc` | `DOC-TN` |
| 3 | Matriz de trazabilidad | `anexos/trazabilidad.md` y la pantalla `traceability_matrix.html` | — |

Los dieciséis documentos numerados son los pedidos; los marcados con «A» son
adiciones.

Además de los documentos:

| Qué | Dónde |
|---|---|
| Inventario mecánico del código (comandos, pruebas, tablas, ajustes…) | `anexos/inventario.md` |
| Matriz de trazabilidad en Markdown | `anexos/trazabilidad.md` |
| Gramática única de todos los documentos | `_gramatica.sgra` |
| Configuración de StrictDoc (Python) | `strictdoc_config.py` |

## Cómo exportar y servir

Desde la raíz del repositorio:

```bash
npm run docs:build    # exporta HTML + JSON, regenera los anexos y corre el verificador
npm run docs:serve    # sirve la documentación en http://127.0.0.1:5111 y la actualiza al editar
```

`npm run docs:build` termina con `OK (n comprobaciones)` o con la lista de
errores y código de salida 1. El export queda en `output/` (no se versiona: se
reconstruye con ese comando) y se abre en `output/html/index.html`.

Requiere StrictDoc 0.17.1 y Python 3. Opcional, el PDF de toda la
documentación (descarga chromedriver la primera vez):

```bash
strictdoc export docs/tecnica --config docs/tecnica/strictdoc_config.py --output-dir docs/tecnica/output --formats html2pdf
```

## Convenciones

### Identificadores

Tres dígitos en todos y un UID no se reutiliza ni se renumera:

| Prefijo | Qué identifica | Etiqueta del documento |
|---|---|---|
| `RN-nnn` | Regla de negocio | `REGLA` |
| `RF-nnn` · `RNF-nnn` | Requisito funcional · no funcional | `REQUISITO` · `RNF` |
| `CU-nnn` | Caso de uso | `CASO_DE_USO` |
| `DIS-nnn` | Componente de software | `COMPONENTE` |
| `UX-nnn` | Pantalla | `PANTALLA` |
| `API-nnn` · `DAT-nnn` · `CFG-nnn` · `EXT-nnn` · `ARC-nnn` · `ERR-nnn` | Comando · tabla · llave de ajustes · servicio externo · archivo de intercambio · error o mensaje | `CONTRATO` (por su `TIPO`) |
| `TP-nnn` · `TN-nnn` | Caso de prueba funcional · no funcional | `PRUEBA` |
| `HAL-nnn` | Hallazgo | `HALLAZGO` |
| `ADR-nnn` | Decisión de arquitectura | `ADR` |
| `DOC-XXX` | Documento | cabecera `[DOCUMENT]` |

Cada documento lleva un `MID` propio: StrictDoc rechaza dos documentos con el
mismo `MID`.

### Relaciones: por capas, sin ciclos

Una relación siempre va de hijo a padre y ninguna capa apunta hacia arriba:

```
capa 0   REGLA (RN)            ADR
capa 1   REQUISITO (RF)        RNF
capa 2   CASO_DE_USO (CU)      COMPONENTE (DIS)        PANTALLA (UX)
capa 3   CONTRATO (API, DAT, CFG, EXT, ARC, ERR)
hojas    PRUEBA (TP, TN)       HALLAZGO (HAL)
```

| Rol | De → a |
|---|---|
| `obedece` | `RF` o `RNF` → `RN` |
| `deriva` | `RF` → `RF`; `RNF` → `RF` o `RNF` |
| `depende_de` | `RF` → `RF`, solo de un número mayor a uno menor |
| `realiza` | `CU` → `RF` o `RNF`; `UX` → `CU`, `RF` o `RNF` |
| `implementa` | `DIS` → `RF` o `RNF` |
| `sirve_a` | `CONTRATO` → `DIS` |
| `verifica` | `PRUEBA` → `RF`, `RNF`, `RN` o `CONTRATO` |
| `afecta_a` | `ADR` o `HALLAZGO` → lo que condiciona o perjudica |

Nada apunta a `PRUEBA` ni a `HALLAZGO`: son las hojas del grafo. Un ciclo
tumba la exportación con `maximum recursion depth exceeded`; por eso el
verificador lo revisa antes de que StrictDoc lo encuentre.

### Trazabilidad al código: el campo `FUENTE`

Una referencia por línea, con rutas desde la raíz del repositorio y sin `./`.
El verificador comprueba cada una:

| Forma | Ejemplo |
|---|---|
| Archivo | `src/views/hoja.ts` |
| Línea o rango | `src-tauri/src/store.rs:1554`, `README.md:277-416` |
| Símbolo | `src-tauri/src/suppliers.rs#import_xlsx` |
| Commit | `commit:db55f5c` |

Lo que no se puede comprobar no se escribe: se marca «No verificado» y se
registra como hallazgo. La evidencia de un ADR (`EVIDENCIA`) usa el mismo
formato.

### Diagramas

Solo los cinco tipos estables de Mermaid: `flowchart`, `sequenceDiagram`,
`stateDiagram-v2`, `erDiagram` y `classDiagram`. Cada diagrama lleva número y
pie («Figura N. …») y el texto lo menciona antes. Más de 25 nodos: se parte.

### Texto

El texto de los `.sdoc` es HTML, no Markdown: `<p>`, `<ul>`, `<ol>`, `<table>`,
`<code>`. Un bloque cercado con tildes invertidas se imprime literal. Las
referencias cruzadas van en `[LINK: UID]`.

### Anexos

Los archivos de `anexos/` son generados por los scripts de `scripts/docs/`: no
se editan. Sí se versionan, porque son lo que se lee en GitHub sin instalar
nada.

### Términos

Se hablan como la interfaz: «cotización» (no «presupuesto») para lo que ve el
usuario, «ensamble» solo para el tipo `Assembly` y el paso 1, «partida»,
«hoja», «nota de venta». El glosario los fija.
