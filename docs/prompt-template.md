# Compact agent orders (prompt template)

An agent order names only the workflow, the step and the parameters. Everything recurring is in the workflow file
(`workflows/<name>.yaml`, a `summary` per step) and in `rules.md` (blocks `[GATES]`, `[BASH]`, `[COMMIT]`, `[TESTS]`,
`[WORTWAHL]`, `[REPORT]`, `[REVIEW]`); the agent reads both itself. Not in the order: the gate commands, the bash rules, the
report form, the JA/NEIN binding to the head, the check list per kind (review), the wording rules. In the order goes only
what changes from run to run: the parameters `repo`, `branch`, `head`, `delta`, `expected_runs` (names of the CI runs that must exist at the head, e.g. `lint`, `branch-ci`, `blueprint-e2e`; REQUIRED by `agent-run` and `review`, without it the run stops) and the content (what exactly to build, fix or
check, with the user's findings verbatim). `rules.md` is the file `/srv/FreeSynergy/.scratch/api-runner/rules.md` (that one
applies; there is no copy in the repo). Measuring counts cost and tokens per run, not the order size:
`python3 -I scripts/measure-prompts.py --since <date>` (5 build and 5 review runs before and after the date; without `--since`
the mean size and cost per kind).

## Reading and inventory orders

A reading or inventory order (read only, report into one file) also states: **state = `origin/main` of the repo, the head hash is named in the report.** A local clone may be old; if the agent read only locally, the report says so ("local, state `<hash>`, `origin/main` not checked"). Queries to crates.io and GitHub use `gh` or `curl` plus `jq` only, **no Python** (CLAUDE.md section 7); the agent sets a `User-Agent` header. What was not checked is marked "ungeprüft", never guessed.

## Template (each at most 12 lines)

Build:

```
Workflow agent-run, step build. Parameter: repo=fs-packages, branch=unreviewed/store-017, head=7b5cb6e, delta=-.
Auftrag: <was gebaut wird, 3-8 Zeilen, Entscheidungen des Nutzers im Wortlaut>.
Grenzen: <nur wenn von rules.md abweichend, sonst weglassen>.
```

Fix (after a review NEIN or a user finding):

```
Workflow bugfix, step reproduce, dann fix. Parameter: repo=fs-packages, branch=unreviewed/store-016-fix, head=7b5cb6e,
delta=8b3dcf3..7b5cb6e, finding="Neu laden funktioniert nicht zuverlaessig".
Befunde des Reviews: <Datei:Zeile, je eine Zeile>.
```

Review:

```
Workflow review, step read. Parameter: repo=fs-packages, branch=unreviewed/store-016, head=7b5cb6e,
delta=8b3dcf3..7b5cb6e, scope=B4, tests=reload_notices,window_draws.
Nutzerbefunde und Pruefpunkte: (a) <...> (b) <...> ... (nur die Sachfragen dieses Laufs).
Bericht: BERICHT.md.
```

Dossier:

```
Workflow dossier, step research. Parameter: frontend=fs-texts, repo=fs-documentation, branch=unreviewed/dossier-wiki.
Quellen und Vorbilder: <Namen/URLs, die erlaubt sind>. Schwerpunkt: <z. B. Kontextmenüs, Kürzel>.
```

Dossier format: every function list (table with the header cell `Funktion`, also in `bausteine.md`) has the required column
`unser Modul dafür` (our module that covers the function instead of a rebuild, e.g. workflows, messages, people + tasks;
`[neu?] <reason>` if none fits, `[unklar]` if open). Empty or missing: `scripts/dossier-gate` is red `dossier-modulspalte-fehlt`.

## Before / after: `rev-store-016`

Before (`prompts/rev-store-016.txt`, about 3 KB): role line, branch and delta, "schlank (<= 40 Tool-Aufrufe)", read
rules.md, the six user findings (a) to (f), seven numbered check points, the three gate commands with the "Bash einzeln, keine
&& ; |" rule, "nichts aendern ausser BERICHT.md", the report form (JA/NEIN for push and tag bound to the head, <= 16 lines
German, findings file:line).

After (about 1 KB, the same content, nothing lost):

```
Workflow review, step read. Parameter: repo=fs-packages, branch=unreviewed/store-016, head=7b5cb6e,
delta=8b3dcf3..7b5cb6e, scope=store-016 (B4), tests=reload_notices,window_draws.
Nutzerbefunde: (a) Neu laden unzuverlaessig - Ursache + Test; (b) Reload-Knopf view-refresh, Tooltip "Katalog neu laden", keine
Beschriftung; (c) Vorschau IST die Bestaetigung, Passwortabfrage angekuendigt; (d) Meldungen blenden aus, Schliessen, Verlauf;
(e) Start = Ueberblick, Programme = Liste, Zaehlung exakt; (f) Icons erst B5.
Pruefpunkte: Ursachen von (a) plausibel gefixt (Listing-Fehler leert offers; Panic laesst running haengen), Gegenproben;
Groesse/Kontrast von cell_button (16 px?); keine zweite Stufe in der Zustandsmaschine; Zeiten 6 s/20 s, Verlauf begrenzt;
window_draws unter Windows ohne GPU (cfg?); Version 0.0.16, CHANGELOG/README/DESIGN EN+DE.
```

What moved out of the order: the gates ([GATES]), the Bash rule ([BASH]), "only BERICHT.md" and "lean" ([REVIEW]), the report
form and the binding to the head ([REPORT]), the word rule ([WORTWAHL]); the check list by kind is in `review.yaml`, step
`read`. The size is measured, not guessed: `scripts/measure-prompts.py` shows the mean size per kind before and after the
switch (the table of the day is the "before" figure; run it again after some orders in the new form).

## Fehlerliste (TÜV principle) / Error list

A gate never stops at the first red: it collects ALL findings in `fehlerliste-<branch>.md` (folder `$FS_GATES_FEHLERLISTE_DIR`, default the scratch folder, never the repo tree): per finding step, severity, rc, the exact `nachpruefung:` commands and the first error lines. The order to the builder names the list; the builder works through it locally with `gates-complete --repo-dir . --nur-fehlerliste` (TEILPRÜFUNG: ticks `[x]`, no gate result) and then pushes. The branch CI still checks EVERYTHING; new findings go back on the list. An Opus delta order carries the list (`fehlerliste=<path>` in the order): only the conditions of the list and the diff since the last verdict are reviewed. Tag and ff only with a fully green CI at the exact head plus a JA.

Report form, gate proof ([GATE-BELEG]): the report of a worker carries the `gates-evidence:` lines of `scripts/gates.sh --like-ci <repo>` (head, UTC time, `CI-gleich: NEIN`, `lokal gelaufen`, `lokal NICHT gelaufen`); the proof is the branch CI at the exact head incl. windows, the report names its run id. A report without them is not finished. / Berichtsform, Gate-Beleg: der Worker-Bericht enthält die `gates-evidence:`-Zeilen; Beleg = Zweig-CI am genauen Kopf (inkl. windows), lokal steht nur, was gelaufen und was NICHT gelaufen ist; ein lokales "ja" gibt es nicht.
