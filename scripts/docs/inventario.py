#!/usr/bin/env python3
"""Inventario mecánico del código.

Extrae del fuente, SIN interpretarlo, lo que después se documenta a mano en
`docs/tecnica/`: comandos Tauri, pruebas, tablas, índices, llaves de ajustes,
direcciones de red, vistas y archivos. Escribe
`docs/tecnica/anexos/inventario.md`, que `npm run docs:build` regenera siempre.

    python3 scripts/docs/inventario.py                        # inventario.md
    python3 scripts/docs/inventario.py --esqueleto comandos    # bloques [[CONTRATO]]
    python3 scripts/docs/inventario.py --esqueleto pruebas     # bloques [[PRUEBA]]

Los esqueletos sirven para armar la especificación de APIs y los casos de
prueba: traen lo mecánico ya puesto y el resto se escribe a mano.

Si el fuente cambia de forma, sale con 1 y nombra qué no cuadró. Los conteos
de abajo son la huella de `db55f5c`:

- Comandos: 77. El plan de documentación decía 78, pero contó también la
  mención del atributo en el comentario de cabecera de `commands.rs` (línea 4).
  Los 77 declarados son los 77 registrados en `lib.rs`.
- Pruebas: 232 (231 aprueban y 1 se ignora).
- Tablas: 18 vigentes. Con sufijo `_v` se crearon 7, no 6: el plan no contó
  `products_v4`.

Biblioteca estándar nada más. Se corre desde la raíz del repositorio.
"""

from __future__ import annotations

import argparse
import re
import sys
from collections import OrderedDict
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
DIR_RS = RAIZ / "src-tauri" / "src"
DIR_TS = RAIZ / "src"
DIR_SCRIPTS = RAIZ / "scripts"
SALIDA = RAIZ / "docs" / "tecnica" / "anexos" / "inventario.md"

COMANDOS_ESPERADOS = 77
PRUEBAS_ESPERADAS = 232
TABLAS_ESPERADAS = 18
TABLAS_V_ESPERADAS = 7
EXTENSIONES_FUENTE = {".rs": DIR_RS, ".ts": DIR_TS, ".css": DIR_TS, ".html": DIR_TS,
                      ".py": DIR_SCRIPTS}


class InventarioError(Exception):
    """El fuente no casa con el patrón: nada se omite en silencio."""


# ---------------------------------------------------------------------
# Lectura del fuente
# ---------------------------------------------------------------------

def leer(ruta: Path) -> str:
    return ruta.read_text(encoding="utf-8")


def archivos_rs() -> list[Path]:
    return sorted(DIR_RS.rglob("*.rs"))


def sin_pruebas_rs(texto: str, ruta: Path) -> str:
    """El mismo texto con los ítems `#[cfg(test)]` en blanco (conserva líneas)."""
    lineas = texto.split("\n")
    i, n = 0, len(lineas)
    while i < n:
        if lineas[i].strip() != "#[cfg(test)]":
            i += 1
            continue
        j = i + 1
        while j < n and lineas[j].strip().startswith("#["):
            j += 1
        if j >= n:
            raise InventarioError(f"{ruta}:{i + 1}: #[cfg(test)] sin ítem")
        primero = lineas[j].strip()
        fin = j
        if re.match(r"(?:pub(?:\([^)]*\))?\s+)?(?:mod\s+\w+\s*\{|(?:async\s+)?fn\s)", primero):
            while fin < n and lineas[fin] != "}":
                fin += 1
        elif 'r"' in primero:
            while fin < n and not re.search(r'"#?;', lineas[fin]):
                fin += 1
        else:
            while fin < n and not lineas[fin].rstrip().endswith((";", "}")):
                fin += 1
        if fin >= n:
            raise InventarioError(f"{ruta}:{i + 1}: no se encuentra el final del ítem de prueba")
        for k in range(i, fin + 1):
            lineas[k] = ""
        i = fin + 1
    return "\n".join(lineas)


def fin_de_cadena(texto: str, i: int, comilla: str) -> int:
    j, n = i + 1, len(texto)
    while j < n:
        c = texto[j]
        if c == "\\":
            j += 2
            continue
        if c == comilla:
            return j + 1
        if c == "\n" and comilla != "`":
            return j  # cadena sin cerrar: se corta en la línea
        j += 1
    return n


def sin_comentarios(texto: str, rust: bool) -> str:
    """Comentarios en blanco; las cadenas se respetan (conserva líneas)."""
    out: list[str] = []
    i, n = 0, len(texto)
    while i < n:
        c = texto[i]
        nxt = texto[i + 1] if i + 1 < n else ""
        if c == "/" and nxt == "/":
            j = texto.find("\n", i)
            j = n if j == -1 else j
            out.append(" " * (j - i))
            i = j
        elif c == "/" and nxt == "*":
            j = texto.find("*/", i + 2)
            j = n if j == -1 else j + 2
            out.append(re.sub(r"[^\n]", " ", texto[i:j]))
            i = j
        elif rust and c == "r" and nxt in "\"#" and (i == 0 or not (texto[i - 1].isalnum() or texto[i - 1] == "_")):
            k, hashes = i + 1, 0
            while texto[k:k + 1] == "#":
                hashes += 1
                k += 1
            j = texto.find('"' + "#" * hashes, k + 1)
            j = n if j == -1 else j + 1 + hashes
            out.append(texto[i:j])
            i = j
        elif c == '"' or (not rust and c in "'`"):
            j = fin_de_cadena(texto, i, c)
            out.append(texto[i:j])
            i = j
        elif rust and c == "'":
            m = re.match(r"'(\\.|\\u\{[0-9a-fA-F]+\}|[^\\'])'", texto[i:])
            if m:
                out.append(texto[i:i + m.end()])
                i += m.end()
            else:
                out.append(c)  # tiempo de vida
                i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


def funciones_rs(texto: str) -> dict[str, tuple[int, str]]:
    """Funciones de primer nivel: nombre → (línea inicial, cuerpo)."""
    out: dict[str, tuple[int, str]] = {}
    lineas = texto.split("\n")
    i = 0
    while i < len(lineas):
        m = re.match(r"^(?:pub(?:\([^)]*\))?\s+)?fn\s+(\w+)\s*[<(]", lineas[i])
        if m:
            j = i
            while j < len(lineas) and lineas[j] != "}":
                j += 1
            out[m.group(1)] = (i + 1, "\n".join(lineas[i:j + 1]))
            i = j + 1
        else:
            i += 1
    return out


def funcion_que_contiene(lineas: list[str], numero: int) -> str:
    RE_FN = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)")
    for k in range(numero - 1, -1, -1):
        m = RE_FN.match(lineas[k])
        if m:
            return m.group(1) + "()"
    return "(primer nivel)"


# ---------------------------------------------------------------------
# Comandos Tauri
# ---------------------------------------------------------------------

RE_COMANDO = re.compile(r"^#\[tauri::command(?:\((\w+)\))?\]\s*$")
RE_FN_COMANDO = re.compile(r"^pub(?:\(crate\))?\s+(async\s+)?fn\s+(\w+)\s*(?:<[^>]*>)?\s*\(")
RE_PARAMETRO = re.compile(r"^(?:#\[[^\]]*\]\s*)*(?:mut\s+)?(\w+)\s*:\s*(.+)$", re.S)


def partir_nivel0(texto: str, abre: str = "(", cierra: str = ")") -> list[str]:
    partes, prof, actual = [], 0, []
    for ch in texto:
        if ch == abre:
            prof += 1
        elif ch == cierra:
            prof -= 1
        if ch == "," and prof == 0:
            partes.append("".join(actual))
            actual = []
        else:
            actual.append(ch)
    partes.append("".join(actual))
    return [p.strip() for p in partes if p.strip()]


def partir_argumentos(texto: str) -> list[str]:
    """Argumentos de una firma de Rust por comas de nivel superior ((), [], <>)."""
    partes, prof, actual = [], 0, []
    for k, ch in enumerate(texto):
        if ch in "([<":
            prof += 1
        elif ch in ")]" or (ch == ">" and (k == 0 or texto[k - 1] != "-")):
            prof -= 1
        if ch == "," and prof == 0:
            partes.append("".join(actual))
            actual = []
        else:
            actual.append(ch)
    partes.append("".join(actual))
    return [p.strip() for p in partes if p.strip()]


def cerrar_parentesis(texto: str, i: int) -> int:
    """Índice del `)` que cierra el `(` en `i` (cadenas y comentarios aparte)."""
    prof, n = 0, len(texto)
    while i < n:
        c = texto[i]
        if c == '"':
            i = fin_de_cadena(texto, i, '"')
            continue
        if c == "(":
            prof += 1
        elif c == ")":
            prof -= 1
            if prof == 0:
                return i
        i += 1
    return -1


def metodo_api(api: str, posicion: int) -> str:
    """Nombre del método del objeto `api` (en `src/api.ts`) declarado más arriba."""
    objeto = api.index("export const api = {")
    if posicion < objeto:
        return "?"
    for linea in reversed(api[objeto:posicion + 1].split("\n")):
        m = re.match(r"  (\w+):", linea)
        if m:
            return m.group(1)
    return "?"


def comandos() -> list[dict]:
    declarados: list[dict] = []
    total_atributos = 0
    for ruta in archivos_rs():
        bruto = leer(ruta)
        texto = sin_pruebas_rs(bruto, ruta)
        lineas = texto.split("\n")
        for i, linea in enumerate(lineas):
            m = RE_COMANDO.match(linea)
            if not m:
                continue
            total_atributos += 1
            j = i + 1
            while j < len(lineas) and lineas[j].strip().startswith("#["):
                j += 1
            fm = RE_FN_COMANDO.match(lineas[j]) if j < len(lineas) else None
            if not fm:
                raise InventarioError(
                    f"{ruta.relative_to(RAIZ)}:{i + 1}: #[tauri::command] sin `pub fn` justo después")
            inicio_parametros = len("\n".join(lineas[:j])) + 1 + fm.end() - 1
            fin = cerrar_parentesis(texto, inicio_parametros)
            if fin == -1:
                raise InventarioError(f"{ruta.relative_to(RAIZ)}:{j + 1}: no cierra la lista de argumentos")
            resto = texto[fin + 1:]
            rm = re.match(r"\s*->\s*", resto)
            if rm:
                llave = resto.find("{", rm.end())
                devuelve = re.sub(r"\s+", " ", resto[rm.end():llave]).strip()
            else:
                devuelve = "()"
            argumentos = []
            for parte in partir_argumentos(texto[inicio_parametros + 1:fin]):
                pm = RE_PARAMETRO.match(parte)
                if not pm:
                    raise InventarioError(f"{ruta.relative_to(RAIZ)}:{j + 1}: argumento «{parte}» sin casar")
                argumentos.append({"nombre": pm.group(1), "tipo": re.sub(r"\s+", " ", pm.group(2)).strip()})
            # Comentario de documentación inmediatamente arriba (saltando atributos).
            k = i - 1
            while k >= 0 and lineas[k].strip().startswith("#["):
                k -= 1
            docs: list[str] = []
            while k >= 0 and lineas[k].strip().startswith("///"):
                docs.insert(0, lineas[k].strip()[3:].strip())
                k -= 1
            declarados.append({
                "nombre": fm.group(2),
                "archivo": ruta.relative_to(RAIZ).as_posix(),
                "linea": i + 1,
                "linea_fn": j + 1,
                "asincrono": (m.group(1) or "") == "async",
                "argumentos": argumentos,
                "devuelve": devuelve,
                "toma_estado": any("State<" in a["tipo"] for a in argumentos),
                "doc": " ".join(docs),
            })
    if total_atributos != len(declarados):
        raise InventarioError(f"atributos #[tauri::command] en el fuente: {total_atributos}; comandos parseados: {len(declarados)}")
    if len(declarados) != COMANDOS_ESPERADOS:
        raise InventarioError(f"comandos encontrados: {len(declarados)} (se esperaban {COMANDOS_ESPERADOS})")
    for num, c in enumerate(declarados, 1):
        c["uid"] = f"API-{num:03d}"
    registro = leer(DIR_RS / "lib.rs")
    for c in declarados:
        m = re.search(rf"commands::{c['nombre']},", registro)
        c["registrado"] = m is not None
    api = leer(DIR_TS / "api.ts")
    for c in declarados:
        c["api_ts"] = None
        c["metodo_api"] = "—"
        for m in re.finditer(rf"'{c['nombre']}'", api):
            c["api_ts"] = api.count("\n", 0, m.start()) + 1
            c["metodo_api"] = metodo_api(api, m.start())
            break
    llamadores: dict[str, list[str]] = {}
    for ruta in sorted(DIR_TS.rglob("*.ts")):
        if ruta.name in {"api.ts", "mock.ts"}:
            continue
        texto = leer(ruta)
        for c in declarados:
            if c["metodo_api"] != "—" and re.search(rf"\bapi\.{c['metodo_api']}\b", texto):
                llamadores.setdefault(c["nombre"], []).append(ruta.name)
    for c in declarados:
        c["llamadores"] = llamadores.get(c["nombre"], [])
    return declarados


# ---------------------------------------------------------------------
# Pruebas
# ---------------------------------------------------------------------

def pruebas() -> list[dict]:
    out: list[dict] = []
    for ruta in archivos_rs():
        lineas = leer(ruta).split("\n")
        for i, linea in enumerate(lineas):
            if linea.strip() != "#[test]":
                continue
            j, ignorada = i + 1, False
            while j < len(lineas):
                s = lineas[j].strip()
                if s == "#[ignore]":
                    ignorada = True
                if not (s.startswith("#[") or s.startswith("///") or s == ""):
                    break
                j += 1
            fm = re.match(r"\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)", lineas[j] if j < len(lineas) else "")
            if not fm:
                raise InventarioError(f"{ruta.relative_to(RAIZ)}:{i + 1}: #[test] sin función")
            out.append({
                "archivo": ruta.relative_to(RAIZ).as_posix(),
                "nombre": fm.group(1),
                "linea": j + 1,
                "ignorada": ignorada,
            })
    if len(out) != PRUEBAS_ESPERADAS:
        raise InventarioError(f"pruebas encontradas: {len(out)} (se esperaban {PRUEBAS_ESPERADAS})")
    return out


# ---------------------------------------------------------------------
# Tablas e índices
# ---------------------------------------------------------------------

RE_CREATE = re.compile(r"CREATE\s+TABLE\s+(?:IF\s+NOT\s+EXISTS\s+)?(\w+)\s*\(")
RE_DROP = re.compile(r"DROP\s+TABLE\s+(?:IF\s+EXISTS\s+)?(\w+)")
RE_RENAME = re.compile(r"ALTER\s+TABLE\s+(\w+)\s+RENAME\s+TO\s+(\w+)")
RE_ADDCOL = re.compile(r"ALTER\s+TABLE\s+(\w+)\s+ADD\s+COLUMN\s+(\w+)\s+([^;\"]+)[;\"]")
RE_INDICE = re.compile(
    r"CREATE\s+(UNIQUE\s+)?INDEX\s+(?:IF\s+NOT\s+EXISTS\s+)?(\w+)\s+ON\s+(\w+)\s*\(([^)]*)\)\s*(WHERE\s+[^;\"']+)?", re.S)
RESTRICCIONES = {"PRIMARY", "NOT", "UNIQUE", "DEFAULT", "REFERENCES", "CHECK", "COLLATE", "GENERATED", "CONSTRAINT"}
RE_RESTRICCION_TABLA = re.compile(r"\s*(?:PRIMARY\s+KEY|FOREIGN\s+KEY|UNIQUE|CHECK|CONSTRAINT)\b", re.I)
REFERENCES = re.compile(r"REFERENCES\s+(\w+)\s*\(([^)]*)\)", re.I)


def columna_de(definition: str) -> dict | None:
    """Una definición de columna de SQL; `None` si es una restricción de tabla."""
    tokens = definition.replace("\n", " ").split()
    if RE_RESTRICCION_TABLA.match(definition):
        return None  # restricción de tabla
    nombre, k, tipo = tokens[0], 1, []
    while k < len(tokens) and tokens[k].upper() not in RESTRICCIONES:
        tipo.append(tokens[k])
        k += 1
    resto = " ".join(tokens[k:]).strip()
    mayus = resto.upper()
    defecto = re.search(r"DEFAULT\s+(.+?)(?=\s+(?:NOT\s+NULL|PRIMARY\s+KEY|UNIQUE|REFERENCES)\b|$)",
                        resto, re.I | re.S)
    referencia = REFERENCES.search(resto)
    return {
        "nombre": nombre,
        "tipo": " ".join(tipo),
        "pk": "PRIMARY KEY" in mayus,
        "unica": bool(re.search(r"\bUNIQUE\b", resto, re.I)),
        "nulo": "NOT NULL" in mayus or "PRIMARY KEY" in mayus,
        "defecto": re.sub(r"\s+", " ", defecto.group(1)).strip() if defecto else "",
        "fk": f"{referencia.group(1)}({referencia.group(2)})" if referencia else "",
        "alter": None,
    }


def tablas() -> dict:
    ruta = DIR_RS / "db.rs"
    texto = leer(ruta)
    funcs = funciones_rs(texto)
    orden = ["create_v1"] + re.findall(r"(migrate_v\d+_\w+)\(conn\)\?;", funcs["migrate_to"][1])
    actuales: OrderedDict[str, dict] = OrderedDict()
    historial: list[dict] = []
    creadas: list[dict] = []
    version_de = {nombre: (idx + 1) for idx, nombre in enumerate(orden)}
    for fn in orden:
        base, cuerpo = funcs[fn]
        eventos = []
        for regex in (RE_CREATE, RE_DROP, RE_RENAME, RE_ADDCOL):
            for m in regex.finditer(cuerpo):
                eventos.append((m.start(), regex, m))
        for _, regex, m in sorted(eventos, key=lambda e: e[0]):
            linea = base + cuerpo.count("\n", 0, m.start())
            if regex is RE_CREATE:
                fin = re.search(r"\)\s*;", cuerpo[m.end():])
                if not fin:
                    raise InventarioError(f"db.rs:{linea}: CREATE TABLE {m.group(1)} sin cierre")
                columnas_texto = cuerpo[m.end():m.end() + fin.start()]
                columnas = []
                for parte in partir_nivel0(columnas_texto):
                    col = columna_de(parte)
                    if col:
                        columnas.append(col)
                    elif re.match(r"PRIMARY\s+KEY", parte, re.I):
                        for c in parte.split("(", 1)[1].rstrip(")").split(","):
                            c = c.strip()
                            for col in columnas:
                                if col["nombre"] == c:
                                    col["pk"], col["nulo"] = True, True
                    elif re.match(r"FOREIGN\s+KEY", parte, re.I):
                        propias = parte.split("(", 1)[1].split(")", 1)[0].split(",")
                        ref = REFERENCES.search(parte)
                        for propia in propias:
                            for col in columnas:
                                if col["nombre"] == propia.strip() and ref:
                                    col["fk"] = f"{ref.group(1)}({ref.group(2)})"
                    elif re.match(r"UNIQUE", parte, re.I):
                        for c in parte.split("(", 1)[1].rstrip(")").split(","):
                            for col in columnas:
                                if col["nombre"] == c.strip():
                                    col["unica"] = True
                def_ = {
                    "nombre": m.group(1), "creada_como": m.group(1), "fn": fn, "version": version_de[fn],
                    "linea": linea, "linea_fin": base + cuerpo.count("\n", 0, m.end() + fin.end()),
                    "columnas": columnas, "destino": "vigente", "renombrada_a": None, "renombres": [],
                }
                creadas.append(def_)
                if m.group(1) in actuales:
                    antigua = actuales.pop(m.group(1))
                    antigua["destino"] = "recreada después"
                    historial.append(antigua)
                actuales[m.group(1)] = def_
            elif regex is RE_DROP:
                if m.group(1) not in actuales:
                    raise InventarioError(f"db.rs:{linea}: DROP TABLE de una tabla sin crear: {m.group(1)}")
                vieja = actuales.pop(m.group(1))
                vieja["destino"] = "se borra"
                historial.append(vieja)
            elif regex is RE_RENAME:
                de, a = m.group(1), m.group(2)
                if de not in actuales:
                    raise InventarioError(f"db.rs:{linea}: renombra una tabla sin crear: {de}")
                d = actuales.pop(de)
                d["renombres"].append(f"{de} → {a} (db.rs:{linea})")
                d["nombre"] = a
                if a in actuales:
                    antigua = actuales.pop(a)
                    antigua["destino"] = "desplazada por un renombre"
                    historial.append(antigua)
                actuales[a] = d
            else:
                tabla, nombre, tipo = m.group(1), m.group(2), m.group(3).strip()
                if tabla not in actuales:
                    raise InventarioError(f"db.rs:{linea}: ADD COLUMN sobre una tabla sin crear: {tabla}")
                col = columna_de(f"{nombre} {tipo}")
                if not col:
                    raise InventarioError(f"db.rs:{linea}: ADD COLUMN sin casar")
                col["alter"] = linea
                actuales[tabla]["columnas"].append(col)
    if len(actuales) != TABLAS_ESPERADAS:
        raise InventarioError(f"tablas vigentes: {len(actuales)} (se esperaban {TABLAS_ESPERADAS})")
    con_v = [d for d in creadas if re.search(r"_v\d+$", d["creada_como"])]
    if len(con_v) != TABLAS_V_ESPERADAS:
        raise InventarioError(f"tablas creadas con sufijo _v: {len(con_v)} (se esperaban {TABLAS_V_ESPERADAS})")

    indices: OrderedDict[str, dict] = OrderedDict()
    for m in RE_INDICE.finditer(texto):
        linea = texto.count("\n", 0, m.start()) + 1
        nombre = m.group(2)
        if nombre not in indices:
            indices[nombre] = {
                "nombre": nombre, "tabla": m.group(3),
                "columnas": ", ".join(c.strip() for c in m.group(4).replace("\n", " ").split(",")),
                "unico": bool(m.group(1)), "parcial": " ".join(m.group(5).split()) if m.group(5) else "",
                "lineas": [],
            }
        indices[nombre]["lineas"].append(f"db.rs:{linea}")
    return {"vigentes": list(actuales.values()), "historial": historial, "creadas": creadas, "indices": list(indices.values())}


# ---------------------------------------------------------------------
# Ajustes, direcciones de red, vistas y archivos
# ---------------------------------------------------------------------

def ajustes() -> list[dict]:
    """Llaves de `settings`: constantes KEY_* / SETTING_* y literales, con sus usos."""
    textos = [(ruta, sin_pruebas_rs(leer(ruta), ruta)) for ruta in archivos_rs()]
    out: dict[str, dict] = OrderedDict()
    for ruta, texto in textos:
        lineas = texto.split("\n")
        for i, linea in enumerate(lineas):
            cm = re.match(r'^pub const ((?:KEY|SETTING)_\w+):\s*&str\s*=\s*"([^"]+)";', linea)
            lm = re.search(r'\b(?:get|set)_setting\(\s*[^,]+,\s*"([^"]+)"', linea)
            clave = cm.group(2) if cm else (lm.group(1) if lm else None)
            if clave is None:
                continue
            entrada = out.setdefault(clave, {"clave": clave, "constante": None, "doc": "", "lugares": []})
            rel = ruta.relative_to(RAIZ).as_posix()
            if cm:
                entrada["constante"] = cm.group(1)
                # Comentario justo arriba de la constante (de documento o normal).
                k = i - 1
                while k >= 0 and lineas[k].strip().startswith("#["):
                    k -= 1
                docs = []
                while k >= 0 and re.match(r"\s*//[/!]?", lineas[k]):
                    docs.insert(0, re.sub(r"^\s*//[/!]?\s?", "", lineas[k]).strip())
                    k -= 1
                entrada["doc"] = " ".join(d for d in docs if d)
                entrada["lugares"].append(f"{rel}:{i + 1} · constante")
            else:
                entrada["lugares"].append(f"{rel}:{i + 1} · {funcion_que_contiene(lineas, i)}")
    for entrada in out.values():
        if not entrada["constante"]:
            continue
        for ruta, texto in textos:
            lineas = texto.split("\n")
            for i, linea in enumerate(lineas):
                if "pub const" in linea or not re.search(rf"\b{entrada['constante']}\b", linea):
                    continue
                entrada["lugares"].append(
                    f"{ruta.relative_to(RAIZ).as_posix()}:{i + 1} · {funcion_que_contiene(lineas, i)}")
    return list(out.values())


def direcciones() -> list[dict]:
    out = []
    rutas = sorted(list(DIR_RS.rglob("*.rs")) + [p for p in DIR_TS.rglob("*") if p.suffix in {".ts", ".css", ".html"}])
    for ruta in rutas:
        bruto = leer(ruta)
        rust = ruta.suffix == ".rs"
        texto = sin_comentarios(sin_pruebas_rs(bruto, ruta) if rust else bruto, rust)
        for m in re.finditer(r"https?://[^\s\"'<>`)\\]+", texto):
            out.append({
                "url": m.group(0),
                "donde": f"{ruta.relative_to(RAIZ).as_posix()}:{texto.count(chr(10), 0, m.start()) + 1}",
            })
    return out


def vistas() -> list[dict]:
    out = []
    rutas = sorted((DIR_TS / "views").rglob("*.ts")) + [DIR_TS / "main.ts"]
    for ruta in rutas:
        lineas = leer(ruta).split("\n")
        for i, linea in enumerate(lineas):
            m = re.match(r"^export function (create\w+View)\(", linea)
            if not m:
                continue
            j = i
            while j < len(lineas) and lineas[j] != "}":
                j += 1
            out.append({
                "funcion": m.group(1),
                "donde": f"{ruta.relative_to(RAIZ).as_posix()}:{i + 1}-{j + 1}",
            })
    return out


def archivos_fuente() -> list[dict]:
    out = []
    for ext, directorio in EXTENSIONES_FUENTE.items():
        for ruta in sorted(directorio.rglob(f"*{ext}")):
            if "node_modules" in ruta.parts:
                continue
            out.append({
                "archivo": ruta.relative_to(RAIZ).as_posix(),
                "lineas": len(leer(ruta).splitlines()),
            })
    return sorted(out, key=lambda a: a["archivo"])


# ---------------------------------------------------------------------
# Markdown
# ---------------------------------------------------------------------

def celda(texto: str) -> str:
    return str(texto).replace("|", "\\|").replace("\n", " ")


def tabla_de(encabezados: list[str], filas: list[list]) -> list[str]:
    out = ["| " + " | ".join(encabezados) + " |", "|" + "---|" * len(encabezados)]
    out += ["| " + " | ".join(celda(c) for c in fila) + " |" for fila in filas]
    return out


def recolectar() -> dict:
    cmds = comandos()
    prs = pruebas()
    tab = tablas()
    return {
        "comandos": cmds, "pruebas": prs, "tablas": tab, "ajustes": ajustes(),
        "direcciones": direcciones(), "vistas": vistas(), "archivos": archivos_fuente(),
    }


def conteos(datos: dict) -> "OrderedDict[str, str]":
    """Resumen del inventario; el verificador lo compara con lo ya generado."""
    ignoradas = sum(1 for p in datos["pruebas"] if p["ignorada"])
    return OrderedDict([
        ("Comandos Tauri", str(len(datos["comandos"]))),
        ("Pruebas `#[test]`", f"{len(datos['pruebas'])} ({ignoradas} ignorada{'s' if ignoradas != 1 else ''})"),
        ("Tablas vigentes", str(len(datos["tablas"]["vigentes"]))),
        ("Tablas creadas con sufijo `_v`", str(sum(1 for d in datos["tablas"]["creadas"] if re.search(r"_v\d+$", d["creada_como"])))),
        ("Índices", str(len(datos["tablas"]["indices"]))),
        ("Llaves de ajustes", str(len(datos["ajustes"]))),
        ("Direcciones de red en el fuente", str(len(datos["direcciones"]))),
        ("Vistas `create…View`", str(len(datos["vistas"]))),
        ("Archivos fuente", str(len(datos["archivos"]))),
        ("Líneas de fuente", str(sum(a["lineas"] for a in datos["archivos"]))),
    ])


def render(datos: dict) -> str:
    cmds, prs, tab = datos["comandos"], datos["pruebas"], datos["tablas"]
    subtotales: OrderedDict[str, dict] = OrderedDict()
    for p in prs:
        s = subtotales.setdefault(p["archivo"], {"total": 0, "ignoradas": 0})
        s["total"] += 1
        s["ignoradas"] += p["ignorada"]
    ignoradas = sum(s["ignoradas"] for s in subtotales.values())

    lineas = [
        "Generado por `scripts/docs/inventario.py`. No editar.",
        "",
        "Lo que el script encontró en el fuente, sin interpretarlo. Es el listado contra el que se compara la documentación escrita a mano: si aquí hay un comando, una tabla o una prueba sin nodo en `docs/tecnica/`, falta documentarlo.",
        "",
        "## Conteos",
        "",
    ]
    lineas += tabla_de(["Qué", "Conteo"], [[nombre, valor] for nombre, valor in conteos(datos).items()])

    lineas += ["", "## Comandos Tauri", "",
               "Todos en `commands.rs`, todos con `#[tauri::command(async)]`, en el orden del archivo. Los argumentos van con su nombre y tipo de Rust; desde JavaScript Tauri los espera en camelCase (el inventario hace la conversión). «Estado» dice si el comando recibe el estado compartido (el candado); los cinco que no, son puros.", ""]
    filas = []
    for c in cmds:
        args = "; ".join(f"{a['nombre']}: {a['tipo']}" for a in c["argumentos"] if a["nombre"] != "state")
        filas.append([
            c["uid"], f"`{c['nombre']}`", f"{c['archivo']}:{c['linea']}",
            "sí" if c["asincrono"] else "no",
            celda(args) or "—", f"`{c['devuelve']}`",
            "sí" if c["toma_estado"] else "no (puro)",
            "sí" if c["registrado"] else "**NO**",
            f"`src/api.ts:{c['api_ts']}`" if c["api_ts"] else "—",
            ", ".join(sorted(set(c["llamadores"]))) or "—",
        ])
    lineas += tabla_de(["UID", "Nombre", "Declaración", "Asíncrono", "Argumentos (sin el estado)", "Devuelve", "Estado", "Registrado en `lib.rs`", "Método en `src/api.ts`", "Lo llaman"], filas)

    lineas += ["", "## Pruebas", "",
               f"Pruebas `#[test]` de `src-tauri/src/`, por archivo y en el orden en que aparecen. Subtotal por archivo al final de cada grupo.", ""]
    lineas += tabla_de(["Archivo", "Pruebas", "Ignoradas"],
                       [[f"`{archivo}`", s["total"], s["ignoradas"] or "—"] for archivo, s in subtotales.items()])
    lineas += ["", "| Archivo | Línea | Prueba | Ignorada |", "|---|---|---|---|"]
    lineas += [f"| `{p['archivo']}` | {p['linea']} | `{p['nombre']}` | {'sí' if p['ignorada'] else ''} |" for p in prs]

    lineas += ["", "## Tablas", "",
               "Las sentencias `CREATE TABLE` de `db.rs`, en el orden en que las corre `migrate_to`. Las que se recrean dejan de contar; las vigentes son las que quedan al terminar la migración 15. Las referencias se escriben como están en su `CREATE`: las que apuntan a una tabla `_v` apuntan hoy a la tabla con su nombre final.", ""]
    filas = []
    for d in tab["creadas"]:
        destino = f"vigente como `{d['nombre']}`" if d["destino"] == "vigente" else d["destino"]
        if d["renombres"]:
            destino += " · " + "; ".join(d["renombres"])
        filas.append([f"`{d['creada_como']}`", f"v{d['version']} (`{d['fn']}`)", f"`db.rs:{d['linea']}-{d['linea_fin']}`", destino])
    lineas += tabla_de(["Tabla al crearse", "Migración", "Líneas del `CREATE TABLE`", "Qué fue de ella"], filas)

    lineas += ["", "### Columnas de las tablas vigentes", "",
               "Tipo tal como está en el `CREATE TABLE`; `(+L)` es una columna agregada después con `ALTER TABLE … ADD COLUMN` en esa línea de `db.rs`.", ""]
    lineas += tabla_de(["Tabla", "Columna", "Tipo", "Clave", "Nulo", "Defecto", "Referencia", "Origen"], [
        [f"`{t['nombre']}`", f"`{col['nombre']}`", f"`{col['tipo']}`" if col["tipo"] else "—",
         "PK" if col["pk"] else ("UNIQUE" if col["unica"] else ""),
         "no" if col["nulo"] else "sí", f"`{col['defecto']}`" if col["defecto"] else "",
         f"→ `{col['fk']}`" if col["fk"] else "",
         f"`{t['fn']}`" if not col["alter"] else f"+`db.rs:{col['alter']}`"]
        for t in tab["vigentes"] for col in t["columnas"]])

    lineas += ["", "## Índices", "",
               "`CREATE INDEX` de `db.rs`. Un índice que se crea en dos migraciones (v3 y v13) lleva sus dos líneas.", ""]
    lineas += tabla_de(["Nombre", "Tabla", "Columnas", "Único", "Parcial (WHERE)", "Líneas"], [
        [f"`{i['nombre']}`", f"`{i['tabla']}`", f"`{i['columnas']}`", "sí" if i["unico"] else "no",
         f"`{i['parcial']}`" if i["parcial"] else "—", ", ".join(f"`{l}`" for l in i["lineas"])]
        for i in tab["indices"]])

    lineas += ["", "## Llaves de ajustes", "",
               "Constantes `KEY_*` y `SETTING_*` y literales pasados a `get_setting` / `set_setting`, fuera de pruebas. Cada llave aparece con todos los lugares donde se usa.", ""]
    lineas += tabla_de(["Llave", "Constante", "Para qué", "Dónde se usa"], [
        [f"`{a['clave']}`", f"`{a['constante']}`" if a["constante"] else "—", a["doc"], "<br>".join(a["lugares"])]
        for a in datos["ajustes"]])

    lineas += ["", "## Direcciones de red en el fuente", "",
               "Todo `http://` o `https://` de `src-tauri/src/` y `src/`, fuera de pruebas y comentarios. El script no distingue un servicio de un espacio de nombres XML: eso lo dice la documentación de cada uno.", ""]
    lineas += tabla_de(["Dirección", "Dónde"], [[f"`{d['url']}`", f"`{d['donde']}`"] for d in datos["direcciones"]])

    lineas += ["", "## Vistas de la interfaz", "",
               "Funciones `create…View` de `src/views/` y `src/main.ts`, con su extensión en líneas.", ""]
    lineas += tabla_de(["Función", "Archivo:líneas"], [[f"`{v['funcion']}`", f"`{v['donde']}`"] for v in datos["vistas"]])

    lineas += ["", "## Archivos fuente", "",
               "Archivos de `src-tauri/src/`, `src/` y `scripts/` con `.rs`, `.ts`, `.css`, `.html` y `.py`.", ""]
    lineas += tabla_de(["Archivo", "Líneas"], [[f"`{a['archivo']}`", a["lineas"]] for a in datos["archivos"]])
    lineas += ["", "## Avisos", ""]
    sin_registrar = [c["nombre"] for c in cmds if not c["registrado"]]
    sin_llamar = [c["nombre"] for c in cmds if not c["api_ts"]]
    lineas.append(f"- Comandos declarados y no registrados en `lib.rs`: {', '.join(sin_registrar) or 'ninguno'}.")
    lineas.append(f"- Comandos que la interfaz no invoca desde `src/api.ts`: {', '.join(f'`{n}`' for n in sin_llamar) or 'ninguno'}.")
    sin_vista = [c["nombre"] for c in cmds if c["api_ts"] and not c["llamadores"]]
    lineas.append("- Comandos con método en `src/api.ts` que ninguna vista usa: "
                  + (", ".join(f"`{n}`" for n in sin_vista) or "ninguno") + ".")
    return "\n".join(lineas) + "\n"


# ---------------------------------------------------------------------
# Esqueletos
# ---------------------------------------------------------------------

def html(texto: str) -> str:
    """Escapa para el HTML de los .sdoc: los tipos con < > no son etiquetas."""
    return texto.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def camel(nombre: str) -> str:
    partes = nombre.split("_")
    return partes[0] + "".join(p[:1].upper() + p[1:] for p in partes[1:])


def esqueleto_comandos(datos: dict) -> str:
    out = []
    for c in datos["comandos"]:
        filas = "".join(
            f"<tr><td><code>{html(camel(a['nombre']))}</code></td><td><code>{html(a['tipo'])}</code></td>"
            f"<td>{'no' if 'Option<' in a['tipo'] else 'sí'}</td></tr>"
            for a in c["argumentos"])
        out.append("[[CONTRATO]]")
        out.append(f"UID: {c['uid']}")
        out.append("TIPO: Comando_Tauri")
        out.append(f"TITLE: {c['nombre']}")
        out.append("STATEMENT: >>>")
        if c["doc"]:
            out.append(f"<p>{c['doc']}</p>")
        out.append("<p>QUÉ HACE: …</p>")
        out.append("<table><thead><tr><th>Argumento (JavaScript)</th><th>Tipo (Rust)</th><th>Obligatorio</th></tr></thead><tbody>")
        out.append(filas or "<tr><td colspan=\"3\">Sin argumentos.</td></tr>")
        out.append("</tbody></table>")
        out.append(f"<p>DEVUELVE: <code>{html(c['devuelve'])}</code>.</p>")
        out.append("<p>EFECTO: …</p>")
        out.append("<p>ERRORES: …</p>")
        out.append("<p>QUIÉN LO LLAMA: …</p>")
        out.append("<<<")
        out.append("FUENTE: >>>")
        out.append(f"{c['archivo']}:{c['linea']}")
        if c["api_ts"]:
            out.append(f"src/api.ts:{c['api_ts']}")
        out.append("<<<")
        out.append("RELATIONS:")
        out.append("- TYPE: Parent")
        out.append("  VALUE: DIS-000")
        out.append("  ROLE: sirve_a")
        out.append("")
        out.append("[[/CONTRATO]]")
        out.append("")
    return "\n".join(out)


def esqueleto_pruebas(datos: dict) -> str:
    por_archivo: OrderedDict[str, list[dict]] = OrderedDict()
    for p in datos["pruebas"]:
        por_archivo.setdefault(p["archivo"], []).append(p)
    out = []
    for n, (archivo, grupo) in enumerate(por_archivo.items(), 1):
        out += ["[[PRUEBA]]", f"UID: TP-{n:03d}", f"TITLE: {archivo}", "NIVEL: Unitaria", "TIPO: Funcional", "ESTADO: Existe",
                "PRUEBAS_RUST: >>>"]
        out += [f"{p['nombre']}" + ("  (ignorada)" if p["ignorada"] else "") for p in grupo]
        out += ["<<<", "PROCEDIMIENTO: >>>", "<p>…</p>", "<<<", "RESULTADO_ESPERADO: >>>", "<p>…</p>", "<<<",
                "FUENTE: >>>", f"{archivo}:{grupo[0]['linea']}", "<<<", "RELATIONS:", "- TYPE: Parent",
                "  VALUE: RF-000", "  ROLE: verifica", "", "[[/PRUEBA]]", ""]
    return "\n".join(out)


# ---------------------------------------------------------------------
# Entrada
# ---------------------------------------------------------------------

def main() -> int:
    parser = argparse.ArgumentParser(description="Inventario mecánico del código.")
    parser.add_argument("--esqueleto", choices=["comandos", "pruebas"], help="imprime bloques para la documentación")
    args = parser.parse_args()
    try:
        datos = recolectar()
        if args.esqueleto == "comandos":
            print(esqueleto_comandos(datos), end="")
        elif args.esqueleto == "pruebas":
            print(esqueleto_pruebas(datos), end="")
        else:
            SALIDA.parent.mkdir(parents=True, exist_ok=True)
            SALIDA.write_text(render(datos), encoding="utf-8")
    except InventarioError as e:
        print(f"INVENTARIO ROJO: {e}", file=sys.stderr)
        return 1
    if not args.esqueleto:
        print(f"Inventario OK ({len(datos['comandos'])} comandos, {len(datos['pruebas'])} pruebas, "
              f"{len(datos['tablas']['vigentes'])} tablas)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
