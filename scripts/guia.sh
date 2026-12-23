#!/usr/bin/env bash
# Gera um guia de uso: segue os passos dele no app sem janela, tira as capturas e monta o
# HTML (um arquivo só) e o PDF.
#   scripts/guia.sh <pasta de saída> <unidade de exemplo>
set -euo pipefail
cd "$(dirname "$0")/.."
SAIDA="$1"
EXEMPLO="$2"
GUIA="docs/guias/fluxo-principal"
NOME="guia-da-nao-conformidade-ao-relatorio"

# As capturas mostram esta pasta; ela é criada e apagada aqui.
PASTA="C:/Qualidade"
if [ -e "$PASTA" ]; then
  echo "A pasta $PASTA já existe: apague ou mova antes." >&2
  exit 1
fi
trap 'rm -rf "$PASTA"' EXIT
UTSIM_GUIA="$PWD/$GUIA/imagens" UTSIM_GUIA_PASTA='C:\Qualidade' UTSIM_GUIA_EXEMPLO="$EXEMPLO" \
  cargo test -q -p utsim-qualidade-app --test guia_fluxo

mkdir -p "$SAIDA"
python - "$GUIA" "$SAIDA/$NOME.html" <<'PY'
import base64, pathlib, re, sys
guia = pathlib.Path(sys.argv[1])
html = (guia / "guia.html").read_text(encoding="utf-8")
def embutir(m):
    dados = base64.b64encode((guia / m[1]).read_bytes()).decode()
    return f'src="data:image/png;base64,{dados}"'
html = re.sub(r'src="(imagens/[^"]+)"', embutir, html)
pathlib.Path(sys.argv[2]).write_text(html, encoding="utf-8", newline="\n")
PY
powershell -NoProfile -File scripts/html-para-pdf.ps1 "$SAIDA/$NOME.html" "$SAIDA/$NOME.pdf"
rm -rf "$SAIDA/unidade-exemplo"
cp -r "$EXEMPLO" "$SAIDA/unidade-exemplo"
echo "Pronto em $SAIDA"
