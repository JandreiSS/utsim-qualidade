#!/usr/bin/env bash
# A lista das bibliotecas Rust do executável, para a janela Créditos. Sem internet.
#
#   bash scripts/creditos.sh              gera crates/utsim-qualidade-app/creditos.json
#   bash scripts/creditos.sh --conferir   só diz se está em dia (o verificar.sh chama assim)
#
# O gerador (creditos.py) é um só para todos os apps e vem com a família, na tag do Cargo.toml.
# Em outro app, mude só PACOTE.

set -u
cd "$(dirname "$0")/.." || exit 1
PACOTE=utsim-qualidade-app

PY=$(command -v python3 || command -v python) || { echo "AVISO: sem Python, os créditos não foram conferidos" >&2; exit 0; }
# O python3 da loja do Windows existe sem funcionar.
"$PY" -c "" 2>/dev/null || PY=python
FAMILIA=$(cargo metadata --offline --format-version 1 | "$PY" -c '
import json, os, sys
for p in json.load(sys.stdin.buffer)["packages"]:
    if p["name"] == "utsim-ui-tema":
        print(os.path.join(os.path.dirname(p["manifest_path"]), "..", ".."))') || exit 1
exec "$PY" "$FAMILIA/scripts/creditos.py" --pacote "$PACOTE" --saida "crates/$PACOTE/creditos.json" "$@"
