#!/bin/sh
set -eu

usage() {
  cat >&2 <<'EOF'
Usage: c5 <command> [args...]

C5 commands:
  check <file>
  expand <file|->
  compact <file|->
  verify <dir>

Structurizr commands (-w <file.cdsl> and -w - are expanded automatically):
  validate, export, inspect, list, merge, push, pull, local, playground,
  server, branches, create, delete, lock, unlock, generate, version, help
EOF
}

if [ "$#" -eq 0 ]; then
  usage
  exit 2
fi

case "$1" in
  check|expand|compact|verify)
    exec /usr/local/bin/c5 "$@"
    ;;
  -h|--help|help)
    usage
    exit 0
    ;;
esac

tmp_dir=""
tmp_local=""

cleanup() {
  if [ -n "$tmp_local" ]; then
    OLD_IFS=$IFS
    IFS='
'
    for f in $tmp_local; do
      [ -e "$f" ] && rm -f "$f"
    done
    IFS=$OLD_IFS
  fi
  if [ -n "$tmp_dir" ] && [ -d "$tmp_dir" ]; then
    rm -rf "$tmp_dir"
  fi
}

trap cleanup EXIT INT TERM

ensure_tmp_dir() {
  if [ -z "$tmp_dir" ]; then
    tmp_dir=$(mktemp -d)
  fi
}

resolved=""
expand_workspace() {
  src=$1
  if [ "$src" = "-" ]; then
    ensure_tmp_dir
    out="$tmp_dir/workspace.dsl"
    /usr/local/bin/c5 expand - > "$out"
    resolved=$out
    return
  fi

  case "$src" in
    *.cdsl)
      dir=$(dirname "$src")
      base=$(basename "$src" .cdsl)
      probe="$dir/.c5-$$-${base}.dsl"
      if ( : > "$probe" ) 2>/dev/null; then
        out=$probe
        tmp_local="${tmp_local}
${out}"
      else
        ensure_tmp_dir
        out="$tmp_dir/${base}.dsl"
      fi
      /usr/local/bin/c5 expand "$src" > "$out"
      resolved=$out
      ;;
    *)
      resolved=$src
      ;;
  esac
}

if [ "$1" = "local" ]; then
  data_dir="."
  if [ "$#" -ge 2 ]; then
    case "$2" in
      -*) ;;
      *) data_dir=$2 ;;
    esac
  fi
  if [ -f "$data_dir/workspace.cdsl" ]; then
    if [ ! -f "$data_dir/workspace.dsl" ] || [ "$data_dir/workspace.cdsl" -nt "$data_dir/workspace.dsl" ]; then
      /usr/local/bin/c5 expand "$data_dir/workspace.cdsl" > "$data_dir/workspace.dsl"
    fi
  fi
  exec java -Dserver.port="${PORT:-8080}" -Dio.netty.noUnsafe=true --enable-native-access=ALL-UNNAMED -jar /usr/local/structurizr.war "$@"
fi

count=$#
i=0
expect_workspace=0
while [ "$i" -lt "$count" ]; do
  arg=$1
  shift
  i=$((i + 1))

  if [ "$expect_workspace" -eq 1 ]; then
    expect_workspace=0
    expand_workspace "$arg"
    set -- "$@" "$resolved"
    continue
  fi

  case "$arg" in
    -w|--workspace)
      expect_workspace=1
      set -- "$@" "$arg"
      ;;
    -w=*)
      expand_workspace "${arg#-w=}"
      set -- "$@" "-w" "$resolved"
      ;;
    --workspace=*)
      expand_workspace "${arg#--workspace=}"
      set -- "$@" "--workspace" "$resolved"
      ;;
    *)
      set -- "$@" "$arg"
      ;;
  esac
done

if [ -z "$tmp_dir" ] && [ -z "$tmp_local" ]; then
  exec java -Dserver.port="${PORT:-8080}" -Dio.netty.noUnsafe=true --enable-native-access=ALL-UNNAMED -jar /usr/local/structurizr.war "$@"
fi

java -Dserver.port="${PORT:-8080}" -Dio.netty.noUnsafe=true --enable-native-access=ALL-UNNAMED -jar /usr/local/structurizr.war "$@"
