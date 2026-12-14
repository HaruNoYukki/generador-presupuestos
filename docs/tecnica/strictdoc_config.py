from strictdoc.core.project_config import ProjectConfig


def create_config() -> ProjectConfig:
    return ProjectConfig(
        project_title="Generador de Presupuestos — documentación técnica",
        project_features=[
            "TABLE_SCREEN",
            "TRACEABILITY_SCREEN",
            "DEEP_TRACEABILITY_SCREEN",
            "TRACEABILITY_MATRIX_SCREEN",
            "PROJECT_STATISTICS_SCREEN",
            "TREE_MAP_SCREEN",
            "SEARCH",
            "MERMAID",
        ],
        grammars={"@g": "./_gramatica.sgra"},
        traceability_matrix_relation_columns=[
            ("Parent", None),
            ("Parent", "realiza"),
            ("Parent", "implementa"),
            ("Parent", "verifica"),
            ("Parent", "obedece"),
            ("Parent", "deriva"),
            ("Parent", "depende_de"),
            ("Parent", "sirve_a"),
            ("Parent", "afecta_a"),
        ],
    )
