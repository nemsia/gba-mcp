#!/usr/bin/env python3
"""Régénère la section ledger de tests/README.md à partir de sorties réelles.

Sources : sortie de `cargo test --workspace -- --nocapture` (ou --tests-log)
et sortie du verdict `ref_mgba_suite` (--verdict / --verdict-avant).
Aucun statut n'est inventé : sans preuve, la valeur est UNKNOWN.
La zone humaine (IDs de ticket) est préservée, ainsi que tout le reste du fichier.
"""
from __future__ import annotations

import argparse
import re
import subprocess
from pathlib import Path

BEGIN = "<!-- LEDGER:BEGIN -->"
END = "<!-- LEDGER:END -->"

TEST_FILE_RE = re.compile(r"Running tests/([A-Za-z0-9_]+)\.rs")
RESULT_RE = re.compile(
    r"test result: (ok|FAILED)\.\s*(\d+) passed;\s*(\d+) failed;\s*(\d+) ignored"
)
SUITE_RE = re.compile(r"^\|\s*\d+\s*\|\s*([^|]+?)\s*\|\s*([^|]+?)\s*\|", re.M)
TOTAL_RE = re.compile(r"^TOTAL\s*:\s*(\d+/\d+)", re.M)
PC_RE = re.compile(r"PC final\s*=\s*(0x[0-9A-Fa-f]+)")


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tests-log", help="fichier de sortie de cargo test")
    parser.add_argument("--verdict", help="sortie du verdict ref_mgba_suite (après)")
    parser.add_argument("--verdict-avant", help="sortie du verdict de référence (avant)")
    parser.add_argument("--readme", default="tests/README.md")
    return parser.parse_args()


def lire_sortie(chemin: str | None, commande: list[str]) -> str:
    if chemin:
        return Path(chemin).read_text(errors="replace")
    try:
        termine = subprocess.run(
            commande, capture_output=True, text=True, timeout=3600, check=False
        )
        return forme_sortie(termine.stdout, forme_sortie(termine.stderr, ""))
    except (OSError, subprocess.SubprocessError) as exc:
        return f"# TRACE INDISPONIBLE : {exc}\n"


def forme_sortie(principal: str, secondaire: str) -> str:
    return (principal or "") + (secondaire or "")


def statuts_tests(sortie: str, noms: list[str]) -> dict[str, str]:
    observes: dict[str, str] = {}
    courant: str | None = None
    for ligne in sortie.splitlines():
        trouvé = TEST_FILE_RE.search(ligne)
        if trouvé:
            courant = f"{trouvé.group(1)}.rs"
            continue
        résultat = RESULT_RE.search(ligne)
        if résultat and courant:
            réussi = int(résultat.group(2))
            échecs = int(résultat.group(3))
            ignorés = int(résultat.group(4))
            if échecs:
                observes[courant] = f"RED ({réussi} passed, {échecs} failed, {ignorés} ignored)"
            elif réussi:
                observes[courant] = f"GREEN ({réussi} passed, {ignorés} ignored)"
            elif ignorés:
                observes[courant] = f"WIP ({ignorés} ignored)"
            else:
                observes[courant] = "UNKNOWN (aucun test exécuté)"
            courant = None
    return {nom: observes.get(nom, "UNKNOWN (aucun résultat)") for nom in noms}


def verdict(chemin: str | None) -> dict[str, object] | None:
    if not chemin or not Path(chemin).is_file():
        return None
    texte = Path(chemin).read_text(errors="replace")
    total = TOTAL_RE.search(texte)
    pc = PC_RE.search(texte)
    return {
        "suites": [(m.group(1).strip(), m.group(2).strip()) for m in SUITE_RE.finditer(texte)],
        "total": total.group(1) if total else "UNKNOWN",
        "pc": pc.group(1) if pc else "UNKNOWN",
    }


def rendu(statuts: dict[str, str], apres: dict[str, object] | None,
          avant: dict[str, object] | None) -> str:
    lignes = [
        BEGIN,
        "",
        "## Ledger généré",
        "",
        "Généré par `tests/tools/update_ledger.py` à partir de la sortie réelle de "
        "`cargo test` et du verdict `ref_mgba_suite`. Ne pas éditer cette section "
        "à la main : sans preuve, le statut est `UNKNOWN`.",
        "",
        "| Test | Statut |",
        "| :--- | :--- |",
    ]
    for nom, statut in statuts.items():
        lignes.append(f"| `{nom}` | {statut} |")

    lignes += ["", "### Verdict 14 suites", "", "| Suite | Avant | Après |", "| :--- | :--- | :--- |"]
    if apres:
        avant_suites = dict(avant["suites"]) if avant else {}
        for suite, valeur in apres["suites"]:
            lignes.append(
                f"| {suite} | {avant_suites.get(suite, 'UNKNOWN')} | {valeur} |"
            )
        lignes.append(
            f"| **TOTAL** | {avant['total'] if avant else 'UNKNOWN'} | {apres['total']} |"
        )
        lignes.append(
            f"| **PC final** | {avant['pc'] if avant else 'UNKNOWN'} | `{apres['pc']}` |"
        )
    else:
        lignes.append("| UNKNOWN | UNKNOWN | UNKNOWN (aucune sortie de verdict fournie) |")

    lignes += ["", END]
    return "\n".join(lignes)


def ecrire(chemin: Path, section: str) -> None:
    texte = chemin.read_text()
    if BEGIN not in texte or END not in texte:
        raise SystemExit(f"marqueurs LEDGER absents de {chemin}")
    debut = texte.index(BEGIN)
    fin = texte.index(END) + len(END)
    suite = texte[fin:].lstrip("\n")
    chemin.write_text(texte[:debut] + section.rstrip("\n") + "\n" + suite)


def main() -> int:
    args = arguments()
    noms = sorted(chemin.name for chemin in Path("tests").glob("*.rs"))
    sortie = lire_sortie(args.tests_log, ["cargo", "test", "--workspace", "--", "--nocapture"])
    statuts = statuts_tests(sortie, noms)
    ecrire(
        Path(args.readme),
        rendu(statuts, verdict(args.verdict), verdict(args.verdict_avant)),
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
