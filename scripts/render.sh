#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat >&2 <<'USAGE'
Usage: scripts/render.sh <input.cdsl> [output-dir]

Transpiles a CDSL file to official Structurizr DSL, validates the workspace,
exports PlantUML, and renders PNG and SVG diagrams. A browsable static site is
written next to the images.

Requires Docker. The Structurizr and PlantUML images are pulled on first run.
USAGE
  exit 2
}

[ "$#" -ge 1 ] || usage
input=$1
[ -f "$input" ] || {
  echo "not a file: $input" >&2
  exit 1
}

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
stem=$(basename "$input")
stem=${stem%.compact.cdsl}
stem=${stem%.cdsl}
out=${2:-$root/build/render/$stem}
input_abs=$(cd "$(dirname "$input")" && pwd)/$(basename "$input")

command -v docker >/dev/null || {
  echo "docker is required" >&2
  exit 1
}
docker info >/dev/null 2>&1 || {
  echo "the Docker daemon is not running" >&2
  exit 1
}

echo "==> build"
cargo build --quiet --release --manifest-path "$root/Cargo.toml" -p diagrammer-cli

echo "==> transpile"
rm -rf "$out"
mkdir -p "$out/puml" "$out/diagrams" "$out/site"
"$root/target/release/diagrammer" check "$input_abs"
"$root/target/release/diagrammer" cdsl2dsl "$input_abs" > "$out/workspace.dsl"

structurizr() {
  docker run --rm -v "$out:/usr/local/structurizr" structurizr/structurizr "$@"
}

echo "==> validate"
structurizr validate -w workspace.dsl

echo "==> export plantuml"
structurizr export -w workspace.dsl -f plantuml -o puml

echo "==> export static site"
structurizr export -w workspace.dsl -f static -o site

echo "==> render png and svg"
docker run --rm -v "$out/puml:/data" plantuml/plantuml -tpng /data/*.puml
docker run --rm -v "$out/puml:/data" plantuml/plantuml -tsvg /data/*.puml
mv "$out"/puml/*.png "$out"/puml/*.svg "$out/diagrams/"

echo
echo "workspace: $out/workspace.dsl"
echo "diagrams:  $out/diagrams"
echo "site:      $out/site/index.html"
ls -1 "$out/diagrams"
