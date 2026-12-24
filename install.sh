#!/usr/bin/env bash
set -eu
if (set -o pipefail) 2>/dev/null; then
  set -o pipefail
fi

REPO="Irithell/charify"
BASE_URL="https://github.com/${REPO}/releases/latest/download"
tmp_dir=""

usage() {
  echo "Usage: install.sh [--lite | --networks]"
  echo "  (no option)  Install charify with the neural networks"
  echo "  --lite       Install charify without the neural networks"
  echo "  --networks   Install only the neural networks, for a lite charify"
}

detect_os() {
  local uname_s
  uname_s="$(uname -s | tr '[:upper:]' '[:lower:]')"
  case "$uname_s" in
    linux*) echo "linux" ;;
    darwin*) echo "darwin" ;;
    *)
      echo "Unsupported OS: $uname_s" >&2
      exit 1
      ;;
  esac
}

detect_arch() {
  local uname_m
  uname_m="$(uname -m)"
  case "$uname_m" in
    x86_64|amd64) echo "amd64" ;;
    aarch64|arm64) echo "arm64" ;;
    *)
      echo "Unsupported architecture: $uname_m" >&2
      exit 1
      ;;
  esac
}

resolve_install_dir() {
  if [ -n "${CHARIFY_INSTALL_DIR:-}" ]; then
    echo "$CHARIFY_INSTALL_DIR"
    return
  fi

  if [ -n "${PREFIX:-}" ] && [ -d "${PREFIX}/bin" ] && [ -w "${PREFIX}/bin" ]; then
    echo "${PREFIX}/bin"
    return
  fi

  if [ -d "/usr/local/bin" ] && [ -w "/usr/local/bin" ]; then
    echo "/usr/local/bin"
    return
  fi

  echo "${HOME}/.local/bin"
}

# The same folder where charify looks for them.
resolve_networks_dir() {
  echo "${CHARIFY_NETWORKS_DIR:-${XDG_DATA_HOME:-${HOME}/.local/share}/charify/networks}"
}

verify_checksum() {
  local file="$1"
  local expected_file="$2"
  local asset_name="$3"

  local expected
  expected="$(awk -v target="$asset_name" 'NF >= 2 && $NF == target { print $1; exit }' "$expected_file")"
  if [ -z "$expected" ]; then
    echo "Checksum entry not found for ${asset_name}" >&2
    exit 1
  fi

  local actual=""
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$file" | awk '{print $1}')"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "$file" | awk '{print $1}')"
  else
    echo "sha256sum or shasum is needed to verify the download" >&2
    exit 1
  fi

  if [ "$actual" != "$expected" ]; then
    echo "Checksum mismatch for ${asset_name}: expected ${expected}, got ${actual}" >&2
    exit 1
  fi
}

download() {
  local asset_name="$1"
  echo "Downloading ${asset_name} from ${REPO}..."
  curl -fsSL "${BASE_URL}/${asset_name}" -o "${tmp_dir}/${asset_name}"
  curl -fsSL "${BASE_URL}/checksums.sha256" -o "${tmp_dir}/checksums.sha256"
  verify_checksum "${tmp_dir}/${asset_name}" "${tmp_dir}/checksums.sha256" "${asset_name}"
}

install_program() {
  local asset_name="$1" os arch install_dir
  os="$(detect_os)"
  arch="$(detect_arch)"
  if [ "${os}-${arch}" = "darwin-arm64" ]; then
    echo "There is no release for macOS on Apple Silicon" >&2
    exit 1
  fi
  asset_name="${asset_name}-${os}-${arch}"
  install_dir="$(resolve_install_dir)"
  download "$asset_name"

  mkdir -p "$install_dir"
  chmod +x "${tmp_dir}/${asset_name}"
  mv "${tmp_dir}/${asset_name}" "${install_dir}/charify"

  echo "Installed charify to ${install_dir}/charify"
  if ! echo ":${PATH}:" | grep -q ":${install_dir}:"; then
    echo "Add ${install_dir} to your PATH:"
    echo "  export PATH=\"${install_dir}:\$PATH\""
  fi
}

install_networks() {
  local networks_dir
  networks_dir="$(resolve_networks_dir)"
  download "charify-networks.tar.gz"

  mkdir -p "$networks_dir"
  tar -xzf "${tmp_dir}/charify-networks.tar.gz" -C "$networks_dir"
  echo "Installed the neural networks to ${networks_dir}"
}

main() {
  if [ "$#" -gt 1 ]; then
    usage >&2
    exit 1
  fi

  trap 'if [ -n "${tmp_dir:-}" ]; then rm -rf "$tmp_dir"; fi' EXIT
  tmp_dir=$(mktemp -d)

  case "${1:-}" in
    "") install_program "charify" ;;
    --lite) install_program "charify-lite" ;;
    --networks) install_networks ;;
    -h|--help) usage ;;
    *)
      usage >&2
      exit 1
      ;;
  esac
}

main "$@"
