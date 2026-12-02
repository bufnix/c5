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
  local [<file.cdsl>...|<dir>]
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
watch_pids=""
java_pid=""

cleanup() {
  trap - EXIT INT TERM
  if [ -n "$watch_pids" ]; then
    for pid in $watch_pids; do
      kill "$pid" 2>/dev/null || true
    done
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
  cdsl_files=""
  cdsl_count=0
  data_dir="."
  expect_w=0
  for arg in "$@"; do
    if [ "$expect_w" -eq 1 ]; then
      expect_w=0
      cdsl_files="${cdsl_files}${cdsl_files:+
}${arg}"
      cdsl_count=$((cdsl_count + 1))
      continue
    fi
    case "$arg" in
      -w|--workspace)
        expect_w=1
        ;;
      -w=*)
        val=${arg#-w=}
        cdsl_files="${cdsl_files}${cdsl_files:+
}${val}"
        cdsl_count=$((cdsl_count + 1))
        ;;
      --workspace=*)
        val=${arg#--workspace=}
        cdsl_files="${cdsl_files}${cdsl_files:+
}${val}"
        cdsl_count=$((cdsl_count + 1))
        ;;
      *.cdsl)
        cdsl_files="${cdsl_files}${cdsl_files:+
}${arg}"
        cdsl_count=$((cdsl_count + 1))
        ;;
      -*)
        ;;
      *)
        data_dir=$arg
        ;;
    esac
  done

  if [ "$cdsl_count" -eq 0 ]; then
    for f in "$data_dir"/*.cdsl; do
      [ -f "$f" ] || continue
      cdsl_files="${cdsl_files}${cdsl_files:+
}${f}"
      cdsl_count=$((cdsl_count + 1))
    done
  fi

  if [ "$cdsl_count" -gt 0 ]; then
    ensure_tmp_dir
    export STRUCTURIZR_AUTOREFRESHINTERVAL="${STRUCTURIZR_AUTOREFRESHINTERVAL:-1000}"

    if [ "$cdsl_count" -eq 1 ]; then
      dsl_out="$tmp_dir/workspace.dsl"
      /usr/local/bin/c5 expand "$cdsl_files" > "$dsl_out"
      /usr/local/bin/c5 watch "$cdsl_files" -o "$dsl_out" &
      watch_pids="$!"
    else
      export STRUCTURIZR_WORKSPACES="${STRUCTURIZR_WORKSPACES:-*}"
      idx=1
      OLD_IFS=$IFS
      IFS='
'
      for src in $cdsl_files; do
        IFS=$OLD_IFS
        base=$(basename "$src" .cdsl)
        slug=$(printf '%s' "$base" | tr -cs 'A-Za-z0-9_-' '-' | sed 's/^-*//; s/-*$//')
        if [ -n "$slug" ]; then
          ws_dir="$tmp_dir/${idx}-${slug}"
        else
          ws_dir="$tmp_dir/${idx}"
        fi
        mkdir -p "$ws_dir"
        dsl_out="$ws_dir/workspace.dsl"
        /usr/local/bin/c5 expand "$src" > "$dsl_out"
        /usr/local/bin/c5 watch "$src" -o "$dsl_out" &
        watch_pids="${watch_pids}${watch_pids:+ }$!"
        idx=$((idx + 1))
        IFS='
'
      done
      IFS=$OLD_IFS
    fi

    java -Dserver.port="${PORT:-8080}" -Dio.netty.noUnsafe=true --enable-native-access=ALL-UNNAMED -jar /usr/local/structurizr.war local "$tmp_dir" &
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
