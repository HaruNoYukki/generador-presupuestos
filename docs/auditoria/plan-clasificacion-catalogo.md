# Plan de corrección — Clasificación del catálogo: piezas de equipo marcadas como «otro»

> **REEMPLAZADO el 9 de diciembre de 2026. No ejecutar este plan.** Su sucesor es `plan-catalogo-unificado.md`, con sus requerimientos en `req-catalogo-unificado.md`. Nació del análisis del feed XML completo de CVA (8,526 artículos) y cubre todo lo de aquí y más: taxonomía de 16 categorías y 123 subcategorías en lugar de arreglos al clasificador por departamento, SKU con coma y códigos repetidos, existencia unificada de CVA, precedencia entre listas y la corrección de los argumentos de comando en camelCase (la causa real de que el arreglo del 4 de diciembre «no se viera» en escritorio).
>
> Lo que de aquí sigue vigente y ya está dentro del plan nuevo: la tarjeta `PRIME B760M-A AX6 II` y las muestras de su sección 2.3 como referencia de casos.

> **Documento de ejecución para un agente de IA.** Cada tarea dice qué tocar, qué pruebas agregar y cuándo pasar a la siguiente. Se ejecuta en orden. Al cerrar cada tarea: `cargo test` + `npm run build` en verde, commit y push.
>
> **Línea base:** commit `f52e3d6` (rama `main`) · esquema SQLite v13 (**sin migración**) · 126 pruebas en `cargo test` (confirmarlo en la primera corrida). Las ubicaciones `archivo:línea` están tomadas en ese commit.
> **Origen (4 de diciembre de 2026):** el usuario no pudo dar de alta a mano la tarjeta madre `PRIME B760M-A AX6 II` porque el SKU ya existía y había quedado tipo «otro». Al revisar su base (solo lectura, 9,487 productos) aparecieron cuatro defectos del clasificador:
> 1. La regla de palabras «no ensamblables» del feed de CVA se aplica a todos los grupos: un «USB» en la descripción convierte la pieza en «otro» (46 tarjetas madre, 31 monitores, 137 mouse…).
> 2. El clasificador por departamento no reconoce varios nombres que trae la lista Excel de CVA (`MOUSE`, `TECLADOS`, `GABINETES`, `VENTILADORES`…).
> 3. En `COMPONENTES`, «FUENTE DE PODER» se revisa antes que «GABINETE»: un gabinete que dice «SIN FUENTE DE PODER» sale como **fuente de poder**, y los gabinetes que sí traen fuente quedan marcados «sin fuente».
> 4. Nada vuelve a clasificar lo ya guardado.
>
> **Ya resuelto antes de este plan:** el Catálogo localiza y deja editar los productos tipo «otro» (`f52e3d6`), para corregir casos sueltos a mano.
> **Compatibilidad:** independiente de `docs/auditoria/plan-fase-1-cva-y-ux.md`. Ese plan toca `fetch_items` y el asistente «Actualizar»; este toca `to_parsed_product` y la clasificación. Si ya se ejecutó, la línea base se mueve.

---

## 0. Reglas de operación

1. **Grafo primero.** Ubicar cada módulo con `graphify query "..."` sobre `graphify-out/graph.json`. `grep` solo para verificaciones puntuales.
2. **Compilar una vez por tarea, al final.** `cd src-tauri && cargo test` y `npm run build`. Con rojo no se avanza.
3. **Un commit por tarea** y push inmediato. Mensajes estilo senior: `fix:` / `feat:` / `docs:` más una frase corta en minúsculas.
4. **Sin cambios de comportamiento no pedidos.** No renombrar comandos ni campos existentes. No tocar `styles.css` (la tarjeta nueva reutiliza `card-fold`, `group-details` y los botones de siempre).
5. **Prueba obligatoria por regla nueva**, con las descripciones reales de la sección 2.3.
6. **No tocar la base del usuario.** No abrir ni modificar `presupuestos.db`. Las pruebas usan semillas sintéticas inline y no hacen peticiones de red. Nada de datos de proveedores en los fixtures.
7. **Las reglas de negocio ya están decididas** (sección 2). Detenerse y preguntar solo si algo de ahí no se puede cumplir.
8. **Smoke de escritorio lo hace el usuario** al final (sección 4).

```bash
cd src-tauri && cargo test      # 126 passed en f52e3d6; debe seguir en 0 failed
cd .. && npm run build          # tsc + vite build
git rev-parse --short HEAD
```

**Trampas conocidas del proyecto:**
- `ComponentKind` **no** implementa `Ord`: para ordenar por tipo se usa `format!("{:?}", kind)`.
- tsc marca como error los imports que queden sin uso.
- Los argumentos de comandos Tauri van en camelCase desde JS; el comando nuevo toma `dryRun`.
- `el()` exige objeto de atributos (`{}`), no `null`; acepta hijos `null`.
- Recortar texto por bytes puede partir un acento: usar `chars()`.
- Las pruebas de `store.rs` recargan con `AppState::load(Some(SEED), dir.clone())` (la semilla solo aplica si la base está vacía).

---

## 1. Resumen de tareas

| # | Tarea | Tipo | Riesgo | Archivos principales | Pruebas |
|---|---|---|---|---|---|
| 1 | Feed de CVA: las palabras «no ensamblables» solo deciden en memorias, energía y discos; tapetes | Bug | Bajo | `src-tauri/src/cva_feed.rs`, `src-tauri/src/suppliers.rs` | 127 |
| 2 | Clasificador: departamentos equivalentes, gabinete antes que fuente, fuente incluida | Bug | Bajo | `src-tauri/src/suppliers.rs` | 129 |
| 3 | Reclasificar lo ya guardado (revisar y aplicar) | Feature | Medio | `suppliers.rs`, `db.rs`, `store.rs`, `commands.rs`, `lib.rs` | 131 |
| 4 | Ajustes: «Revisar tipos del catálogo» (contrato, vista y mock) | Feature | Bajo | `src/types.ts`, `src/api.ts`, `src/views/settings.ts`, `src/mock.ts` | 131 |
| 5 | Cierre: documentación y grafo | Docs | — | `README.md`, `src/views/settings.ts` | 131 |

**Orden:** 1 → 2 → 3 → 4 → 5. La 2 va antes que la 3 porque la reclasificación usa el clasificador corregido.

---

## 2. Decisiones ya tomadas (no re-abrir)

### 2.1 Reglas

| # | Decisión | Valor |
|---|---|---|
| A | Palabras «no ensamblables» en el feed | Solo rebajan a «otro» dentro de **memorias** (memorias USB, flash), **energía** (UPS, reguladores, extensiones) y **discos duros** (discos externos por USB). En los demás grupos manda el grupo: una tarjeta madre, un monitor, un mouse, un teclado, un gabinete o una licencia con «USB» en la descripción sigue siendo tarjeta madre, monitor, mouse, teclado, gabinete o software. |
| B | Tapetes | Un tapete («MOUSEPAD», «MOUSE PAD», «TAPETE») se anuncia como mouse y no lo es: es «otro», tanto al importar como al reclasificar. **Excepción:** si aparte del tapete la descripción nombra un mouse o un teclado, es un mouse con tapete o un kit, y no cuenta como tapete. |
| C | Departamentos equivalentes | La lista Excel de CVA trae departamentos que el clasificador no conocía. Se agregan: `MOUSE`, `TECLADOS` y `TECLADO Y MOUSE` se clasifican como `PERIFERICOS`; `GABINETES` tiene su propia rama (decisión D) y `VENTILADORES` la suya: ahí solo es enfriador de procesador lo que se nombra «ENFRIAMIENTO DE AIRE» o «DISIPADOR DE AIRE» (por aire) o «ENFRIAMIENTO LIQUIDO» / «ENFRIAMIENTO LIQUIDA» (líquido); los ventiladores de gabinete, los kits de ventiladores y los kits para servidor se quedan en «otro». El departamento se compara sin espacios sobrantes y en mayúsculas. `ENERGIA`, `MEMORIAS`, `DISCOS DUROS` y `ALMACENAMIENTO` **no** se agregan: en la base del usuario lo que ahí sigue en «otro» son fuentes para switches y cámaras, RAM y discos de servidor o NAS. |
| D | Gabinete de PC | Lo nombra («GABINETE», la errata «GABIENTE» o «CASE»), trae una señal de PC (`TOWER`, `TORRE`, `ATX`, `ITX`) y no trae señal de rack (`RACK`, un tamaño tipo `38U`, `GABINETE 19`, `MURAL`, `UPS`/`NOBREAK`, `BATERIA`). Reglas de uso: **al importar**, el departamento `GABINETES` exige las tres cosas; `COMPONENTES` (arroba, que describe sus gabinetes sin decir «torre») solo exige nombrarlo y sin señal de rack; **al reclasificar**, subir de «otro» exige las tres cosas en ambos departamentos. Racks de pared, muros de baterías y carcasas para discos quedan en «otro». |
| E | Gabinete antes que fuente | En `COMPONENTES`, si la descripción nombra un gabinete es gabinete, aunque diga «FUENTE DE PODER». Ninguna fuente de la base del usuario nombra gabinete; sí hay un gabinete tipado como fuente por el orden viejo. |
| F | Fuente incluida en el gabinete | Se lee del texto. Si la descripción no menciona «FUENTE», o dice «SIN FUENTE», «NO INCLUYE FUENTE», «SIN INCLUIR FUENTE» o «NO INCLUIDA»: **sin fuente**. Si no, incluye fuente cuando dice «CON FUENTE», «INCLUYE FUENTE» o «INCLUIDA», o cuando trae watts en los 45 caracteres que siguen a la primera «FUENTE» («FUENTE 500W», «FUENTE DE PODER 600 W», «FUENTE SFX 500 W»); esos watts se guardan. Es una heurística a favor de «sin fuente»: los casos dudosos obligan a cotizar la fuente aparte y se corrigen a mano desde el Catálogo. |
| G | Qué cambia la reclasificación | Vuelve a clasificar los productos que vienen de lista. Solo acepta estos cambios: **(1)** de «otro» a una pieza de equipo: tarjeta madre, monitor, tarjeta de video, mouse, teclado, kit de teclado y mouse, software, gabinete, enfriador por aire y enfriador líquido (los enfriadores solo salen de `VENTILADORES`); **(2)** el tapete que hoy figura como mouse pasa a «otro»; **(3)** un producto tipado como fuente de poder pasa a gabinete si su descripción nombra un gabinete de PC; **(4)** un gabinete ya tipado como gabinete actualiza su fuente incluida si el texto dice otra cosa. Todo lo demás se deja tal cual: nunca baja otros productos, nunca cambia entre dos tipos de equipo, y nunca promueve a fuente de poder, RAM, disco, procesador ni tarjeta de expansión. |
| H | Qué no toca la reclasificación | Las capturas manuales y PCH puras (el tipo lo eligió el usuario) y todo producto con el tipo corregido a mano (`overrides.kind`). Las correcciones manuales de specs (`overrides.specs`) se conservan encima: solo se reescriben las specs de lista. No renombra departamentos ni toca títulos. |
| I | Cómo se dispara | Desde Ajustes → Listas de precios, en una tarjeta plegada. Primero **revisa** (no escribe nada) y muestra la lista de cambios; el usuario aplica con un botón. Se puede repetir: la segunda vez no encuentra nada. |

### 2.2 Lo que ya estaba bien y no debe moverse

- `MEMORIA RAM`, `PROCESADORES`, `TARJETA DE VIDEO`, `MONITORES`, `SSD INTERNO`, `DISCO DURO`, `ENFRIAMIENTO`, `REDES`, `ACCESORIOS` y `SOFTWARE` siguen igual.
- La prueba `nykniu_adapter_parses_format_and_specs` espera que el gabinete `EV-1015` («… CON FUENTE 700W …») siga dando gabinete con `includes_psu = Some(true)` y `psu_watts = Some(700)`.
- Ningún gabinete ya tipado de la base del usuario (105) choca con una señal de rack o UPS, así que las reglas nuevas no regresan lo que ya está bien.

### 2.3 Muestras reales (tomadas de la base del usuario el 4 de diciembre; úsalas en las pruebas)

**Lo que debe subir a pieza de equipo (hoy «otro»):**

| Departamento de hoy | Descripción | Tipo que debe tener |
|---|---|---|
| `MOTHER BOARD` | `MB ASUS B760 INTEL S-1700 14A GEN /4X DDR5 5600 /HDMI /DP /3X M.2 /2X USB 3.2 /WIFI 6/BLUETOOTH /MICRO ATX /GAMA MEDIA` | Tarjeta madre |
| `MONITORES` | `MONITOR LED DELL P2424HT 23.8 PULGADAS TOUCH 1920 X 1080 DP, HDMI, USB, USB-C, RJ45` | Monitor |
| `TARJETA DE VIDEO` | Cualquiera de ese departamento (son 5, todos con «USB») | Tarjeta de video |
| `MOUSE` | `MOUSE LOGITECH M100 OPTICO ALAMBRICO USB-A 1000DPI NEGRO` | Mouse |
| `MOUSE` | `MOUSE - TECHZONE - TZACMOI30 - INALAMBRICO - NANORECEPTOR USB A Y TIPO-C - OPTICO - INCLUYE TAPETE` | Mouse (no es tapete) |
| `TECLADOS` | `TECLADO ACTECK INSPIRE TA210 / ALAMBRICO USB / ESPAÑOL / 105 TECLAS` | Teclado |
| `TECLADOS` | `MAGIC KEYBOARD - ESPAÑOL AMERICA LATINA` | Teclado |
| `TECLADO Y MOUSE` | `KIT GAMER / TECLADO Y MOUSE / DUAL / DONGLE USB - BT` | Kit teclado + mouse |
| `PERIFERICOS` | `KIT GAMER MSI TECLADO MECANICO TKL MOUSE Y MOUSEPAD RGB INALAMBRICO BT USB BLANCO MSI GAMING GEAR BUNDLE FRIER` | Kit (un kit con tapete sigue siendo kit) |
| `SOFTWARE` | `MICROSOFT CSP WINDOWS 11 IOT ENTERPRISE LTSC 2024 - COM PERPETUA` | Software |
| `GABINETES` | `GABINETE ACTECK DOOM ULTRA MESH GI750M / MINI TORRE / MICRO ATX, MINI ITX / FUENTE DE PODER ATX 500W INCLUIDA / PANEL DE CRISTAL TEMPLADO` | Gabinete, con fuente de 500 W |
| `GABINETES` | `GABIENTE EVOTEC TOKYO ATX INCLUYE 3 VENTILADORES RGB CONECTORES 1 USB 3.0 2 USB 2.0` | Gabinete (errata de la lista) |
| `COMPONENTES` | `GABINETE NZXT H5 FLOW /BLANCO /VIDRIO TEMPLADO/2 VENTILADORES/F120Q /MID TOWER /USB TIPO C /GAMER` | Gabinete |
| `COMPONENTES` | `GABINETE GAMER YAGUARET YAMATO ATX SIN FUENTE DE PODER RGB CGYAMATOYGT` | Gabinete **sin fuente** (hoy está tipado como fuente de poder) |
| `VENTILADORES` | `ENFRIAMIENTO DE AIRE GAMER BALAM RUSH HELIUX PRO HEX50 / DISIPADOR / TDP 220 W / COMPATIBILIDAD UNIVERSAL AMD - INTEL / ARGB PERSONALIZABLE / 4 PIPAS / VENTILADOR 120 MM / NEGRO / BR-942041` | Enfriador por aire (ya corregido a mano en la base del usuario) |
| `VENTILADORES` | `DISIPADOR DE AIRE BALAM RUSH NITROX NX60 / INTEL - AMD / HIDRAULICO / 4 PINES PWN - ARGB / 3 PINES 5V / 6 PIPAS / 600 - 1800 RPM` | Enfriador por aire |
| `VENTILADORES` | `ENFRIAMIENTO LIQUIDO OCELOT GAMING OEL240 / 240MM / ARGB / 70 CFM / 1800 RPM / 32 DB / INTEL Y AMD / COLOR NEGRO` | Enfriador líquido |

**Lo que debe quedarse en «otro»:**

| Departamento de hoy | Descripción | Por qué |
|---|---|---|
| `GABINETES` | `GABINETE/INTELLINET/716246/GABINETE 19 PRO LINE CON EXTRACTORES DE AIRE, 38U` | Rack de pared |
| `GABINETES` | `GABINETE MANHATTAN,USB A SDD M.2 NVME Y SATA, TIPO-C MACHO Y TIPO-A MACHO` | Carcasa para discos |
| `COMPONENTES` | `GABINETE PARA UPS MODULAR CYBERPOWER SM120KAMFX TRIFÁSICO` | Gabinete de UPS |
| `COMPONENTES` | `NOBREAK TRIPP-LITE OMNIVS1500XL, 8 CONTACTOS 120V Y 940W` | No-break (dice «TORRE» en otras variantes) |
| `ENERGIA` | `FUENTE DE PODER HPE ARUBA JG545A PARA SWITCH X362 1110W 115-240VAC` | Fuente para switch |
| `MEMORIA RAM` | `MEMORIA SANDISK 64GB USB TIPO-C CRAYOLA CERULEAN BLUE SDCZIC-064G-G46B` | Memoria USB |
| `MEMORIAS` | `MEMORIA LENOVO THINKSYSTEM 32GB TRUDDR5 4800MHZ (2RX8) ECC` | RAM de servidor |
| `DISCOS DUROS` | `DISCO DURO HPE SAN MSA 5.4TB SAS 15K SFF M2 6PK HDD BUNDLE` | Disco de servidor |
| `DISCO DURO` | `DISCO DURO EXTERNO WD ELEMENTS 5TB 2.5 PORTATIL USB3.0 NEGRO` | Disco externo |
| `ALMACENAMIENTO` | `NAS SYNOLOGY DS1525+ /5 BAHIAS/NUCLEO CUADRUPLE 2.2GHZ/8 GB DDR4` | NAS |
| `VENTILADORES` | `KIT DE ENFRIAMIENTO HPE PROLIANT DL380 GEN11 STANDARD HEAT SINK KIT` | Kit de servidor |
| `VENTILADORES` | `HPE KIT DE DISIPADOR DE CALOR PARA DL360 GEN10 HIGH PERFORMANCE HEAT SINK KIT` | Kit de servidor |
| `VENTILADORES` | `KIT 3 VENTILADORES BALAM RUSH EOLOX BORA EXB85 / POTENCIA DE ENFRIAMIENTO / VELOCIDAD 1600 RPM / SILENCIO IMBATIBLE` | Kit de ventiladores: dice «ENFRIAMIENTO» y no es enfriador |
| `VENTILADORES` | `VENTILADOR PARA DISIPADOR DE PROCESADOR O CAJA CHASIS COMPUTADORA CON RODAMIENTO DE BOLAS - 70MM - TX3 - STARTECH.COM MOD. FAN7X10TX3` | Es un ventilador |
| `VENTILADORES` | `VENTILADOR OCELOT GAMING OF-3 / 120MM / ARGB / 38.5 CFM / 1200 RPM / 21.2 DB / 4 PINES / COLOR NEGRO` | Ventilador de gabinete |
| `VENTILADORES` | `DISIPADOR ACTECK POLAR CP VC100 / 80 X 25 MM / VELOCIDAD 2200 RPM / SILENCIOSO 22 DB / FLUJO DE AIRE 27 CFM / CONECTOR SMALL 3 PIN` | Ambiguo (parece ventilador): se queda, y se corrige a mano si es enfriador |
| `PERIFERICOS` | `AUDÍFONOS ASUS ROG DELTA II INALÁMBRICOS NEGRO 2.4HZ BT 3.5 RGB` | Audífonos |

**Tapetes:**

| Departamento de hoy | Tipo hoy | Descripción | Debe quedar |
|---|---|---|---|
| `PERIFERICOS` | mouse | `MOUSE PAD ASUS ROG HONE ACE AIM LAB EDITION 480MMx508MM NC16 ROG HONE ACE AIM LAB EDITION` | «Otro» |
| `MOUSE` | otro | `MOUSEPAD ACTECK VIBE FLOW TERRAIN MT494T / ALFOMBRILLA MOUSE PAD / TELA + GOMA / 80 X 35 CM` | «Otro» |

**Gabinetes ya tipados con la fuente mal leída (hoy «sin fuente»):**

| Departamento | Descripción | Debe quedar |
|---|---|---|
| `COMPONENTES` | `GABINETE ACTECK FUJI GC470 / MINI TORRE / MICRO ATX , MINI ITX / FUENTE 500W / VENTILADOR RGB / PANEL ACRILICO, METAL` | Con fuente, 500 W |
| `COMPONENTES` | `GABINETE ACTECK PERFORMANCE II GI215 / MINI TORRE / MICRO ATX, ITX / FUENTE DE PODER 500W INCLUIDA / FULL METAL` | Con fuente, 500 W |

**Formas de decirlo en gabinetes de CVA:** `FUENTE 500W / ILUMINACION RGB`, `FUENTE DE PODER 600 W / PANEL CRISTAL TEMPLADO`, `FUENTE SFX 500 W`, `FUENTE DE PODER FLEX ATX 400 W`, `FUENTE 500W INCLUIDA`, `FUENTE DE PODER INCLUIDA DE 500W`, `INCLUYE FUENTE DE PODER GR BURST GR650B ATX 650W`, `SIN FUENTE`, `FUENTE DE PODER TIPO ATX (NO INCLUIDA)`.

---

## 3. Tareas detalladas

### Tarea 1 — Feed de CVA: las palabras «no ensamblables» solo deciden en memorias, energía y discos

**Archivos:** `src-tauri/src/suppliers.rs`, `src-tauri/src/cva_feed.rs`.

**Cambios:**

1. En `src-tauri/src/suppliers.rs`, antes de `classify_kind` (L522), agregar:
   ```rust
   /// Un tapete («MOUSEPAD», «MOUSE PAD», «TAPETE») se anuncia como mouse y no
   /// lo es. Si aparte del tapete se nombra un mouse o un teclado, es un mouse
   /// con tapete o un kit: no cuenta. `desc` va en mayúsculas.
   pub fn is_mouse_pad(desc: &str) -> bool {
       let es_tapete =
           desc.contains("MOUSEPAD") || desc.contains("MOUSE PAD") || desc.contains("TAPETE");
       let resto = desc.replace("MOUSEPAD", " ").replace("MOUSE PAD", " ");
       es_tapete
           && !resto.contains("MOUSE")
           && !resto.contains("TECLADO")
           && !resto.contains("KEYBOARD")
   }

   ```
2. En `src-tauri/src/cva_feed.rs`, junto a `is_non_assembly` (L427-437), agregar:
   ```rust
   /// Un tapete del grupo mouse se importa como «otro».
   fn is_mouse_pad(item: &CvaItem) -> bool {
       crate::suppliers::is_mouse_pad(&normalize(&item.descripcion))
   }

   ```
3. En el mismo archivo, `to_parsed_product` (L473-533), reemplazar el cálculo del tipo (L474-478) por:
   ```rust
       let group_kind = kind_for_group(&item.grupo);
       let kind = match group_kind {
           // La regla de palabras no-ensamble solo aplica donde conviven con
           // piezas de equipo: memorias (memorias USB, flash), energía (UPS,
           // reguladores) y discos duros (discos externos por USB). En los
           // demás grupos manda el grupo: un gabinete o una tarjeta madre con
           // «USB» en la descripción sigue siendo gabinete o tarjeta madre.
           Some(ComponentKind::Ram | ComponentKind::Psu | ComponentKind::Storage)
               if is_non_assembly(item) =>
           {
               ComponentKind::Other
           }
           Some(ComponentKind::Mouse) if is_mouse_pad(item) => ComponentKind::Other,
           Some(k) => k,
           None => ComponentKind::Other,
       };
   ```
4. Actualizar dos comentarios para decir que las palabras solo se aplican en los grupos de memorias, energía y discos duros: el de `NON_ASSEMBLY_KEYWORDS` (L51-53) y el de `is_non_assembly` (L424-426).

**Prueba a añadir en `mod tests` de `cva_feed.rs`**, después de `classification_and_conversion` (L687-721):
```rust
    /// Tipo que el feed asigna a un item de ese grupo y descripción.
    fn tipo_del_feed(grupo: &str, descripcion: &str) -> ComponentKind {
        let xml = format!(
            r#"<articulos><item><clave>X</clave><codigo_fabricante>SKU-TEST</codigo_fabricante>
               <descripcion>{descripcion}</descripcion><grupo>{grupo}</grupo><marca>TEST</marca>
               <precio>10.00</precio><moneda>Dolares</moneda>
               <RETAIL_CDMX>3</RETAIL_CDMX></item></articulos>"#
        );
        let items = parse_xml(&xml).unwrap();
        to_parsed_product(&items[0]).unwrap().kind_override.unwrap()
    }

    #[test]
    fn non_assembly_words_only_decide_inside_three_groups() {
        // El grupo manda: un «USB» en la descripción no convierte la pieza en «otro».
        assert_eq!(tipo_del_feed("TARJETAS MADRE", "MB ASUS B760 INTEL S-1700 14A GEN /4X DDR5 5600 /HDMI /DP /3X M.2 /2X USB 3.2 /WIFI 6/BLUETOOTH /MICRO ATX /GAMA MEDIA"), ComponentKind::Motherboard);
        assert_eq!(tipo_del_feed("MOUSE", "MOUSE LOGITECH M100 OPTICO ALAMBRICO USB-A 1000DPI NEGRO"), ComponentKind::Mouse);
        assert_eq!(tipo_del_feed("GABINETES", "GABINETE OCELOT GAMING GLASS EN6 / MINI TOWER / M-ATX, ITX / USB 3.0"), ComponentKind::Case);
        assert_eq!(tipo_del_feed("MONITORES", "MONITOR LED DELL P2424HT 23.8 PULGADAS TOUCH DP, HDMI, USB, USB-C"), ComponentKind::Monitor);
        assert_eq!(tipo_del_feed("SOFTWARE", "MICROSOFT WINDOWS 11 PRO LICENCIA USB"), ComponentKind::Software);
        assert_eq!(tipo_del_feed("TECLADO Y MOUSE", "KIT GAMER MSI TECLADO MECANICO TKL MOUSE Y MOUSEPAD RGB INALAMBRICO BT USB BLANCO"), ComponentKind::KeyboardMouseKit);
        // Donde conviven con lo no-ensamble, la palabra sigue decidiendo.
        assert_eq!(tipo_del_feed("DISCOS DUROS", "DISCO DURO EXTERNO WD ELEMENTS 5TB 2.5 PORTATIL USB3.0 NEGRO"), ComponentKind::Other);
        assert_eq!(tipo_del_feed("ENERGIA", "UPS TRIPP LITE SMART2200RMXL2U 1950 VA"), ComponentKind::Other);
        // Tapete sí, mouse con tapete no.
        assert_eq!(tipo_del_feed("MOUSE", "MOUSEPAD ACTECK VIBE FLOW TERRAIN MT494T / ALFOMBRILLA MOUSE PAD / TELA + GOMA"), ComponentKind::Other);
        assert_eq!(tipo_del_feed("MOUSE", "MOUSE - TECHZONE - TZACMOI30 - INALAMBRICO - INCLUYE TAPETE"), ComponentKind::Mouse);
    }
```
La prueba existente `classification_and_conversion` (memoria USB → «otro», fuente → fuente de poder) debe seguir pasando sin cambios.

**Verificación:** `cargo test` (127 passed) y `npm run build`.
**Commit:** `fix: el feed de cva ya no manda a «otro» las piezas con «usb» en la descripción`

---

### Tarea 2 — Clasificador: departamentos equivalentes, gabinete antes que fuente, fuente incluida

**Archivo:** `src-tauri/src/suppliers.rs` (puro; lo usan el feed de CVA, el import de Excel y la reclasificación).

**Cambios en `classify_full` (L527-670):**

1. Encabezado (L528-532): el departamento se compara sin espacios sobrantes y en mayúsculas, y la rama comodín deja de llamarse `dept` para no confundir:
   ```rust
       let d = desc.to_uppercase();
       let sku_up = sku.to_uppercase();
       // La lista Excel de CVA trae el departamento tal cual.
       let dept = department.trim().to_uppercase();
       let mut specs = Specs::default();

       match dept.as_str() {
   ```
   y al final (L667):
   ```rust
           otro if otro.contains("SOFTWARE") => (ComponentKind::Software, specs),
   ```
2. Rama de periféricos (L615-627) reemplazada por:
   ```rust
           "PERIFERICOS" | "MOUSE" | "TECLADOS" | "TECLADO Y MOUSE" => {
               let has_mouse = d.contains("MOUSE");
               let has_kb = d.contains("TECLADO") || d.contains("KEYBOARD");
               // Un tapete se anuncia como «MOUSE PAD»: no es mouse ni teclado.
               if is_mouse_pad(&d) {
                   (ComponentKind::Other, specs)
               } else if has_mouse && has_kb {
                   (ComponentKind::KeyboardMouseKit, specs)
               } else if has_mouse {
                   (ComponentKind::Mouse, specs)
               } else if has_kb {
                   (ComponentKind::Keyboard, specs)
               } else {
                   (ComponentKind::Other, specs)
               }
           }
   ```
3. Rama nueva, entre `REDES` (L628-631) y `COMPONENTES`:
   ```rust
           // Departamento crudo de la lista Excel de CVA: mezcla gabinetes de
           // PC con racks de pared y carcasas para discos. Solo los de PC.
           "GABINETES" => {
               if is_pc_case(&d) {
                   (ComponentKind::Case, case_specs(&d))
               } else {
                   (ComponentKind::Other, specs)
               }
           }
   ```
   Y otra rama nueva, a continuación de esa:
   ```rust
           // Departamento crudo de la lista Excel de CVA: mezcla enfriadores de
           // procesador con ventiladores de gabinete y kits para servidor. Solo
           // cuenta lo que se nombra enfriador de procesador.
           "VENTILADORES" => {
               if d.contains("ENFRIAMIENTO LIQUIDO") || d.contains("ENFRIAMIENTO LIQUIDA") {
                   (ComponentKind::CoolerLiquid, specs)
               } else if d.contains("ENFRIAMIENTO DE AIRE") || d.contains("DISIPADOR DE AIRE") {
                   (ComponentKind::CoolerAir, specs)
               } else {
                   (ComponentKind::Other, specs)
               }
           }
   ```
4. Rama `COMPONENTES` (L632-656) reemplazada por (el gabinete se revisa **antes** que la fuente):
   ```rust
           "COMPONENTES" => {
               // El gabinete va primero: su descripción suele decir «FUENTE DE
               // PODER 500W INCLUIDA» o «SIN FUENTE DE PODER».
               if menciona_gabinete(&d) {
                   (ComponentKind::Case, case_specs(&d))
               } else if d.contains("FUENTE DE PODER") {
                   if let Some(w) = regex_first(&d, "wattage") {
                       specs.wattage = w.parse().ok();
                   }
                   (ComponentKind::Psu, specs)
               } else {
                   (ComponentKind::Other, specs)
               }
           }
   ```
5. Funciones nuevas, después de `classify_full`:
   ```rust
   /// Nombra un gabinete y no trae señal de rack. «GABIENTE» es una errata
   /// frecuente en la lista de CVA.
   fn menciona_gabinete(d: &str) -> bool {
       (d.contains("GABINETE") || d.contains("GABIENTE") || d.contains("CASE"))
           && !es_gabinete_no_pc(d)
   }

   /// Señales de que un «gabinete» no es de PC: rack de pared, muro de
   /// baterías, gabinete para UPS. `d` va en mayúsculas.
   fn es_gabinete_no_pc(d: &str) -> bool {
       let palabras: Vec<&str> = d
           .split(|c: char| !c.is_ascii_alphanumeric())
           .filter(|t| !t.is_empty())
           .collect();
       let rack = palabras.iter().any(|t| t.starts_with("RACK"));
       // Tamaño de rack: «38U», «12U»…
       let tamano_rack = palabras
           .iter()
           .any(|t| t.len() == 2 && t.starts_with(|c: char| c.is_ascii_digit()) && t.ends_with('U'));
       let ups = palabras
           .iter()
           .any(|t| *t == "UPS" || *t == "NOBREAK" || t.starts_with("BATERIA"));
       rack || tamano_rack || ups || d.contains("GABINETE 19") || d.contains("MURAL")
   }

   /// Gabinete de PC en sentido estricto: lo nombra, trae una señal de PC
   /// (torre, ATX, ITX) y no trae señal de rack.
   fn is_pc_case(d: &str) -> bool {
       menciona_gabinete(d) && ["TOWER", "TORRE", "ATX", "ITX"].iter().any(|k| d.contains(k))
   }

   /// Fuente incluida en un gabinete, leída del texto. Si la descripción no
   /// aclara que la incluye, se asume que NO la trae: así se cotiza la fuente
   /// aparte y nunca falta.
   fn case_specs(d: &str) -> Specs {
       let mut specs = Specs::default();
       // «NO INCLUIDA» va en femenino porque habla de la fuente; un
       // «VENTILADOR INCLUIDO» no cuenta.
       let sin_fuente = ["SIN FUENTE", "NO INCLUYE FUENTE", "SIN INCLUIR FUENTE", "NO INCLUIDA"];
       let watts = watts_tras_fuente(d);
       specs.includes_psu = if !d.contains("FUENTE") || sin_fuente.iter().any(|k| d.contains(*k)) {
           Some(false)
       } else if d.contains("CON FUENTE")
           || d.contains("INCLUYE FUENTE")
           || d.contains("INCLUIDA")
           || watts.is_some()
       {
           Some(true)
       } else {
           Some(false)
       };
       if specs.includes_psu == Some(true) {
           specs.psu_watts = watts;
       }
       specs
   }

   /// Watts de la fuente incluida: los primeros «500W» / «500 W» en los 45
   /// caracteres que siguen a la primera mención de «FUENTE».
   fn watts_tras_fuente(d: &str) -> Option<u16> {
       let desde = d.find("FUENTE")?;
       let ventana: String = d[desde..].chars().take(45).collect();
       regex_first(&ventana, "wattage").and_then(|w| w.parse().ok())
   }
   ```

**Pruebas a añadir en `mod tests` de `suppliers.rs`**, después de `software_department_classifies_as_software` (L1029-1040):
```rust
    fn clasifica(dept: &str, desc: &str) -> ComponentKind {
        classify_full(dept, desc, "X").0
    }

    #[test]
    fn raw_cva_departments_classify_like_their_equivalents() {
        // Suben a pieza de equipo.
        assert_eq!(clasifica("MOUSE", "MOUSE LOGITECH M100 OPTICO ALAMBRICO USB-A 1000DPI NEGRO"), ComponentKind::Mouse);
        assert_eq!(clasifica("MOUSE", "MOUSE - TECHZONE - TZACMOI30 - INALAMBRICO - INCLUYE TAPETE"), ComponentKind::Mouse, "mouse con tapete");
        assert_eq!(clasifica("TECLADOS", "TECLADO ACTECK INSPIRE TA210 / ALAMBRICO USB / ESPAÑOL / 105 TECLAS"), ComponentKind::Keyboard);
        assert_eq!(clasifica("TECLADOS", "MAGIC KEYBOARD - ESPAÑOL AMERICA LATINA"), ComponentKind::Keyboard);
        assert_eq!(clasifica("TECLADO Y MOUSE", "KIT GAMER / TECLADO Y MOUSE / DUAL / DONGLE USB - BT"), ComponentKind::KeyboardMouseKit);
        assert_eq!(clasifica("PERIFERICOS", "KIT GAMER MSI TECLADO MECANICO TKL MOUSE Y MOUSEPAD RGB INALAMBRICO BT USB BLANCO MSI GAMING GEAR BUNDLE FRIER"), ComponentKind::KeyboardMouseKit, "un kit con tapete sigue siendo kit");
        assert_eq!(clasifica("SOFTWARE", "MICROSOFT CSP WINDOWS 11 IOT ENTERPRISE LTSC 2024 - COM PERPETUA"), ComponentKind::Software);
        assert_eq!(clasifica("GABINETES", "GABINETE ACTECK DOOM ULTRA MESH GI750M / MINI TORRE / MICRO ATX, MINI ITX / FUENTE DE PODER ATX 500W INCLUIDA / PANEL DE CRISTAL TEMPLADO"), ComponentKind::Case);
        assert_eq!(clasifica("GABINETES", "GABIENTE EVOTEC TOKYO ATX INCLUYE 3 VENTILADORES RGB CONECTORES 1 USB 3.0 2 USB 2.0"), ComponentKind::Case, "errata de la lista");
        assert_eq!(clasifica("COMPONENTES", "GABINETE NZXT H5 FLOW /BLANCO /VIDRIO TEMPLADO/2 VENTILADORES/F120Q /MID TOWER /USB TIPO C /GAMER"), ComponentKind::Case);
        // El gabinete se revisa antes que la fuente.
        assert_eq!(clasifica("COMPONENTES", "GABINETE GAMER YAGUARET YAMATO ATX SIN FUENTE DE PODER RGB CGYAMATOYGT"), ComponentKind::Case, "dice FUENTE DE PODER pero es gabinete");
        assert_eq!(clasifica("COMPONENTES", "FUENTE DE PODER TEST 650W BRONCE"), ComponentKind::Psu);
        assert_eq!(clasifica("VENTILADORES", "ENFRIAMIENTO DE AIRE GAMER BALAM RUSH HELIUX PRO HEX50 / DISIPADOR / TDP 220 W / COMPATIBILIDAD UNIVERSAL AMD - INTEL / ARGB PERSONALIZABLE / 4 PIPAS / VENTILADOR 120 MM / NEGRO / BR-942041"), ComponentKind::CoolerAir);
        assert_eq!(clasifica("VENTILADORES", "DISIPADOR DE AIRE BALAM RUSH NITROX NX60 / INTEL - AMD / HIDRAULICO / 4 PINES PWN - ARGB / 3 PINES 5V / 6 PIPAS / 600 - 1800 RPM"), ComponentKind::CoolerAir);
        assert_eq!(clasifica("VENTILADORES", "ENFRIAMIENTO LIQUIDO OCELOT GAMING OEL240 / 240MM / ARGB / 70 CFM / 1800 RPM / 32 DB / INTEL Y AMD / COLOR NEGRO"), ComponentKind::CoolerLiquid);
        // Se quedan en «otro».
        assert_eq!(clasifica("MOUSE", "MOUSEPAD ACTECK VIBE FLOW TERRAIN MT494T / ALFOMBRILLA MOUSE PAD / TELA + GOMA"), ComponentKind::Other);
        assert_eq!(clasifica("PERIFERICOS", "MOUSE PAD ASUS ROG HONE ACE AIM LAB EDITION 480MMx508MM NC16 ROG HONE ACE AIM LAB EDITION"), ComponentKind::Other);
        assert_eq!(clasifica("PERIFERICOS", "AUDÍFONOS ASUS ROG DELTA II INALÁMBRICOS NEGRO 2.4HZ BT 3.5 RGB"), ComponentKind::Other);
        assert_eq!(clasifica("GABINETES", "GABINETE/INTELLINET/716246/GABINETE 19 PRO LINE CON EXTRACTORES DE AIRE, 38U"), ComponentKind::Other, "rack de pared");
        assert_eq!(clasifica("GABINETES", "GABINETE MANHATTAN,USB A SDD M.2 NVME Y SATA, TIPO-C MACHO Y TIPO-A MACHO"), ComponentKind::Other, "carcasa para discos");
        assert_eq!(clasifica("COMPONENTES", "GABINETE PARA UPS MODULAR CYBERPOWER SM120KAMFX TRIFÁSICO"), ComponentKind::Other, "gabinete de UPS");
        assert_eq!(clasifica("COMPONENTES", "NOBREAK TRIPP-LITE OMNIVS1500XL, 8 CONTACTOS 120V Y 940W"), ComponentKind::Other);
        assert_eq!(clasifica("ENERGIA", "FUENTE DE PODER HPE ARUBA JG545A PARA SWITCH X362 1110W 115-240VAC"), ComponentKind::Other, "departamento que no se agregó");
        assert_eq!(clasifica("VENTILADORES", "HPE KIT DE DISIPADOR DE CALOR PARA DL360 GEN10 HIGH PERFORMANCE HEAT SINK KIT"), ComponentKind::Other, "kit de servidor");
        assert_eq!(clasifica("VENTILADORES", "KIT 3 VENTILADORES BALAM RUSH EOLOX BORA EXB85 / POTENCIA DE ENFRIAMIENTO / VELOCIDAD 1600 RPM / SILENCIO IMBATIBLE"), ComponentKind::Other, "kit de ventiladores");
        assert_eq!(clasifica("VENTILADORES", "VENTILADOR PARA DISIPADOR DE PROCESADOR O CAJA CHASIS COMPUTADORA CON RODAMIENTO DE BOLAS - 70MM - TX3 - STARTECH.COM MOD. FAN7X10TX3"), ComponentKind::Other, "es un ventilador");
        assert_eq!(clasifica("VENTILADORES", "VENTILADOR OCELOT GAMING OF-3 / 120MM / ARGB / 38.5 CFM / 1200 RPM / 21.2 DB / 4 PINES / COLOR NEGRO"), ComponentKind::Other, "ventilador de gabinete");
    }

    #[test]
    fn case_specs_read_the_included_power_supply() {
        let lee = |detalle: &str| {
            let (_, specs) = classify_full("GABINETES", &format!("GABINETE PRUEBA MINI TOWER {detalle}"), "X");
            (specs.includes_psu, specs.psu_watts)
        };
        // Con fuente.
        assert_eq!(lee("/ FUENTE 500W / ILUMINACION RGB"), (Some(true), Some(500)));
        assert_eq!(lee("/ FUENTE DE PODER 600 W / PANEL DE CRISTAL"), (Some(true), Some(600)));
        assert_eq!(lee("/ FUENTE SFX 500 W / FULL METAL"), (Some(true), Some(500)));
        assert_eq!(lee("/ FUENTE DE PODER FLEX ATX 400 W / 5 ANIOS DE GARANTIA"), (Some(true), Some(400)));
        assert_eq!(lee("/ FUENTE DE PODER 500W INCLUIDA / FULL METAL"), (Some(true), Some(500)));
        assert_eq!(lee("/ FUENTE 500W INCLUIDA / SOPORTE PARA VENTILADORES"), (Some(true), Some(500)));
        assert_eq!(lee("/ INCLUYE FUENTE 500W / 1 VENTILADOR INCLUIDO"), (Some(true), Some(500)));
        assert_eq!(lee("/ INCLUYE FUENTE DE PODER GR BURST GR650B ATX 650W / ENFRIAMIENTO"), (Some(true), Some(650)));
        assert_eq!(lee("/ FUENTE DE PODER INCLUIDA DE 500W"), (Some(true), Some(500)));
        // Sin fuente.
        assert_eq!(lee("/ SIN FUENTE / USB 3.0"), (Some(false), None));
        assert_eq!(lee("/ FUENTE DE PODER TIPO ATX (NO INCLUIDA) / METAL"), (Some(false), None));
        assert_eq!(lee("/ 4 FAN SIN FUENTE / NEGRO"), (Some(false), None));
        assert_eq!(lee("/ PANEL DE CRISTAL TEMPLADO / USB TIPO C"), (Some(false), None));
    }
```
La prueba existente `nykniu_adapter_parses_format_and_specs` (gabinete `EV-1015` con fuente de 700 W) debe seguir pasando sin cambios.

**Verificación:** `cargo test` (129 passed) y `npm run build`.
**Commit:** `fix: el clasificador entiende los departamentos crudos de cva y lee la fuente incluida del gabinete`

---

### Tarea 3 — Reclasificar lo ya guardado (revisar y aplicar)

**Archivos:** `src-tauri/src/suppliers.rs`, `src-tauri/src/db.rs`, `src-tauri/src/store.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`.

**Cambios:**

1. **`src-tauri/src/suppliers.rs`**, después de las funciones de la tarea 2:
   ```rust
   /// Lo que la reclasificación cambiaría en un producto de lista. Solo acepta
   /// las transiciones permitidas (decisión G); `None` = dejarlo como está.
   /// `list_specs` son las specs tal como las trajo la lista, sin correcciones
   /// manuales. Devuelve el tipo que queda, sus specs de lista y qué cambia.
   pub fn retype(
       department: &str,
       desc: &str,
       sku: &str,
       actual: ComponentKind,
       list_specs: &Specs,
   ) -> Option<(ComponentKind, Specs, String)> {
       let d = desc.to_uppercase();
       let dept = department.trim().to_uppercase();

       // Tapete que hoy figura como mouse: la única baja permitida.
       if actual != ComponentKind::Other && is_mouse_pad(&d) {
           return Some((ComponentKind::Other, Specs::default(), "es un tapete".to_string()));
       }

       let recalculadas = classify_full(&dept, &d, sku);
       // Para subir de «otro», COMPONENTES exige señal de PC: convive con racks
       // y muros de baterías. GABINETES ya viene estricto de classify_full.
       let nuevo = match dept.as_str() {
           "COMPONENTES" if !is_pc_case(&d) => ComponentKind::Other,
           _ => recalculadas.0,
       };
       let es_pieza = matches!(
           nuevo,
           ComponentKind::Motherboard
               | ComponentKind::Monitor
               | ComponentKind::Gpu
               | ComponentKind::Mouse
               | ComponentKind::Keyboard
               | ComponentKind::KeyboardMouseKit
               | ComponentKind::Software
               | ComponentKind::Case
               | ComponentKind::CoolerAir
               | ComponentKind::CoolerLiquid
       );

       // (1) De «otro» a pieza de equipo: las specs se recalculan enteras.
       if actual == ComponentKind::Other && es_pieza {
           return Some((nuevo, recalculadas.1, "tipo".to_string()));
       }
       // (3) Gabinete que el clasificador tomó por fuente porque su
       // descripción dice «FUENTE DE PODER».
       if actual == ComponentKind::Psu && nuevo == ComponentKind::Case {
           return Some((ComponentKind::Case, recalculadas.1, "tipo".to_string()));
       }
       // (4) Gabinete ya tipado: solo se revisa la fuente incluida.
       if actual == ComponentKind::Case && recalculadas.0 == ComponentKind::Case {
           let mut specs = list_specs.clone();
           specs.includes_psu = recalculadas.1.includes_psu;
           specs.psu_watts = recalculadas.1.psu_watts;
           if specs.includes_psu == list_specs.includes_psu
               && specs.psu_watts == list_specs.psu_watts
           {
               return None;
           }
           return Some((
               actual,
               specs,
               format!(
                   "fuente incluida: {} → {}",
                   texto_fuente(list_specs),
                   texto_fuente(&recalculadas.1)
               ),
           ));
       }
       None
   }

   /// Cómo se lee la fuente incluida de un gabinete, para la lista de cambios.
   fn texto_fuente(specs: &Specs) -> String {
       match (specs.includes_psu, specs.psu_watts) {
           (Some(true), Some(w)) => format!("{w} W incluida"),
           (Some(true), None) => "fuente incluida".to_string(),
           (Some(false), _) => "sin fuente".to_string(),
           _ => "sin dato".to_string(),
       }
   }
   ```
2. **`src-tauri/src/db.rs`**, después de `update_master_manual` (empieza en L1496):
   ```rust
   /// Reclasificación: fija el tipo y las specs que corresponden a la LISTA de
   /// un SKU. No toca `overrides`: una corrección manual de tipo o de specs
   /// sigue mandando. Solo se llama en productos sin corrección manual de tipo.
   pub fn set_list_kind_and_specs(
       conn: &Connection,
       id: &str,
       kind: ComponentKind,
       specs: &Specs,
   ) -> rusqlite::Result<usize> {
       register_spec_values(conn, specs);
       let kind_s = serde_json::to_value(kind)
           .ok()
           .and_then(|v| v.as_str().map(str::to_string))
           .unwrap_or_default();
       let specs_s = serde_json::to_string(specs).unwrap_or_else(|_| "{}".into());
       conn.execute(
           "UPDATE products SET kind = ?2, specs = ?3, updated_at = datetime('now')
            WHERE id = ?1",
           params![id, kind_s, specs_s],
       )
   }
   ```
3. **`src-tauri/src/store.rs`**, tipos públicos junto a `XlsxImportResult` (L25-34):
   ```rust
   /// Un producto que la reclasificación cambiaría.
   #[derive(Debug, Clone, Serialize)]
   pub struct RetypeChange {
       pub id: Uuid,
       pub sku: String,
       pub description: String,
       pub department: String,
       /// Tipo actual y tipo que quedaría: iguales cuando solo cambia la
       /// fuente incluida del gabinete.
       pub from: ComponentKind,
       pub to: ComponentKind,
       /// Qué cambia, en palabras: «tipo», «es un tapete», «fuente incluida: …».
       pub detalle: String,
   }

   /// Resultado de revisar (sin escribir) o de aplicar la reclasificación.
   #[derive(Debug, Clone, Serialize)]
   pub struct RetypeReport {
       /// `true` solo cuando se aplicó.
       pub applied: bool,
       pub total: usize,
       pub changes: Vec<RetypeChange>,
   }
   ```
   Y el método en `impl AppState`, después de `reload_catalog` (L1612-1624):
   ```rust
       /// Vuelve a clasificar los productos de lista con las reglas actuales
       /// (decisión G). Con `dry_run` solo calcula; si no, escribe todo en una
       /// transacción y recarga el catálogo.
       pub fn reclassify_catalog(&mut self, dry_run: bool) -> Result<RetypeReport, String> {
           let mut cambios: Vec<(RetypeChange, crate::domain::component::Specs)> = Vec::new();
           for c in &self.catalog.components {
               // Solo productos de lista: las capturas manual y PCH nacen con
               // el tipo que eligió el usuario. El tipo corregido a mano manda.
               if !c.has_list_offer() || c.overrides.kind.is_some() {
                   continue;
               }
               let (to, specs, detalle) = match crate::suppliers::retype(
                   &c.department,
                   &c.description,
                   &c.sku,
                   c.kind,
                   &c.list_specs,
               ) {
                   Some(cambio) => cambio,
                   None => continue,
               };
               cambios.push((
                   RetypeChange {
                       id: c.id,
                       sku: c.sku.clone(),
                       description: c.description.clone(),
                       department: c.department.clone(),
                       from: c.kind,
                       to,
                       detalle,
                   },
                   specs,
               ));
           }
           // Orden fijo para la vista: tipo destino, departamento y descripción.
           let clave = |c: &RetypeChange| {
               (format!("{:?}", c.to), c.department.clone(), c.description.clone())
           };
           cambios.sort_by(|a, b| clave(&a.0).cmp(&clave(&b.0)));
           let total = cambios.len();
           if dry_run || total == 0 {
               return Ok(RetypeReport {
                   applied: false,
                   total,
                   changes: cambios.into_iter().map(|(c, _)| c).collect(),
               });
           }
           let tx = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
           for (cambio, specs) in &cambios {
               db::set_list_kind_and_specs(&tx, &cambio.id.to_string(), cambio.to, specs)
                   .map_err(|e| e.to_string())?;
           }
           tx.commit().map_err(|e| e.to_string())?;
           self.reload_catalog()?;
           Ok(RetypeReport {
               applied: true,
               total,
               changes: cambios.into_iter().map(|(c, _)| c).collect(),
           })
       }
   ```
4. **`src-tauri/src/commands.rs`**, después de `import_catalog_xlsx` (L535-550):
   ```rust
   /// Vuelve a clasificar con las reglas actuales los productos de lista.
   /// Con `dry_run` solo devuelve lo que cambiaría, sin escribir.
   #[tauri::command(async)]
   pub fn reclassify_catalog(
       state: State<'_, SharedState>,
       dry_run: bool,
   ) -> CmdResult<crate::store::RetypeReport> {
       let mut s = state.0.lock().unwrap();
       s.reclassify_catalog(dry_run)
   }
   ```
5. **`src-tauri/src/lib.rs`**: registrar `commands::reclassify_catalog,` después de `commands::import_catalog_xlsx,` (L108).

**Prueba a añadir en `mod tests` de `suppliers.rs`:**
```rust
    #[test]
    fn retype_only_accepts_the_allowed_transitions() {
        let propuesta = |dept: &str, desc: &str, actual: ComponentKind, lista: &Specs| {
            retype(dept, desc, "X", actual, lista).map(|(k, _, _)| k)
        };
        let vacia = Specs::default();
        let sin_fuente = Specs { includes_psu: Some(false), ..Default::default() };
        // Sube de «otro» a pieza de equipo…
        assert_eq!(propuesta("MOTHER BOARD", "MB PRUEBA B760 S-1700 / 2X USB 3.2 / MICRO ATX", ComponentKind::Other, &vacia), Some(ComponentKind::Motherboard));
        assert_eq!(propuesta("MOUSE", "MOUSE PRUEBA OPTICO ALAMBRICO USB-A", ComponentKind::Other, &vacia), Some(ComponentKind::Mouse));
        assert_eq!(propuesta("VENTILADORES", "ENFRIAMIENTO DE AIRE GAMER PRUEBA HEX50 / DISIPADOR / TDP 220 W", ComponentKind::Other, &vacia), Some(ComponentKind::CoolerAir), "enfriador de un departamento que el clasificador no conocía");
        assert_eq!(propuesta("VENTILADORES", "VENTILADOR PARA PC PRUEBA / 120MM / ARGB", ComponentKind::Other, &vacia), None, "un ventilador de gabinete no es enfriador");
        // …pero nunca a fuente, RAM ni disco, aunque el departamento los dé.
        assert_eq!(propuesta("MEMORIA RAM", "MEMORIA PRUEBA 32GB DDR5", ComponentKind::Other, &vacia), None);
        assert_eq!(propuesta("ENERGIA", "FUENTE DE PODER PRUEBA 500W", ComponentKind::Other, &vacia), None);
        // En COMPONENTES se exige señal de PC para subir.
        assert_eq!(propuesta("COMPONENTES", "GABINETE PARA UPS MODULAR CYBERPOWER", ComponentKind::Other, &vacia), None);
        assert_eq!(propuesta("COMPONENTES", "GABINETE PRUEBA ATX SIN FUENTE DE PODER RGB", ComponentKind::Psu, &vacia), Some(ComponentKind::Case), "gabinete tomado por fuente");
        // No cambia entre tipos, y solo baja el tapete.
        assert_eq!(propuesta("TECLADOS", "TECLADO PRUEBA USB", ComponentKind::KeyboardMouseKit, &vacia), None);
        assert_eq!(propuesta("PERIFERICOS", "MOUSEPAD PRUEBA / MOUSE PAD", ComponentKind::Mouse, &vacia), Some(ComponentKind::Other));
        assert_eq!(propuesta("PERIFERICOS", "KIT TECLADO Y MOUSE MAS MOUSEPAD", ComponentKind::KeyboardMouseKit, &vacia), None, "un kit con tapete no baja");
        // Gabinete ya tipado: solo si cambia la fuente incluida.
        assert_eq!(propuesta("COMPONENTES", "GABINETE PRUEBA ATX SIN FUENTE", ComponentKind::Case, &sin_fuente), None);
        assert_eq!(propuesta("COMPONENTES", "GABINETE PRUEBA MINI TORRE / FUENTE 500W", ComponentKind::Case, &sin_fuente), Some(ComponentKind::Case));
    }
```

**Prueba a añadir en `mod tests` de `store.rs`** (semilla propia, sin tocar `SEED`):
```rust
    /// Semilla para la reclasificación: mismo formato que SEED.
    const SEED_RETYPE: &str = r#"{
        "source_file": "SEED-RETYPE-TEST.xlsx",
        "list_date": "2026-12-04",
        "exchange_rate": "18.52",
        "exchange_rule": "USD→MXP: tipo de cambio redondeado hacia arriba al entero superior",
        "components": [
            {"id": "22222222-2222-4222-8222-222222222201", "sku": "MB-USB-1", "barcode": null,
             "description": "MB PRUEBA B760 S-1700 / 2X USB 3.2 / MICRO ATX",
             "brand": "TEST", "department": "MOTHER BOARD", "kind": "other", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222202", "sku": "MOUSE-1", "barcode": null,
             "description": "MOUSE PRUEBA OPTICO ALAMBRICO USB-A",
             "brand": "TEST", "department": "MOUSE", "kind": "other", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222203", "sku": "PAD-1", "barcode": null,
             "description": "MOUSEPAD PRUEBA VIBE / ALFOMBRILLA MOUSE PAD",
             "brand": "TEST", "department": "PERIFERICOS", "kind": "mouse", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222213", "sku": "COOL-1", "barcode": null,
             "description": "ENFRIAMIENTO DE AIRE GAMER PRUEBA HEX50 / DISIPADOR / TDP 220 W / COMPATIBILIDAD UNIVERSAL AMD - INTEL",
             "brand": "TEST", "department": "VENTILADORES", "kind": "other", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222214", "sku": "FAN-1", "barcode": null,
             "description": "VENTILADOR PARA PC PRUEBA / 120MM / ARGB",
             "brand": "TEST", "department": "VENTILADORES", "kind": "other", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222204", "sku": "USB-1", "barcode": null,
             "description": "MEMORIA PRUEBA 64GB USB TIPO-C",
             "brand": "TEST", "department": "MEMORIA RAM", "kind": "other", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222205", "sku": "UPS-1", "barcode": null,
             "description": "FUENTE DE PODER PRUEBA PARA SWITCH 1110W",
             "brand": "TEST", "department": "ENERGIA", "kind": "other", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222206", "sku": "RACK-1", "barcode": null,
             "description": "GABINETE 19 PRUEBA CON EXTRACTORES DE AIRE, 38U",
             "brand": "TEST", "department": "GABINETES", "kind": "other", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222207", "sku": "GAB-1", "barcode": null,
             "description": "GABINETE PRUEBA MINI TORRE / MICRO ATX, MINI ITX / FUENTE DE PODER ATX 500W INCLUIDA",
             "brand": "TEST", "department": "GABINETES", "kind": "other", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222208", "sku": "GAB-2", "barcode": null,
             "description": "GABINETE PRUEBA ATX SIN FUENTE DE PODER RGB",
             "brand": "TEST", "department": "COMPONENTES", "kind": "psu", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222209", "sku": "GAB-3", "barcode": null,
             "description": "GABINETE PRUEBA MINI TORRE / FUENTE 500W / VENTILADOR RGB",
             "brand": "TEST", "department": "COMPONENTES", "kind": "case", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"includes_psu": false}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222210", "sku": "GAB-4", "barcode": null,
             "description": "GABINETE PRUEBA ATX SIN FUENTE",
             "brand": "TEST", "department": "COMPONENTES", "kind": "case", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"includes_psu": false}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222211", "sku": "GAB-5", "barcode": null,
             "description": "GABINETE PRUEBA MEDIA TORRE / FUENTE 500W",
             "brand": "TEST", "department": "COMPONENTES", "kind": "case", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"includes_psu": false}, "source": "lista"},
            {"id": "22222222-2222-4222-8222-222222222212", "sku": "MB-3", "barcode": null,
             "description": "MB PRUEBA B760 / 2X USB 3.2 / MICRO ATX",
             "brand": "TEST", "department": "MOTHER BOARD", "kind": "motherboard", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"}
        ]
    }"#;

    #[test]
    fn reclassify_promotes_list_products_and_respects_manual_work() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED_RETYPE), dir.clone());

        // Una captura PCH nace con el tipo que eligió el usuario.
        state
            .add_manual_component(NewComponentInput {
                description: "GABINETE CAPTURA MINI TORRE ATX".into(),
                sku: Some("GAB-PCH-1".into()),
                brand: None,
                kind: ComponentKind::Other,
                price_amount: "100".into(),
                price_currency: Currency::Mxp,
                condition: crate::domain::component::Condition::Nuevo,
                specs: crate::domain::component::Specs::default(),
                supplier: Some("pch".into()),
                stock: Some(1),
            })
            .unwrap();
        // El usuario decidió a mano que esta tarjeta madre no es tarjeta madre.
        let mb3 = state.find_by_sku("MB-3").unwrap();
        let mut input = edit_input(&mb3);
        input.kind = ComponentKind::Other;
        state.update_component(mb3.id, input).unwrap();
        // Y corrigió a mano la fuente incluida de un gabinete.
        let gab5 = state.find_by_sku("GAB-5").unwrap();
        let mut input = edit_input(&gab5);
        input.specs.includes_psu = Some(true);
        state.update_component(gab5.id, input).unwrap();

        // Revisar no escribe nada y lista exactamente lo que debe cambiar.
        let vista = state.reclassify_catalog(true).unwrap();
        assert!(!vista.applied);
        let skus: Vec<&str> = vista.changes.iter().map(|c| c.sku.as_str()).collect();
        assert_eq!(skus, vec!["GAB-2", "GAB-5", "GAB-3", "GAB-1", "COOL-1", "MB-USB-1", "MOUSE-1", "PAD-1"]);
        let detalle = |sku: &str| {
            vista.changes.iter().find(|c| c.sku == sku).map(|c| c.detalle.clone())
        };
        assert_eq!(detalle("GAB-2").as_deref(), Some("tipo"));
        assert_eq!(detalle("GAB-3").as_deref(), Some("fuente incluida: sin fuente → 500 W incluida"));
        assert_eq!(state.find_by_sku("MB-USB-1").unwrap().kind, ComponentKind::Other);

        // Aplicar escribe, recarga y conserva el trabajo manual.
        let aplicado = state.reclassify_catalog(false).unwrap();
        assert!(aplicado.applied);
        assert_eq!(aplicado.total, 8);
        assert_eq!(aplicado.changes.len(), 8);

        let tipo = |sku: &str| state.find_by_sku(sku).unwrap().kind;
        assert_eq!(tipo("MB-USB-1"), ComponentKind::Motherboard);
        assert_eq!(state.find_by_sku("MB-USB-1").unwrap().specs.form_factor.as_deref(), Some("MICRO ATX"), "las specs se recalculan al subir");
        assert_eq!(tipo("MOUSE-1"), ComponentKind::Mouse);
        assert_eq!(tipo("PAD-1"), ComponentKind::Other);
        assert_eq!(tipo("COOL-1"), ComponentKind::CoolerAir);
        assert_eq!(tipo("GAB-2"), ComponentKind::Case);
        let gab2 = state.find_by_sku("GAB-2").unwrap();
        assert_eq!((gab2.specs.includes_psu, gab2.specs.wattage), (Some(false), None));
        let gab1 = state.find_by_sku("GAB-1").unwrap();
        assert_eq!((gab1.specs.includes_psu, gab1.specs.psu_watts), (Some(true), Some(500)));
        let gab3 = state.find_by_sku("GAB-3").unwrap();
        assert_eq!((gab3.list_specs.includes_psu, gab3.list_specs.psu_watts), (Some(true), Some(500)));
        // Ni racks, ni fuentes de red, ni memorias USB, ni lo manual.
        for sku in ["USB-1", "UPS-1", "RACK-1", "FAN-1", "GAB-PCH-1", "MB-3"] {
            assert_eq!(tipo(sku), ComponentKind::Other, "{sku}");
        }
        assert_eq!(state.find_by_sku("GAB-4").unwrap().list_specs.includes_psu, Some(false), "lo que ya estaba bien no se toca");
        // La corrección manual de la fuente incluida sigue mandando; lo que no
        // se corrigió (los watts) sí se actualiza.
        let gab5 = state.find_by_sku("GAB-5").unwrap();
        assert!(gab5.overrides.specs.contains_key("includes_psu"));
        assert_eq!((gab5.list_specs.includes_psu, gab5.list_specs.psu_watts), (Some(true), Some(500)));
        assert_eq!((gab5.specs.includes_psu, gab5.specs.psu_watts), (Some(true), Some(500)));

        // Sobrevive a recargar y una segunda pasada no encuentra nada.
        let mut reloaded = AppState::load(Some(SEED_RETYPE), dir.clone());
        assert_eq!(reloaded.find_by_sku("MOUSE-1").unwrap().kind, ComponentKind::Mouse);
        assert_eq!(reloaded.reclassify_catalog(false).unwrap().total, 0);
        let _ = std::fs::remove_dir_all(dir);
    }
```
El orden esperado sale de ordenar por tipo destino, departamento y descripción: los tres gabinetes de `COMPONENTES` antes que el de `GABINETES`, y el enfriador después de todos los gabinetes. Si al implementar sale otro orden, ajustar la aserción al orden real sin quitar ningún SKU ni relajarla.

**Verificación:** `cargo test` (131 passed) y `npm run build`.
**Commit:** `feat: reclasifica el catálogo ya guardado con revisión previa`

---

### Tarea 4 — Ajustes: «Revisar tipos del catálogo» (contrato, vista y mock)

**Archivos:** `src/types.ts`, `src/api.ts`, `src/views/settings.ts`, `src/mock.ts`.

**Cambios:**

1. **`src/types.ts`**, después de `XlsxImportSummary` (L174):
   ```ts
   /** Un producto que la reclasificación cambiaría. */
   export interface RetypeChange {
     id: string;
     sku: string;
     description: string;
     department: string;
     /** Iguales cuando solo cambia la fuente incluida del gabinete. */
     from: Kind;
     to: Kind;
     /** Qué cambia: «tipo», «es un tapete», «fuente incluida: …». */
     detalle: string;
   }

   /** Resultado de revisar (sin escribir) o de aplicar la reclasificación. */
   export interface RetypeReport {
     applied: boolean;
     total: number;
     changes: RetypeChange[];
   }
   ```
2. **`src/api.ts`**: importar `RetypeReport` desde `./types` y, junto a `importCatalogXlsx` (L254):
   ```ts
     /** Vuelve a clasificar los productos de lista. Con dryRun solo devuelve
      *  lo que cambiaría, sin escribir. */
     reclassifyCatalog: (dryRun: boolean) => call<RetypeReport>('reclassify_catalog', { dryRun }),
   ```
3. **`src/views/settings.ts`**, dentro de `sectionListas` (L139-355):
   - Imports (L6 y L9): agregar `RetypeChange, RetypeReport` a la importación de `../types` y `RefreshCw` a la de `../icons`.
   - Antes del `return` (L318):
     ```ts
         // Reclasificación del catálogo: lo que los proveedores mandaron como
         // «otro» y es pieza de equipo. Primero se revisa; nada se escribe sin
         // el botón «Aplicar».
         const retypeMsg = el('p', { class: 'form-error' });
         const retypeZone = el('div');
         const retypeApply = el('button', { class: 'btn btn-primary', hidden: true }, 'Aplicar') as HTMLButtonElement;
         const detalleRetype = (r: RetypeReport): HTMLElement => {
           const porTipo = new Map<string, RetypeChange[]>();
           for (const c of r.changes) {
             const clave = `${c.from}|${c.to}`;
             if (!porTipo.has(clave)) porTipo.set(clave, []);
             porTipo.get(clave)!.push(c);
           }
           return el('details', { class: 'group-details' },
             el('summary', {}, `Detalle (${r.total} cambios)`),
             ...[...porTipo.entries()].map(([clave, lista]) => {
               const [de, a] = clave.split('|');
               // Un gabinete que no cambia de tipo solo actualiza su fuente incluida.
               const titulo = de === a
                 ? `${kindLabel(a)} · fuente incluida: ${lista.length}`
                 : `${kindLabel(de)} → ${kindLabel(a)}: ${lista.length}`;
               return el('div', {},
                 el('p', { class: 'muted small' }, titulo),
                 ...lista.map((c) => el('p', { class: 'muted small' },
                   `${c.sku} · ${c.description} (${c.department})${c.from === c.to ? ` — ${c.detalle}` : ''}`)));
             }));
         };
         const retypeBtn = el('button', { class: 'btn btn-outline' }, icon(RefreshCw), 'Revisar tipos del catálogo');
         retypeBtn.addEventListener('click', async () => {
           retypeMsg.textContent = '';
           retypeApply.hidden = true;
           retypeZone.replaceChildren();
           retypeBtn.disabled = true;
           try {
             const r = await api.reclassifyCatalog(true);
             retypeMsg.className = 'ok-note';
             if (r.total === 0) {
               retypeMsg.textContent = 'Todo en orden: no hay nada que reclasificar.';
               return;
             }
             retypeMsg.textContent = `${r.total} productos cambiarían. Revisa la lista antes de aplicar.`;
             retypeZone.replaceChildren(detalleRetype(r));
             retypeApply.textContent = `Aplicar ${r.total} cambios`;
             retypeApply.hidden = false;
           } catch (e) {
             retypeMsg.className = 'form-error';
             retypeMsg.textContent = String(e);
           } finally {
             retypeBtn.disabled = false;
           }
         });
         retypeApply.addEventListener('click', async () => {
           retypeApply.disabled = true;
           try {
             const r = await api.reclassifyCatalog(false);
             retypeApply.hidden = true;
             retypeMsg.className = 'ok-note';
             retypeMsg.textContent = r.applied ? `Se actualizaron ${r.total} productos.` : 'No había cambios pendientes.';
             if (r.total > 0) retypeZone.replaceChildren(detalleRetype(r));
             // Recarga la lista compartida: los selectores ven los tipos nuevos.
             await onChanged();
           } catch (e) {
             retypeMsg.className = 'form-error';
             retypeMsg.textContent = String(e);
           } finally {
             retypeApply.disabled = false;
           }
         });
     ```
   - En el `return`, después de la tarjeta del JSON (L346-353):
     ```ts
           // Uso puntual: plegado, junto al import de JSON.
           el('details', { class: 'card card-fold' },
             el('summary', {}, 'Avanzado: revisar tipos del catálogo'),
             el('p', { class: 'muted small' },
               'Vuelve a clasificar con las reglas actuales los productos de lista: los que hoy son tipo «otro» ' +
               'y son piezas de equipo (tarjetas madre con «USB» en la descripción, mouse, teclados y enfriadores de ' +
               'departamentos que el clasificador no conocía), los tapetes que figuran como mouse y la fuente ' +
               'incluida de los gabinetes. No toca capturas manuales ni tipos corregidos a mano.'),
             el('div', { class: 'form-actions' }, retypeBtn, retypeApply),
             retypeMsg,
             retypeZone,
           ),
     ```
4. **`src/mock.ts`**, junto a los casos de importación (L1149-1150):
   ```ts
       case 'reclassify_catalog':
         // El mock no clasifica: siempre está al día.
         return { applied: false, total: 0, changes: [] };
   ```

**Verificación:** `cargo test` (131) y `npm run build`. En el navegador con `npx vite`: Ajustes → Listas de precios abre la tarjeta plegada, «Revisar tipos del catálogo» muestra «Todo en orden…» y no aparece el botón «Aplicar».

**Commit:** `feat: «revisar tipos del catálogo» en ajustes, con vista previa antes de aplicar`

---

### Tarea 5 — Cierre: documentación y grafo

**Archivos:** `README.md`, `src/views/settings.ts`.

**Cambios:**

1. Badge de pruebas (`README.md:13`) con el conteo real de `cargo test`.
2. `README.md:99-103` (viñeta «Importar grupos de ensamble»): donde dice «Dentro de memorias y energía, lo que no es de ensamble (USB, flash, UPS…) se importa como tipo «otro»», decir «Dentro de memorias, energía y discos duros, lo que no es de ensamble (USB, flash, UPS, discos externos…) se importa como tipo «otro»; en los demás grupos manda el grupo». Agregar una frase: un tapete del grupo mouse también se importa como «otro».
3. `README.md:218-224` (viñeta «Validación de ensamble»): agregar después una viñeta **Reclasificar el catálogo**: Ajustes → Listas de precios → «Avanzado: revisar tipos del catálogo»; revisa sin escribir, muestra la lista y aplica con un botón; sube de «otro» a pieza de equipo, baja los tapetes, corrige el gabinete tomado por fuente y la fuente incluida de los gabinetes; no toca capturas manuales ni tipos corregidos a mano.
4. `src/views/settings.ts:236` (ayuda de «Grupos a importar»): mismo ajuste, y quitar el «nunca en ensambles», que ya no es cierto desde los extras: «Dentro de memorias, energía y discos duros, lo que no es de ensamble (USB, flash, UPS, discos externos…) se importa como tipo «otro»: vendible en venta individual y como extra; en los demás grupos manda el grupo. Las promociones aplican como precio efectivo y quedan registradas.»
5. `graphify update .` (está en `.gitignore`, no se versiona).

**Verificación final:**
```bash
cd src-tauri && cargo test
cd .. && npm run build
git status
graphify update .
```
**Commit:** `docs: documenta la clasificación del catálogo y la reclasificación`

---

## 4. Checklist de smoke de escritorio (para el usuario)

Una vez terminadas las 5 tareas, en `npm run tauri dev`:

1. **Revisar:** Ajustes → Listas de precios → desplegar «Avanzado: revisar tipos del catálogo» → «Revisar tipos del catálogo». Debe aparecer la lista antes de escribir nada. Según la lectura del 4 de diciembre rondará **los 800 cambios**: 361 software, 137 mouse, 69 teclados, 60 kits de teclado y mouse, 62 gabinetes, 46 tarjetas madre, 31 monitores, 5 tarjetas de video y 21 enfriadores de procesador que suben de «otro»; 1 gabinete hoy tipado como fuente de poder; 3 gabinetes con la fuente incluida mal leída; y 2 tapetes que hoy figuran como mouse. `PRIME B760M-A AX6 II` y `BR-942041` no aparecen en la lista: ya llevan el tipo corregido a mano.
2. **Lo que no debe aparecer en la lista:** racks (`GABINETE 19 … 38U`), fuentes para switch, memorias USB, RAM o discos de servidor, NAS, audífonos.
3. **Aplicar:** el botón dice «Aplicar N cambios»; al pulsarlo se recarga el catálogo y los selectores de Ensamble muestran los tipos nuevos sin reiniciar.
4. **La tarjeta que motivó todo:** buscar `PRIME B760M-A` en Catálogo: ya es «Tarjeta madre» y aparece en el selector de tarjeta madre con la oferta de PCH (90 USD, 100 piezas). Su socket viene vacío porque la lista dice `S-1700` y el extractor no conoce esa forma: si quieres la validación de socket, cámbialo a mano con el botón de editar (Socket → `LGA1700`).
5. **Gabinetes:** `GABINETE ACTECK FUJI GC470` y `GABINETE ACTECK PERFORMANCE II GI215` muestran «PSU 500W incluida», y `GABINETE GAMER YAGUARET YAMATO` deja de aparecer en el selector de fuentes y aparece en el de gabinetes con «sin PSU».
6. **Repetir:** volver a «Revisar» da «Todo en orden…».
7. **Lo manual intacto:** un producto al que le hayas corregido el tipo a mano no cambia, ni las capturas manuales o PCH.
8. **Importar de nuevo:** tras una carga de CVA, una tarjeta madre nueva con «USB» en la descripción nace como tarjeta madre (antes nacía «otro»); una memoria USB y un UPS siguen naciendo «otro».
9. **Sin regresiones:** un ensamble con un gabinete «sin fuente» sigue exigiendo fuente de poder; los extras de hoy siguen funcionando.
10. **Enfriadores:** `BR-942058` (el otro Heliux Pro Hex50) aparece en el selector de enfriamiento por aire y `OEL240` en el de enfriamiento líquido; los kits de 3 ventiladores y los ventiladores de gabinete siguen en «otro».

---

## 5. Hallazgos fuera de alcance (no tocar en este plan)

Quedan anotados para una decisión posterior:

- El extractor de socket no reconoce la forma de CVA para Intel (`S-1700`, `S-1851`, `S-1200`): esas tarjetas madre y procesadores quedan sin socket y la validación de socket no los revisa.
- Las tarjetas madre no extraen el DDR de la descripción, así que la validación de DDR no dispara con ellas.
- El departamento `REDES` clasifica todo (574 productos en la base del usuario) como tarjeta de expansión.
- Almacenamiento: `DISCO DURO` asigna `Hdd` a todo lo del grupo, incluidos los SSD de CVA.
- Un producto capturado a mano como «otro» antes de que la lista trajera su SKU no deja marca de corrección; la reclasificación lo tratará como producto de lista. La lista de revisión antes de aplicar es la salvaguarda.
