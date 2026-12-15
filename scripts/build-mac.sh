#!/usr/bin/env bash
# クリップシェルフ（macOS）をビルドする。MacBook のターミナルで:
#   bash scripts/build-mac.sh          # .app と .dmg を作る
#   bash scripts/build-mac.sh --install # できた .app を /Applications に入れて起動する
# 待っているあいだは「回る印・段階・経過時間・いま何をしているか」を1行で出す。記録は build.log。
set -u
cd "$(dirname "$0")/.."
ROOT="$(pwd)"
LOG="$ROOT/build.log"
JOBS="${JOBS:-4}"
INSTALL=0
[ "${1:-}" = "--install" ] && INSTALL=1
echo "ビルド開始 $(date '+%Y-%m-%d %H:%M:%S')" > "$LOG"
TOTAL_START=$(date +%s)

fmt() { printf '%d:%02d' $(( $1 / 60 )) $(( $1 % 60 )); }

stage() { # stage 番号 名前 コマンド...
  local num="$1" name="$2"; shift 2
  local tmp; tmp="$(mktemp)"
  local start; start=$(date +%s)
  echo "===== $num $name =====" >> "$LOG"
  ( "$@" ) > "$tmp" 2>&1 &
  local pid=$! i=0 spin='|/-\'
  while kill -0 "$pid" 2>/dev/null; do
    i=$(( (i + 1) % 4 ))
    local n now
    n=$(grep -c '^ *Compiling ' "$tmp" 2>/dev/null || true)
    now=$(grep -v '^\s*$' "$tmp" | tail -n 1 | cut -c1-50)
    printf '\r%s [%s] %s  経過 %s  部品 %s 個目 / %-50s' "${spin:$i:1}" "$num" "$name" "$(fmt $(( $(date +%s) - start )))" "${n:-0}" "$now"
    sleep 0.25
  done
  wait "$pid"; local code=$?
  cat "$tmp" >> "$LOG"; rm -f "$tmp"
  printf '\r%*s\r' 120 ''
  if [ $code -ne 0 ]; then
    echo "[$num] $name 失敗（$(fmt $(( $(date +%s) - start )))）くわしくは build.log"
    tail -n 25 "$LOG"
    exit $code
  fi
  echo "[$num] $name 済み（$(fmt $(( $(date +%s) - start )))）"
}

command -v cargo >/dev/null || { echo "Rust がありません。https://rustup.rs の手順で入れてください"; exit 1; }
command -v npm >/dev/null || { echo "Node.js がありません。https://nodejs.org から入れてください"; exit 1; }

export CARGO_BUILD_JOBS="$JOBS"
if [ ! -d node_modules ]; then
  stage "1/2" "部品の準備（npm）" npm ci --no-audit --no-fund
else
  echo "[1/2] 部品の準備（npm） 済み（入っています）"
fi
stage "2/2" "本体のビルド（画面＋Rust、同時 $JOBS）" npx tauri build --bundles app,dmg

APP="$ROOT/src-tauri/target/release/bundle/macos/ClipShelf.app"
echo "できたもの: $APP"
ls "$ROOT/src-tauri/target/release/bundle/dmg/"*.dmg 2>/dev/null | sed 's/^/インストーラー: /'

if [ $INSTALL -eq 1 ]; then
  pkill -x ClipShelf 2>/dev/null || true
  rm -rf "/Applications/ClipShelf.app"
  cp -R "$APP" /Applications/
  open "/Applications/ClipShelf.app"
  echo "/Applications に入れて起動しました（メニューバーにいます）"
fi
echo "合計 $(fmt $(( $(date +%s) - TOTAL_START )))"
