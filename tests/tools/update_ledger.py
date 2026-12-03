#!/usr/bin/env python3
"""Régénère — ou contrôle — la section ledger de tests/README.md.

Sources : sortie de `cargo test --workspace -- --nocapture` (ou --tests-log)
et sortie du verdict `ref_mgba_suite` (--verdict / --verdict-avant).
Aucun statut n'est inventé : sans preuve, la valeur est UNKNOWN.
La zone humaine (IDs de ticket) est préservée, ainsi que tout le reste du fichier.

`--check` régénère puis compare sans écrire : 0 = conforme, 1 = divergence,
2 = usage invalide. Tout diagnostic suit `<fichier>:<ligne> : <raison>`.
Sans `--tests-log`, le bloc des statuts de tests n'est pas comparé.
"""
from __future__ import annotations

import argparse
import hashlib
import re
import subprocess
import sys
from pathlib import Path

BEGIN = "<!-- LEDGER:BEGIN -->"
END = "<!-- LEDGER:END -->"
MARQUEUR = "<!-- VERDICT:SHA256 "
DOMAINE = b"verdict-ledger-v1\0"

TEST_FILE_RE = re.compile(r"Running tests/([A-Za-z0-9_]+)\.rs")
RESULT_RE = re.compile(
    r"test result: (ok|FAILED)\.\s*(\d+) passed;\s*(\d+) failed;\s*(\d+) ignored"
)
SUITE_RE = re.compile(r"^\|\s*\d+\s*\|\s*([^|]+?)\s*\|\s*([^|]+?)\s*\|", re.M)
TOTAL_RE = re.compile(r"^TOTAL\s*:\s*(\d+/\d+)", re.M)
PC_RE = re.compile(r"PC final\s*=\s*(0x[0-9A-Fa-f]+)")
STATUT_RE = re.compile(r"^\| `([^`]+)` \| (.+) \|$")


class Parseur(argparse.ArgumentParser):
    """Erreurs d'usage préfixées, comme les diagnostics de divergence."""

    def error(self, message: str) -> None:
        print(f"usage:0 : {message}", file=sys.stderr)
        self.exit(2)


def arguments() -> argparse.Namespace:
    parser = Parseur(description=__doc__)
    parser.add_argument("--check", action="store_true", help="contrôler sans écrire")
    parser.add_argument("--tests-log", help="fichier de sortie de cargo test")
    parser.add_argument("--verdict", help="sortie du verdict ref_mgba_suite (après)")
    parser.add_argument("--verdict-avant", help="sortie du verdict de référence (avant)")
    parser.add_argument("--readme", default="tests/README.md")
    return parser.parse_args()


def diagnostic(fichier: str, ligne: int, raison: str) -> str:
    return f"{fichier}:{ligne} : {raison}"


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


def noms_tests(sortie: str) -> list[str]:
    """Noms observés dans le journal : la sortie ne dépend pas du répertoire."""
    vus: set[str] = set()
    for ligne in sortie.splitlines():
        trouvé = TEST_FILE_RE.search(ligne)
        if trouvé:
            vus.add(f"{trouvé.group(1)}.rs")
    return sorted(vus)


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


def statuts_commis(section: str) -> dict[str, str]:
    """Statuts déjà présents : non comparés sans --tests-log (contrat)."""
    observes: dict[str, str] = {}
    dans_bloc = False
    for ligne in section.splitlines():
        if ligne == "| Test | Statut |":
            dans_bloc = True
            continue
        if ligne.startswith("### Verdict"):
            break
        if dans_bloc:
            trouvé = STATUT_RE.match(ligne)
            if trouvé:
                observes[trouvé.group(1)] = trouvé.group(2)
    return observes


def octets_journal(chemin: str | None) -> bytes:
    if not chemin or not Path(chemin).is_file():
        return b""
    return Path(chemin).read_bytes()


def empreinte(avant: bytes, apres: bytes) -> str:
    """Empreinte des octets bruts, ordre avant → après, longueurs préfixées."""
    hachage = hashlib.sha256()
    hachage.update(DOMAINE)
    hachage.update(len(avant).to_bytes(8, "big"))
    hachage.update(avant)
    hachage.update(len(apres).to_bytes(8, "big"))
    hachage.update(apres)
    return hachage.hexdigest()


def verdict(chemin: str | None) -> dict[str, object] | None:
    if not chemin or not Path(chemin).is_file():
        return None
    texte = Path(chemin).read_bytes().decode("utf-8", errors="replace")
    total = TOTAL_RE.search(texte)
    pc = PC_RE.search(texte)
    return {
        "suites": [(m.group(1).strip(), m.group(2).strip()) for m in SUITE_RE.finditer(texte)],
        "total": total.group(1) if total else "UNKNOWN",
        "pc": pc.group(1) if pc else "UNKNOWN",
    }


def rendu(statuts: dict[str, str], apres: dict[str, object] | None,
          avant: dict[str, object] | None, marqueur: str) -> str:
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

    lignes += ["", f"{MARQUEUR}{marqueur} -->", "", END]
    return "\n".join(lignes)


def ecrire(chemin: Path, section: str) -> int:
    if not chemin.exists():
        try:
            chemin.write_text(f"{BEGIN}\n\n{END}\n")
        except OSError:
            print(diagnostic(chemin.name, 0, "artefact non créable"))
            return 1
    try:
        texte = chemin.read_text()
    except OSError:
        print(diagnostic(chemin.name, 0, "artefact illisible"))
        return 1
    if BEGIN not in texte or END not in texte:
        print(diagnostic(chemin.name, 0, "marqueurs LEDGER absents"))
        return 1
    debut = texte.index(BEGIN)
    fin = texte.index(END, debut) + len(END)
    suite = texte[fin:].lstrip("\n")
    chemin.write_text(texte[:debut] + section.rstrip("\n") + "\n" + suite)
    return 0


def section_commitee(texte: str) -> tuple[str, int] | None:
    if BEGIN not in texte or END not in texte:
        return None
    debut = texte.index(BEGIN)
    fin = texte.index(END, debut) + len(END)
    return texte[debut:fin], texte[:debut].count("\n") + 1


def divergences(section_attendue: str, section_commise: str,
                premiere_ligne: int, fichier: str) -> list[str]:
    attendues = section_attendue.split("\n")
    commises = section_commise.split("\n")
    constats: list[str] = []
    for indice in range(max(len(attendues), len(commises))):
        attendu = attendues[indice] if indice < len(attendues) else None
        trouvé = commises[indice] if indice < len(commises) else None
        if attendu == trouvé:
            continue
        ligne = premiere_ligne + indice
        if attendu is None:
            raison = "ligne supplémentaire non générée"
        elif trouvé is None:
            raison = "ligne générée absente"
        elif attendu.startswith(MARQUEUR) or trouvé.startswith(MARQUEUR):
            raison = "marqueur de provenance : empreinte des journaux divergente"
        elif attendu.startswith("|") and trouvé.startswith("|"):
            cellules = attendu.split("|")
            etiquette = cellules[1].strip() if len(cellules) > 1 else ""
            if etiquette in ("**TOTAL**", "**PC final**"):
                raison = f"{etiquette.strip('*')} : attendu {attendu}, trouvé {trouvé}"
            elif etiquette:
                raison = f"suite « {etiquette} » : attendu {attendu}, trouvé {trouvé}"
            else:
                raison = f"ligne générée divergente : attendu {attendu}, trouvé {trouvé}"
        else:
            raison = f"ligne générée divergente : attendu {attendu}, trouvé {trouvé}"
        constats.append(diagnostic(fichier, ligne, raison))
    return constats


def controler(args: argparse.Namespace) -> int:
    nom = Path(args.readme).name
    if not args.verdict or not args.verdict_avant:
        print(diagnostic(nom, 0, "--verdict et --verdict-avant requis en mode --check"))
        return 2
    try:
        texte = Path(args.readme).read_text()
    except OSError:
        print(diagnostic(nom, 0, "artefact illisible"))
        return 1
    extrait = section_commitee(texte)
    if extrait is None:
        print(diagnostic(nom, 0, "marqueurs LEDGER absents"))
        return 1
    section, premiere_ligne = extrait
    if args.tests_log:
        sortie = lire_sortie(args.tests_log, [])
        statuts = statuts_tests(sortie, noms_tests(sortie))
    else:
        statuts = statuts_commis(section)
    apres = verdict(args.verdict)
    avant = verdict(args.verdict_avant)
    attendue = rendu(
        statuts, apres, avant,
        empreinte(octets_journal(args.verdict_avant), octets_journal(args.verdict)),
    )
    constats = divergences(attendue, section, premiere_ligne, Path(args.readme).name)
    for constat in constats:
        print(constat)
    return 1 if constats else 0


def main() -> int:
    args = arguments()
    if args.check:
        return controler(args)
    sortie = lire_sortie(args.tests_log, ["cargo", "test", "--workspace", "--", "--nocapture"])
    statuts = statuts_tests(sortie, noms_tests(sortie))
    avant = verdict(args.verdict_avant)
    apres = verdict(args.verdict)
    return ecrire(
        Path(args.readme),
        rendu(
            statuts, apres, avant,
            empreinte(octets_journal(args.verdict_avant), octets_journal(args.verdict)),
        ),
    )


if __name__ == "__main__":
    raise SystemExit(main())
