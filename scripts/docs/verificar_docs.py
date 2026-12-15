#!/usr/bin/env python3
"""Verificador de la documentación técnica (docs/tecnica).

Se corre desde la raíz del repositorio, después de exportar con StrictDoc:

    npm run docs:build

Lee `docs/tecnica/output/json/index.json` (DOCUMENTS[].NODES[], anidado) y los
archivos fuente. Biblioteca estándar nada más. Al terminar imprime el conteo de
nodos por tipo y «OK (n comprobaciones)»; si algo falla, imprime la lista de
errores y sale con 1.

Comprobaciones (anexo E del plan de documentación):

    V1  export fresco            V8  HTML balanceado, sin <script>
    V2  identificadores          V9  matriz de trazabilidad (anexos/trazabilidad.md)
    V3  fuente presente          V10 inventario (anexos/inventario.md)
    V4  fuente válida            V11 contratos completos
    V5  referencias en el texto  V12 cobertura
    V6  relaciones por capas     V13 hallazgos
    V7  diagramas                V14 documentos
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from collections import Counter, defaultdict
from datetime import date
from pathlib import Path

import inventario  # el inventario vive en el mismo directorio

RAIZ = Path(__file__).resolve().parents[2]
DOCS = RAIZ / "docs" / "tecnica"
EXPORT_JSON = DOCS / "output" / "json" / "index.json"
ANEXOS = DOCS / "anexos"
TRAZABILIDAD = ANEXOS / "trazabilidad.md"
INVENTARIO = ANEXOS / "inventario.md"

# Ruta desde docs/tecnica → UID. El orden es el del índice de la portada:
# StrictDoc ordena las carpetas por nombre y, dentro de cada una, los archivos.
DOCUMENTOS = [
    ("01-requisitos/00-glosario.sdoc", "DOC-GLO"),
    ("01-requisitos/01-reglas-de-negocio-y-ciclo-de-vida.sdoc", "DOC-RN"),
    ("01-requisitos/02-especificacion-de-requisitos.sdoc", "DOC-SRS"),
    ("01-requisitos/03-casos-de-uso.sdoc", "DOC-CU"),
    ("01-requisitos/04-requisitos-no-funcionales.sdoc", "DOC-RNF"),
    ("02-arquitectura/01-SAD.sdoc", "DOC-SAD"),
    ("02-arquitectura/02-ADR.sdoc", "DOC-ADR"),
    ("02-arquitectura/03-SSD.sdoc", "DOC-SSD"),
    ("02-arquitectura/04-deuda-tecnica-y-riesgos.sdoc", "DOC-HAL"),
    ("03-datos/01-modelo-y-diccionario-de-datos.sdoc", "DOC-DAT"),
    ("03-datos/02-especificacion-de-apis.sdoc", "DOC-API"),
    ("03-datos/03-catalogo-de-errores-y-mensajes.sdoc", "DOC-ERR"),
    ("04-experiencia/01-diseno-ux-ui.sdoc", "DOC-UX"),
    ("05-operacion/01-infraestructura.sdoc", "DOC-INF"),
    ("05-operacion/02-instalacion-y-despliegue.sdoc", "DOC-INST"),
    ("05-operacion/03-observabilidad.sdoc", "DOC-OBS"),
    ("05-operacion/04-seguridad-y-privacidad.sdoc", "DOC-SEC"),
    ("05-operacion/05-guia-de-contribucion.sdoc", "DOC-CON"),
    ("06-pruebas/01-plan-de-pruebas.sdoc", "DOC-PLAN"),
    ("06-pruebas/02-casos-de-prueba-y-cobertura.sdoc", "DOC-TP"),
    ("06-pruebas/03-plan-de-pruebas-no-funcionales.sdoc", "DOC-TN"),
]
# En falso, los documentos de la lista que todavía no se han escrito no son
# error (el plan se ejecuta por tareas). Se pone en verdad en la tarea de cierre.
REQUIERE_TODOS_LOS_DOCUMENTOS = False

PREFIJO = {
    "REQUISITO": ("RF",),
    "RNF": ("RNF",),
    "CASO_DE_USO": ("CU",),
    "REGLA": ("RN",),
    "ADR": ("ADR",),
    "COMPONENTE": ("DIS",),
    "PANTALLA": ("UX",),
    "PRUEBA": ("TP", "TN"),
    "HALLAZGO": ("HAL",),
}
PREFIJO_CONTRATO = {
    "Comando_Tauri": "API",
    "Tabla": "DAT",
    "Llave_de_ajuste": "CFG",
    "Servicio_externo": "EXT",
    "Archivo": "ARC",
    "Error_o_mensaje": "ERR",
}
RE_UID = re.compile(r"^[A-Z]{2,5}-\d{3}$")
RE_ID_TEXTO = re.compile(r"\b[A-Z]{1,5}-\d{3}\b")

# Regla 11 del plan: una relación es siempre «hijo → padre» y ninguna capa
# apunta hacia arriba. Para cada etiqueta, los tipos a los que puede apuntar
# con cada rol. `afecta_a` es un rol de anotación: sale de ADR y de HALLAZGO,
# hacia los que nada apunta, así que no puede cerrar un ciclo.
DESTINOS = {
    "REQUISITO": {"obedece": {"REGLA"}, "deriva": {"REQUISITO"}, "depende_de": {"REQUISITO"}},
    "RNF": {"obedece": {"REGLA"}, "deriva": {"REQUISITO", "RNF"}},
    "CASO_DE_USO": {"realiza": {"REQUISITO", "RNF"}},
    "PANTALLA": {"realiza": {"CASO_DE_USO", "REQUISITO", "RNF"}},
    "COMPONENTE": {"implementa": {"REQUISITO", "RNF"}},
    "CONTRATO": {"sirve_a": {"COMPONENTE"}},
    "PRUEBA": {"verifica": {"REQUISITO", "RNF", "REGLA", "CONTRATO"}},
}
TIPOS_AFECTABLES_POR_ADR = {"REGLA", "REQUISITO", "RNF", "CASO_DE_USO", "COMPONENTE", "PANTALLA", "CONTRATO"}
TIPOS_AFECTABLES_POR_HALLAZGO = TIPOS_AFECTABLES_POR_ADR | {"ADR"}

TIPOS_MERMAID = ("flowchart", "sequenceDiagram", "stateDiagram-v2", "erDiagram", "classDiagram")
RE_MERMAID_ABRE = re.compile(r'<pre\s+class="mermaid"\s*>')
RE_PRE = re.compile(r"<pre\b[^>]*>|</pre>")
RE_PIE = re.compile(r"^\s*(?:<[^>]+>\s*)*Figura\s+(\d+)\.")
RE_CERCA = re.compile(r"^\s*(```|~~~)", re.M)
RE_ETIQUETAS_HTML = re.compile(r"<(/?)(pre|table|ul|ol)\b[^>]*>")
RE_SCRIPT = re.compile(r"<script", re.I)

RE_COMMIT = re.compile(r"^commit:([0-9a-f]{7,40})$")
RE_LINEA = re.compile(r"^(.+?):(\d+)(?:-(\d+))?$")
RE_SIMBOLO = re.compile(r"^(.+?)#([\w:]+)$")

CAMPOS_TEXTO_CON_REFERENCIAS = ("COLABORADORES", "EVIDENCIA", "SUGERENCIA")

# Tarea 3: los siete valores de AREA de la especificación de requisitos y los
# mínimos que pide el plan para cada uno.
AREAS = ("Catalogo", "Cotizacion_de_ensamble", "Venta_individual", "Hoja_y_exportacion",
         "Notas_de_venta", "Ajustes", "Ciclo_de_vida")
MINIMOS_POR_AREA = {
    "Catalogo": 18,
    "Cotizacion_de_ensamble": 25,
    "Venta_individual": 12,
    "Hoja_y_exportacion": 12,
    "Notas_de_venta": 10,
    "Ajustes": 12,
    "Ciclo_de_vida": 10,
}
MINIMO_REQUISITOS = 95
# Tarea 4: cada caso de uso realiza al menos un requisito; el plan espera
# entre 22 y 28 casos.
MINIMO_CASOS_DE_USO = 22
CAMPOS_CASO_DE_USO = ("ACTORES", "PRECONDICIONES", "FLUJO_PRINCIPAL", "POSTCONDICIONES")
# Tarea 5: las ocho categorías de los requisitos no funcionales. El plan pide
# al menos 32 en total y 3 por categoría, y por la regla de honestidad cada
# requisito que hoy no se cumple tiene que estar en la mira de un hallazgo.
CATEGORIAS_RNF = ("Rendimiento", "Usabilidad", "Confiabilidad", "Seguridad", "Mantenibilidad",
                  "Portabilidad", "Instalabilidad", "Compatibilidad")
ORIGENES_RNF = ("Del_codigo", "Del_usuario", "Propuesto")
ESTADOS_RNF = ("Cumple", "Cumple_parcial", "No_cumple", "Sin_medir")
RNF_INCUMPLIDOS = ("Cumple_parcial", "No_cumple")
MINIMO_RNF = 32
MINIMO_RNF_POR_CATEGORIA = 3


class Verificador:
    def __init__(self):
        self.errores: list[str] = []
        self.comprobaciones = 0
        self._lineas_de: dict[str, int] = {}
        self._commits: dict[str, bool] = {}
        self.nodos: list[dict] = []
        self.por_uid: dict[str, dict] = {}
        self.rutas: dict[str, str] = {}

    def checar(self, condicion, mensaje):
        """Cuenta una comprobación; devuelve verdadero si pasa."""
        self.comprobaciones += 1
        if not condicion:
            self.errores.append(mensaje)
        return bool(condicion)

    # ── lecturas ──────────────────────────────────────────────────────────

    def archivos_sdoc(self):
        return sorted(p for p in DOCS.rglob("*.sdoc") if "output" not in p.relative_to(DOCS).parts)

    def archivos_gramatica(self):
        return sorted(DOCS.rglob("*.sgra"))

    def cargar(self):
        with open(EXPORT_JSON, encoding="utf-8") as f:
            documentos = json.load(f)["DOCUMENTS"]
        for doc in documentos:
            self.nodos.append({
                "tipo": "DOCUMENT", "uid": doc.get("UID"), "doc": doc.get("UID"),
                "campos": {"TITLE": doc.get("TITLE", "")}, "relaciones": [],
            })
            self._bajar(doc.get("NODES", []), doc.get("UID"))
        for n in self.nodos:
            if n["uid"]:
                self.por_uid.setdefault(n["uid"], n)
        for ruta in self.archivos_sdoc():
            with open(ruta, encoding="utf-8") as f:
                for linea in f:
                    m = re.match(r"^UID:\s*(\S+)", linea)
                    if m:
                        self.rutas[m.group(1)] = ruta.relative_to(DOCS).as_posix()
                        break

    def _bajar(self, lista, doc):
        for n in lista:
            campos = {k: v for k, v in n.items()
                      if not k.startswith("_") and k not in ("NODES", "RELATIONS")}
            self.nodos.append({
                "tipo": n.get("_NODE_TYPE"), "uid": n.get("UID"), "doc": doc,
                "campos": campos, "relaciones": n.get("RELATIONS", []) or [],
            })
            self._bajar(n.get("NODES", []) or [], doc)

    def donde(self, n):
        ruta = self.rutas.get(n["doc"], "?")
        return f"{n['uid'] or n['tipo']} (docs/tecnica/{ruta})"

    # ── referencias (sección 0.2 del plan) ────────────────────────────────

    def _lineas(self, ruta):
        if ruta not in self._lineas_de:
            with open(RAIZ / ruta, encoding="utf-8") as f:
                self._lineas_de[ruta] = len(f.read().splitlines())
        return self._lineas_de[ruta]

    def _commit_existe(self, hash_):
        if hash_ not in self._commits:
            r = subprocess.run(["git", "cat-file", "-e", f"{hash_}^{{commit}}"],
                               cwd=RAIZ, capture_output=True)
            self._commits[hash_] = r.returncode == 0
        return self._commits[hash_]

    def verificar_referencia(self, ref):
        """Devuelve None si la referencia se comprueba, o el motivo si no."""
        self.comprobaciones += 1
        if ref.startswith("./"):
            return "no lleva «./» (rutas desde la raíz del repositorio)"
        m = RE_COMMIT.match(ref)
        if m:
            return None if self._commit_existe(m.group(1)) else "el commit no existe"
        archivo = RAIZ / ref
        m = RE_SIMBOLO.match(ref)
        if m:
            ruta, simbolo = m.group(1), m.group(2)
            if not (RAIZ / ruta).is_file():
                return f"el archivo «{ruta}» no existe"
            with open(RAIZ / ruta, encoding="utf-8") as f:
                texto = f.read()
            for parte in simbolo.split("::"):
                if not re.search(rf"(?<!\w){re.escape(parte)}(?!\w)", texto):
                    return f"el símbolo «{parte}» no aparece en «{ruta}»"
            return None
        m = RE_LINEA.match(ref)
        if m:
            ruta, inicio, fin = m.group(1), int(m.group(2)), int(m.group(3) or m.group(2))
            if not (RAIZ / ruta).is_file():
                return f"el archivo «{ruta}» no existe"
            total = self._lineas(ruta)
            if inicio < 1 or fin < inicio:
                return f"rango inválido «{inicio}-{fin}»"
            if fin > total:
                return f"la línea {fin} pasa del largo de «{ruta}» ({total})"
            return None
        if not archivo.is_file():
            return "el archivo no existe"
        return None

    # ── V1 ────────────────────────────────────────────────────────────────

    def v1_export_fresco(self):
        if not EXPORT_JSON.is_file():
            self.checar(False, "V1: falta docs/tecnica/output/json/index.json (corre npm run docs:build)")
            return
        fuentes = self.archivos_sdoc() + self.archivos_gramatica()
        mas_reciente = max((p.stat().st_mtime for p in fuentes), default=0)
        self.checar(EXPORT_JSON.stat().st_mtime >= mas_reciente,
                    "V1: el export es más antiguo que algún .sdoc o .sgra (corre npm run docs:build)")

    # ── V2 ────────────────────────────────────────────────────────────────

    def v2_identificadores(self):
        vistos: dict[str, str] = {}
        esperados = dict(DOCUMENTOS)
        for n in self.nodos:
            uid = n["uid"]
            if not uid:
                if n["tipo"] == "DOCUMENT":
                    self.checar(False, f"V2: un documento no tiene UID ({n['campos'].get('TITLE')})")
                elif n["tipo"] == "SECTION":
                    # Las secciones no tienen UID y StrictDoc las numera solo:
                    # un título que empieza por número sale dos veces («1. 1. Propósito»).
                    titulo = n["campos"].get("TITLE", "").strip()
                    self.checar(not re.match(r"^\d", titulo),
                                f"V2: {self.donde(n)}: el título «{titulo}» empieza por número "
                                "y StrictDoc ya lo numera")
                continue
            if uid in vistos:
                self.checar(False, f"V2: UID repetido «{uid}»: {vistos[uid]} y {self.donde(n)}")
            vistos.setdefault(uid, self.donde(n))
            if n["tipo"] == "DOCUMENT":
                ruta = self.rutas.get(uid, "")
                if self.checar(ruta in esperados,
                               f"V2: {self.donde(n)} no está en la lista de documentos"):
                    self.checar(esperados[ruta] == uid,
                                f"V2: {self.donde(n)} debería tener UID «{esperados[ruta]}» según la lista de documentos")
                self.checar(re.fullmatch(r"DOC-[A-Z]{2,4}", uid) is not None,
                            f"V2: el UID del documento «{uid}» no casa con DOC-…")
                continue
            if n["tipo"] == "TEXT":
                continue
            if n["tipo"] == "CONTRATO":
                prefijos = (PREFIJO_CONTRATO.get(n["campos"].get("TIPO", ""), "?"),)
            else:
                prefijos = PREFIJO.get(n["tipo"], ("?",))
            patron = r"^(?:%s)-\d{3}$" % "|".join(map(re.escape, prefijos))
            self.checar(re.fullmatch(patron, uid) is not None,
                        f"V2: {self.donde(n)}: «{uid}» no casa con «{'-nnn'.join(prefijos)}-nnn» de su etiqueta {n['tipo']}")
        if REQUIERE_TODOS_LOS_DOCUMENTOS:
            faltantes = [uid for ruta, uid in DOCUMENTOS if uid not in vistos]
            self.checar(not faltantes, f"V2: faltan documentos de la lista: {', '.join(faltantes)}")

    # ── V3 y V4 ───────────────────────────────────────────────────────────

    def v3_fuente_presente(self):
        for n in self.nodos:
            if n["tipo"] in ("DOCUMENT", "SECTION", "TEXT"):
                continue
            self.checar(bool(n["campos"].get("FUENTE", "").strip()),
                        f"V3: {self.donde(n)} tiene FUENTE vacío")

    def v4_fuente_valida(self):
        for n in self.nodos:
            if n["tipo"] in ("DOCUMENT", "SECTION", "TEXT"):
                continue
            for ref in n["campos"].get("FUENTE", "").splitlines():
                ref = ref.strip()
                if not ref:
                    continue
                motivo = self.verificar_referencia(ref)
                self.checar(motivo is None, f"V4: {self.donde(n)}: FUENTE «{ref}»: {motivo}")

    # ── V5 ────────────────────────────────────────────────────────────────

    def v5_referencias_en_texto(self):
        for n in self.nodos:
            for campo in CAMPOS_TEXTO_CON_REFERENCIAS:
                texto = n["campos"].get(campo)
                if not texto:
                    continue
                for ident in sorted(set(RE_ID_TEXTO.findall(texto))):
                    self.checar(ident in self.por_uid,
                                f"V5: {self.donde(n)}: {campo} nombra «{ident}», que no existe")
            # La evidencia de un ADR se escribe como FUENTE: una referencia por línea.
            for ref in n["campos"].get("EVIDENCIA", "").splitlines():
                ref = ref.strip()
                if not ref:
                    continue
                motivo = self.verificar_referencia(ref)
                self.checar(motivo is None, f"V5: {self.donde(n)}: EVIDENCIA «{ref}»: {motivo}")

    # ── V6 ────────────────────────────────────────────────────────────────

    def v6_relaciones(self):
        adyacente: dict[str, list[str]] = defaultdict(list)
        for n in self.nodos:
            if n["tipo"] in ("DOCUMENT", "SECTION", "TEXT"):
                self.checar(not n["relaciones"], f"V6: {self.donde(n)} no admite relaciones")
                continue
            for r in n["relaciones"]:
                destino, rol = r.get("VALUE", ""), r.get("ROLE")
                objetivo = self.por_uid.get(destino)
                if objetivo is None:
                    self.checar(False, f"V6: {self.donde(n)} apunta a «{destino}», que no existe")
                    continue
                tipo_objetivo = objetivo["tipo"]
                self.checar(tipo_objetivo not in ("PRUEBA", "HALLAZGO"),
                            f"V6: {self.donde(n)} apunta a {tipo_objetivo} {destino}: nada apunta a PRUEBA ni a HALLAZGO")
                permitidos = DESTINOS.get(n["tipo"], {}).get(rol)
                if n["tipo"] == "ADR":
                    self.checar(rol == "afecta_a" and tipo_objetivo in TIPOS_AFECTABLES_POR_ADR,
                                f"V6: ADR {n['uid']} solo apunta con afecta_a a reglas, requisitos, casos de uso, "
                                f"componentes, pantallas o contratos; apunta a {tipo_objetivo} {destino}")
                elif n["tipo"] == "HALLAZGO":
                    self.checar(rol == "afecta_a" and tipo_objetivo in TIPOS_AFECTABLES_POR_HALLAZGO,
                                f"V6: HALLAZGO {n['uid']} solo apunta con afecta_a a algo que no sea PRUEBA ni HALLAZGO; "
                                f"apunta a {tipo_objetivo} {destino}")
                else:
                    self.checar(permitidos is not None and tipo_objetivo in permitidos,
                                f"V6: {n['uid']} → {destino} con rol «{rol}» sube de capa o no está en el modelo "
                                f"de la regla 11 ({n['tipo']} → {tipo_objetivo})")
                if rol == "depende_de" and n["uid"] and destino:
                    propio = int(n["uid"].rsplit("-", 1)[1])
                    ajeno = int(destino.rsplit("-", 1)[1])
                    self.checar(propio > ajeno,
                                f"V6: {n['uid']} depende_de {destino}: solo de un número mayor a uno menor")
                adyacente[n["uid"]].append(destino)
        ciclo = self._encontrar_ciclo(adyacente)
        self.checar(ciclo is None,
                    "V6: ciclo en las relaciones: " + " → ".join(ciclo) if ciclo else "V6")

    @staticmethod
    def _encontrar_ciclo(adyacente):
        estado: dict[str, int] = {}

        def dfs(u, camino):
            estado[u] = 1
            camino.append(u)
            for v in adyacente.get(u, ()):
                if estado.get(v) == 1:
                    return camino[camino.index(v):] + [v]
                if v not in estado:
                    ciclo = dfs(v, camino)
                    if ciclo:
                        return ciclo
            camino.pop()
            estado[u] = 2
            return None

        for u in list(adyacente):
            if u not in estado:
                ciclo = dfs(u, [])
                if ciclo:
                    return ciclo
        return None

    # ── V7 ────────────────────────────────────────────────────────────────

    def v7_diagramas(self):
        figuras_por_documento: dict[str, set[int]] = defaultdict(set)

        def revisar(texto, n, contexto):
            figuras = figuras_por_documento[n["doc"]]
            tokens = list(RE_PRE.finditer(texto))
            abiertos = 0
            for i, token in enumerate(tokens):
                if token.group(0) == "</pre>":
                    abiertos -= 1
                    self.checar(abiertos >= 0, f"V7: {self.donde(n)} {contexto}: «</pre>» sin apertura")
                    continue
                abiertos += 1
                if not RE_MERMAID_ABRE.fullmatch(token.group(0)):
                    continue
                cierre = next((t for t in tokens[i + 1:] if t.group(0) == "</pre>"), None)
                if cierre is None:
                    self.checar(False, f"V7: {self.donde(n)} {contexto}: un <pre class=\"mermaid\"> queda abierto")
                    continue
                contenido = texto[token.end():cierre.start()]
                primera = next((l.strip() for l in contenido.splitlines() if l.strip()), "")
                self.checar(primera.split(" ")[0].split("\t")[0] in TIPOS_MERMAID,
                            f"V7: {self.donde(n)} {contexto}: el diagrama no empieza con uno de los cinco tipos "
                            f"permitidos ({', '.join(TIPOS_MERMAID)}); empieza por «{primera[:40]}»")
                m = RE_PIE.match(texto[cierre.end():])
                self.checar(m is not None,
                            f"V7: {self.donde(n)} {contexto}: falta el pie «Figura N.» justo después del diagrama")
                if m:
                    figuras.add(int(m.group(1)))

        pies: dict[str, Counter] = defaultdict(Counter)
        for n in self.nodos:
            if n["tipo"] == "DOCUMENT":
                continue
            for campo, valor in n["campos"].items():
                if not isinstance(valor, str):
                    continue
                pies[n["doc"]].update(int(x) for x in re.findall(r"Figura\s+(\d+)\.", valor))
                if "<pre" in valor:
                    revisar(valor, n, f"campo {campo}")
        for uid, conteo in pies.items():
            for numero, veces in sorted(conteo.items()):
                self.checar(veces == 1, f"V7: docs/tecnica/{self.rutas.get(uid, '?')}: "
                                        f"el número de figura {numero} se repite ({veces} veces)")
        # La cerca de Markdown y la mención en el texto se miran en el fuente.
        for ruta in self.archivos_sdoc():
            rel = "docs/tecnica/" + ruta.relative_to(DOCS).as_posix()
            with open(ruta, encoding="utf-8") as f:
                texto = f.read()
            self.checar(not RE_CERCA.search(texto),
                        f"V7: {rel}: hay una cerca de Markdown dentro de un .sdoc (los diagramas van en "
                        f"<pre class=\"mermaid\">)")
            menciones = Counter(int(x) for x in re.findall(r"[Ff]igura\s+(\d+)\b", texto))
            uid = next((u for u, r in self.rutas.items() if "docs/tecnica/" + r == rel), None)
            for numero in sorted(figuras_por_documento.get(uid, ())):
                self.checar(menciones.get(numero, 0) >= 2,
                            f"V7: {rel}: la figura {numero} no se menciona en el texto antes del diagrama")

    # ── V8 ────────────────────────────────────────────────────────────────

    def v8_html(self):
        for n in self.nodos:
            for campo, valor in n["campos"].items():
                if not isinstance(valor, str) or "<" not in valor:
                    continue
                self.checar(not RE_SCRIPT.search(valor),
                            f"V8: {self.donde(n)} campo {campo}: aparece <script")
                pila: list[str] = []
                for m in RE_ETIQUETAS_HTML.finditer(valor):
                    cierre, etiqueta = m.group(1) == "/", m.group(2).lower()
                    if cierre:
                        self.checar(pila and pila[-1] == etiqueta,
                                    f"V8: {self.donde(n)} campo {campo}: «</{etiqueta}>» no cierra la etiqueta abierta")
                        if pila:
                            pila.pop()
                    else:
                        pila.append(etiqueta)
                self.checar(not pila,
                            f"V8: {self.donde(n)} campo {campo}: quedan etiquetas sin cerrar: {', '.join(pila)}")

    # ── V9 ────────────────────────────────────────────────────────────────

    def cobertura_de(self, n, hijos):
        reglas = sorted(r["VALUE"] for r in n["relaciones"] if r.get("ROLE") == "obedece")
        propios = lambda tipo: sorted({uid for t, uid, _ in hijos.get(n["uid"], ()) if t == tipo})
        componentes = propios("COMPONENTE")
        contratos = sorted({uid for c in componentes for t, uid, _ in hijos.get(c, ()) if t == "CONTRATO"})
        return {
            "reglas": reglas,
            "casos": propios("CASO_DE_USO"),
            "componentes": componentes,
            "contratos": contratos,
            "pruebas": propios("PRUEBA"),
        }

    def v9_matriz(self):
        hijos: dict[str, list] = defaultdict(list)
        for n in self.nodos:
            for r in n["relaciones"]:
                hijos[r.get("VALUE", "")].append((n["tipo"], n["uid"], r.get("ROLE")))
        requisitos = [n for n in self.nodos if n["tipo"] in ("REQUISITO", "RNF")]
        filas = {n["uid"]: self.cobertura_de(n, hijos) for n in requisitos}
        celda = lambda lista: ", ".join(lista) if lista else "—"
        titulo = lambda n: n["campos"].get("TITLE", "").replace("|", "\\|")

        lineas = [
            "Generado por `scripts/docs/verificar_docs.py`. No editar.",
            "",
            f"Fecha: {date.today().isoformat()}",
            "",
            "## Resumen",
            "",
            "| Tipo | Total | Con regla | Con caso de uso | Con componente | Con contrato | Con prueba | Sin cubrir |",
            "|---|---|---|---|---|---|---|---|",
        ]
        for tipo, nombre in (("REQUISITO", "RF"), ("RNF", "RNF")):
            filas_tipo = [f for n, f in filas.items() if self.por_uid[n]["tipo"] == tipo]
            cuenta = lambda clave: sum(1 for f in filas_tipo if f[clave])
            lineas.append(
                f"| {nombre} | {len(filas_tipo)} | {cuenta('reglas')} | {cuenta('casos')} | {cuenta('componentes')} "
                f"| {cuenta('contratos')} | {cuenta('pruebas')} | {len(filas_tipo) - cuenta('pruebas')} |")
        lineas += [
            "",
            "«Sin cubrir» = sin ningún caso de prueba que lo verifique.",
            "",
            "## Matriz",
            "",
        ]
        for tipo, nombre in (("REQUISITO", "Requisitos funcionales"), ("RNF", "Requisitos no funcionales")):
            lineas += [
                f"### {nombre}",
                "",
                "| Identificador | Título | Reglas | Casos de uso | Componentes | Contratos | Pruebas |",
                "|---|---|---|---|---|---|---|",
            ]
            for n in requisitos:
                if n["tipo"] != tipo:
                    continue
                f = filas[n["uid"]]
                lineas.append(
                    f"| {n['uid']} | {titulo(n)} | {celda(f['reglas'])} | {celda(f['casos'])} | {celda(f['componentes'])} "
                    f"| {celda(f['contratos'])} | {celda(f['pruebas'])} |")
            lineas.append("")
        lineas += ["## Hallazgos", "", "| Identificador | Tipo | A qué afecta |", "|---|---|---|"]
        for n in self.nodos:
            if n["tipo"] == "HALLAZGO":
                afecta = sorted(r["VALUE"] for r in n["relaciones"] if r.get("ROLE") == "afecta_a")
                lineas.append(f"| {n['uid']} | {n['campos'].get('TIPO', '')} | {celda(afecta)} |")
        try:
            ANEXOS.mkdir(parents=True, exist_ok=True)
            TRAZABILIDAD.write_text("\n".join(lineas) + "\n", encoding="utf-8")
        except OSError as e:
            self.checar(False, f"V9: no se pudo escribir {TRAZABILIDAD.relative_to(RAIZ).as_posix()}: {e}")
            return
        self.checar(True, "V9")

    # ── V10 ────────────────────────────────────────────────────────────────

    def v10_inventario(self):
        if not INVENTARIO.is_file():
            self.checar(False, "V10: falta docs/tecnica/anexos/inventario.md "
                               "(lo escribe scripts/docs/inventario.py)")
            return
        try:
            datos = inventario.recolectar()
        except inventario.InventarioError as e:
            self.checar(False, f"V10: el fuente no casa con el inventario: {e}")
            return
        esperados = inventario.conteos(datos)
        with open(INVENTARIO, encoding="utf-8") as f:
            texto = f.read()
        self.checar(texto.startswith("Generado por `scripts/docs/inventario.py`. No editar."),
                    "V10: inventario.md no empieza por «Generado por scripts/docs/inventario.py. No editar.»")
        leidos: dict[str, str] = {}
        if "## Conteos" in texto:
            for linea in texto.split("## Conteos", 1)[1].split("\n## ", 1)[0].splitlines():
                m = re.match(r"\| (.+?) \| (.+?) \|$", linea)
                if m and m.group(1) != "Qué":
                    leidos[m.group(1)] = m.group(2)
        for nombre, valor in esperados.items():
            self.checar(leidos.get(nombre) == valor,
                        f"V10: conteo de «{nombre}» en inventario.md: {leidos.get(nombre, 'falta')}; "
                        f"el fuente da {valor} (corre npm run docs:build)")
        # Fresco: ningún fuente más nuevo que el inventario generado.
        fuentes = [RAIZ / a["archivo"] for a in datos["archivos"]]
        fuentes.append(RAIZ / "src-tauri/src/lib.rs")
        fuentes.append(Path(inventario.__file__))
        mas_reciente = max(p.stat().st_mtime for p in fuentes if p.is_file())
        self.checar(INVENTARIO.stat().st_mtime >= mas_reciente,
                    "V10: anexos/inventario.md es más antiguo que el fuente (corre npm run docs:build)")

    # ── V14 ───────────────────────────────────────────────────────────────

    def v14_documentos(self):
        for ruta in self.archivos_sdoc():
            rel = "docs/tecnica/" + ruta.relative_to(DOCS).as_posix()
            with open(ruta, encoding="utf-8") as f:
                texto = f.read()
            self.checar(re.search(r"^IMPORT_FROM_FILE:\s*@g\s*$", texto, re.M) is not None,
                        f"V14: {rel}: falta IMPORT_FROM_FILE: @g")
            self.checar(re.search(r"^\s+MARKUP:\s*HTML\s*$", texto, re.M) is not None,
                        f"V14: {rel}: falta MARKUP: HTML")

    # ── salida ────────────────────────────────────────────────────────────

    def correr(self):
        self.v1_export_fresco()
        if self.errores:
            return self.reportar()
        self.cargar()
        self.v2_identificadores()
        self.v3_fuente_presente()
        self.v4_fuente_valida()
        self.v5_referencias_en_texto()
        self.v6_relaciones()
        self.v7_diagramas()
        self.v8_html()
        self.v9_matriz()
        self.v10_inventario()
        self.v14_documentos()
        conteo = Counter(n["tipo"] for n in self.nodos)
        tipos = ["DOCUMENT", "SECTION", "TEXT", "REGLA", "REQUISITO", "RNF", "CASO_DE_USO", "ADR",
                 "COMPONENTE", "CONTRATO", "PANTALLA", "PRUEBA", "HALLAZGO"]
        print("Nodos por tipo: " + " · ".join(f"{t} {conteo[t]}" for t in tipos if conteo[t]))
        self.resumen()
        return self.reportar()

    def reportar(self):
        if self.errores:
            for e in self.errores:
                print("ERROR " + e)
            print(f"ROJO ({len(self.errores)} errores en {self.comprobaciones} comprobaciones)")
            return 1
        print(f"OK ({self.comprobaciones} comprobaciones)")
        return 0

    def resumen(self):
        """Lo que cada tarea vaya agregando al final del reporte."""
        self.requisitos_por_area()
        self.casos_de_uso()
        self.requisitos_no_funcionales()

    def requisitos_no_funcionales(self):
        """Tarea 5 (V12): mínimos por categoría y, por la regla de honestidad,
        un hallazgo que apunte a cada requisito que hoy no se cumple."""
        requisitos = [n for n in self.nodos if n["tipo"] == "RNF"]
        if not requisitos:
            return
        apuntados: set[str] = set()
        for n in self.nodos:
            if n["tipo"] == "HALLAZGO":
                apuntados.update(r.get("VALUE") for r in n["relaciones"] if r.get("ROLE") == "afecta_a")
        por_categoria: Counter = Counter()
        por_estado: Counter = Counter()
        for n in requisitos:
            for campo in ("METRICA", "OBJETIVO", "VERIFICACION"):
                self.checar(bool(n["campos"].get(campo, "").strip()),
                            f"{self.donde(n)}: {campo} vacío")
            categoria = n["campos"].get("CATEGORIA")
            self.checar(categoria in CATEGORIAS_RNF,
                        f"{self.donde(n)}: categoría «{categoria}» desconocida")
            estado = n["campos"].get("ESTADO")
            self.checar(estado in ESTADOS_RNF,
                        f"{self.donde(n)}: estado «{estado}» desconocido")
            self.checar(n["campos"].get("ORIGEN") in ORIGENES_RNF,
                        f"{self.donde(n)}: origen «{n['campos'].get('ORIGEN')}» desconocido")
            if estado == "Sin_medir":
                self.checar(not n["campos"].get("VALOR_ACTUAL", "").strip(),
                            f"{self.donde(n)}: Sin_medir no lleva VALOR_ACTUAL")
            if estado in RNF_INCUMPLIDOS:
                self.checar(n["uid"] in apuntados,
                            f"V13: {self.donde(n)} está en {estado} y ningún hallazgo lo apunta con afecta_a")
            por_categoria[categoria] += 1
            por_estado[estado] += 1
        print("Requisitos no funcionales: "
              + f"{len(requisitos)} · "
              + " · ".join(f"{c} {por_categoria[c]}" for c in CATEGORIAS_RNF)
              + " · "
              + " · ".join(f"{e} {por_estado[e]}" for e in ESTADOS_RNF))
        self.checar(len(requisitos) >= MINIMO_RNF,
                    f"hay {len(requisitos)} requisitos no funcionales y el mínimo del plan es {MINIMO_RNF}")
        for categoria in CATEGORIAS_RNF:
            self.checar(por_categoria[categoria] >= MINIMO_RNF_POR_CATEGORIA,
                        f"la categoría «{categoria}» tiene {por_categoria[categoria]} requisitos no funcionales "
                        f"y el mínimo del plan es {MINIMO_RNF_POR_CATEGORIA}")

    def casos_de_uso(self):
        """Tarea 4 (V12): cada caso de uso realiza al menos un requisito."""
        casos = [n for n in self.nodos if n["tipo"] == "CASO_DE_USO"]
        if not casos:
            return
        requisitos = [n["uid"] for n in self.nodos if n["tipo"] == "REQUISITO"]
        con_caso: set[str] = set()
        for n in casos:
            for campo in CAMPOS_CASO_DE_USO:
                self.checar(bool(n["campos"].get(campo, "").strip()),
                            f"{self.donde(n)}: {campo} vacío")
            realizados = set()
            for r in n["relaciones"]:
                objetivo = self.por_uid.get(r.get("VALUE", ""))
                if (r.get("ROLE") == "realiza" and objetivo is not None
                        and objetivo["tipo"] in ("REQUISITO", "RNF")):
                    realizados.add(objetivo["uid"])
                    if objetivo["tipo"] == "REQUISITO":
                        con_caso.add(objetivo["uid"])
            self.checar(bool(realizados), f"V12: {self.donde(n)} no realiza ningún requisito")
        print(f"Casos de uso: {len(casos)} · requisitos con caso de uso: "
              f"{len(con_caso)} de {len(requisitos)}")
        self.checar(len(casos) >= MINIMO_CASOS_DE_USO,
                    f"hay {len(casos)} casos de uso y el plan espera al menos {MINIMO_CASOS_DE_USO}")

    def requisitos_por_area(self):
        """Tarea 3: conteo de requisitos por área contra los mínimos del plan."""
        requisitos = [n for n in self.nodos if n["tipo"] == "REQUISITO"]
        if not requisitos:
            return
        for n in requisitos:
            self.checar(n["campos"].get("AREA") in AREAS,
                        f"{self.donde(n)}: área «{n['campos'].get('AREA')}» desconocida")
            self.checar(bool(n["campos"].get("CRITERIO", "").strip()),
                        f"{self.donde(n)}: CRITERIO vacío")
        por_area = Counter(n["campos"].get("AREA", "?") for n in requisitos)
        print("Requisitos por área: "
              + " · ".join(f"{area.replace('_', ' ')} {por_area[area]}" for area in AREAS)
              + f" · total {len(requisitos)}")
        for area, minimo in MINIMOS_POR_AREA.items():
            self.checar(por_area[area] >= minimo,
                        f"el área «{area}» tiene {por_area[area]} requisitos y el mínimo del plan es {minimo}")
        self.checar(len(requisitos) >= MINIMO_REQUISITOS,
                    f"hay {len(requisitos)} requisitos y el mínimo del plan es {MINIMO_REQUISITOS}")


def main():
    return Verificador().correr()


if __name__ == "__main__":
    sys.exit(main())
