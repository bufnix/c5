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
  watch <file.cdsl> [-o <output.dsl>]

Structurizr commands (-w <file.cdsl> and -w - are expanded automatically):
  validate, export, inspect, list, merge, push, pull, local, playground,
  server, branches, create, delete, lock, unlock, generate, version, help

Live preview:
  local [<file.cdsl>|<dir>]
EOF
}

if [ "$#" -eq 0 ]; then
  usage
  exit 2
fi

case "$1" in
  check|expand|compact|verify|watch)
    exec /usr/local/bin/c5 "$@"
    ;;
  -h|--help|help)
    usage
    exit 0
    ;;
esac

tmp_dir=""
tmp_local=""
watch_pid=""
java_pid=""

cleanup() {
  trap - EXIT INT TERM
  if [ -n "$watch_pid" ]; then
    kill "$watch_pid" 2>/dev/null || true
  fi
  if [ -n "$java_pid" ]; then
    kill "$java_pid" 2>/dev/null || true
  fi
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

find_cdsl_in_dir() {
  dir=$1
  if [ -f "$dir/workspace.cdsl" ]; then
    printf '%s' "$dir/workspace.cdsl"
    return
  fi
  found=""
  n=0
  for f in "$dir"/*.cdsl; do
    [ -f "$f" ] || continue
    found=$f
    n=$((n + 1))
  done
  if [ "$n" -eq 1 ]; then
    printf '%s' "$found"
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
  shift
  cdsl_src=""
  data_dir="."
  expect_w=0
  for arg in "$@"; do
    if [ "$expect_w" -eq 1 ]; then
      expect_w=0
      cdsl_src=$arg
      continue
    fi
    case "$arg" in
      -w|--workspace)
        expect_w=1
        ;;
      -w=*)
        cdsl_src=${arg#-w=}
        ;;
      --workspace=*)
        cdsl_src=${arg#--workspace=}
        ;;
      *.cdsl)
        cdsl_src=$arg
        ;;
      -*)
        ;;
      *)
        data_dir=$arg
        ;;
    esac
  done

  if [ -n "$cdsl_src" ]; then
    data_dir=$(dirname "$cdsl_src")
  else
    cdsl_src=$(find_cdsl_in_dir "$data_dir")
  fi

  if [ -n "$cdsl_src" ]; then
    dsl_out="$data_dir/workspace.dsl"
    /usr/local/bin/c5 expand "$cdsl_src" > "$dsl_out"
    export STRUCTURIZR_AUTOREFRESHINTERVAL="${STRUCTURIZR_AUTOREFRESHINTERVAL:-1000}"
    /usr/local/bin/c5 watch "$cdsl_src" -o "$dsl_out" &
    watch_pid=$!
    java -Dserver.port="${PORT:-8080}" -Dio.netty.noUnsafe=true --enable-native-access=ALL-UNNAMED -jar /usr/local/structurizr.war local "$data_dir" &
    java_pid=$!
    wait "$java_pid"
    exit $?
  fi

  exec java -Dserver.port="${PORT:-8080}" -Dio.netty.noUnsafe=true --enable-native-access=ALL-UNNAMED -jar /usr/local/structurizr.war local "$data_dir"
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
