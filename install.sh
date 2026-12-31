#!/usr/bin/env sh
set -eu

REPO="m1nem/auroramp"
REPO_URL="https://github.com/$REPO"
RELEASES_URL="$REPO_URL/releases"
API_BASE="https://api.github.com/repos/$REPO/releases"

TAG=""
METHOD="auto"
UNINSTALL=0
ASSUME_YES=0
DRY_RUN=0

OS=""
ARCH_RAW=""
ARCH_KIND=""
RUN_ROOT=""
VAR_RUN_ROOT=""
ETC_ROOT=""
INIT_SYSTEM=""
DISTRO_ID=""
DISTRO_LIKE=""
DISTRO_NAME=""
DISTRO_VARIANT=""
LIBC="glibc"
IS_MUSL=0
IS_NIXOS=0
PKG_MANAGER=""
PKG_TOOL=""
METHOD_REASON=""
EFFECTIVE_METHOD="auto"
IS_ROOT=0
PRIV_TOOL=""
HAS_TTY_DEV=0
HAS_INTERACTIVE=0
STAGING_DIR=""
MOUNT_DIR=""
DMG_ATTACHED=0
RELEASE_TAG=""
RELEASE_VERSION=""
RELEASE_META=""
ASSET_NAME=""
ASSET_URL=""
CHECKSUM_NAME=""
CHECKSUM_URL=""
DOWNLOADED_FILE=""
INSTALL_METHOD=""
INSTALL_VERSION=""
INSTALL_PATH=""
ACTION_CONFIRMED=0
SAME_VERSION=0

usage() {
  cat <<'EOF'
AuroraMP installer for Linux and macOS

Usage:
  install.sh [options]

Options:
  --tag <tag>       Install a specific GitHub release tag (for example v1.8.0).
                    Defaults to the latest release.
  --method <name>   Installation method: auto, pacman, deb, rpm, rpm-ostree,
                    flatpak, appimage, tarball, or dmg. Default: auto.
  --uninstall       Remove an existing AuroraMP installation.
  --yes, -y         Accept confirmations non-interactively.
  --dry-run         Detect the system and print planned actions without
                    changing anything or requiring root.
  --help, -h        Show this help.

Linux:
  Native packages are selected when available (pacman, apt/dpkg, dnf/yum/zypper,
  rpm-ostree). Flatpak, AppImage, and portable tarball fallbacks work without
  root. AuroraMP runs as a normal desktop user app; no daemon or init service
  setup is performed on systemd, dinit, runit, s6, openrc, sysvinit, shepherd,
  or any other init system.

macOS:
  Installs the Apple Silicon or Intel DMG into /Applications (or ~/Applications
  when /Applications is not writable).

Windows:
  This script does not install AuroraMP on Windows. Use setup.exe from:
  https://github.com/m1nem/auroramp/releases/latest
EOF
}

info() {
  printf '==> %s\n' "$*"
}

note() {
  printf '  - %s\n' "$*"
}

warn() {
  printf 'warning: %s\n' "$*" >&2
}

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

have() {
  command -v "$1" >/dev/null 2>&1
}

strip_quotes() {
  sed -e 's/^"//' -e 's/"$//' -e "s/^'//" -e "s/'$//"
}

cleanup() {
  if [ "${DMG_ATTACHED:-0}" = "1" ] && [ -n "${MOUNT_DIR:-}" ]; then
    hdiutil detach -quiet "$MOUNT_DIR" >/dev/null 2>&1 || \
      hdiutil detach -quiet -force "$MOUNT_DIR" >/dev/null 2>&1 || true
    DMG_ATTACHED=0
  fi
  if [ -n "${STAGING_DIR:-}" ] && [ -d "$STAGING_DIR" ]; then
    rm -rf "$STAGING_DIR" 2>/dev/null || true
  fi
}

detect_interactive() {
  HAS_TTY_DEV=0
  if [ -r /dev/tty ] && ( : < /dev/tty ) 2>/dev/null; then
    HAS_TTY_DEV=1
  fi
  HAS_INTERACTIVE=0
  if [ "$HAS_TTY_DEV" = "1" ] || [ -t 0 ]; then
    HAS_INTERACTIVE=1
  fi
}

confirm() {
  _prompt=$1
  if [ "$ASSUME_YES" = "1" ]; then
    return 0
  fi
  if [ "$HAS_TTY_DEV" = "1" ]; then
    printf '%s [y/N] ' "$_prompt" > /dev/tty 2>/dev/null || return 1
    if ! IFS= read -r _reply < /dev/tty 2>/dev/null; then
      return 1
    fi
  elif [ -t 0 ]; then
    printf '%s [y/N] ' "$_prompt"
    if ! IFS= read -r _reply; then
      return 1
    fi
  else
    return 1
  fi
  case "$_reply" in
    y|Y|yes|YES|Yes) return 0 ;;
    *) return 1 ;;
  esac
}

require_confirm() {
  _message=$1
  if [ "$ASSUME_YES" = "1" ]; then
    return 0
  fi
  if [ "$HAS_INTERACTIVE" != "1" ]; then
    die "Confirmation required in non-interactive mode; rerun with --yes. ($_message)"
  fi
  if confirm "$_message"; then
    return 0
  fi
  info "Cancelled."
  exit 0
}

parse_args() {
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --tag)
        [ "$#" -ge 2 ] || die "--tag requires a value"
        TAG=$2
        shift 2
        ;;
      --tag=*)
        TAG=${1#--tag=}
        [ -n "$TAG" ] || die "--tag requires a non-empty value"
        shift
        ;;
      --method)
        [ "$#" -ge 2 ] || die "--method requires a value"
        METHOD=$2
        shift 2
        ;;
      --method=*)
        METHOD=${1#--method=}
        shift
        ;;
      --uninstall)
        UNINSTALL=1
        shift
        ;;
      --yes|-y)
        ASSUME_YES=1
        shift
        ;;
      --dry-run)
        DRY_RUN=1
        shift
        ;;
      --help|-h)
        usage
        exit 0
        ;;
      --)
        shift
        break
        ;;
      -*)
        die "Unknown option: $1 (try --help)"
        ;;
      *)
        die "Unexpected argument: $1 (try --help)"
        ;;
    esac
  done
  [ "$#" -eq 0 ] || die "Unexpected argument: $1 (try --help)"
  case "$METHOD" in
    auto|pacman|deb|rpm|rpm-ostree|flatpak|appimage|tarball|dmg) ;;
    *) die "Unsupported method '$METHOD' (expected auto, pacman, deb, rpm, rpm-ostree, flatpak, appimage, tarball, or dmg)" ;;
  esac
  if [ -n "$TAG" ]; then
    case "$TAG" in
      *[!A-Za-z0-9._-]*) die "Invalid release tag '$TAG'" ;;
    esac
  fi
}

detect_os() {
  OS="${AURORAMP_UNAME_S:-$(uname -s)}"
  case "$OS" in
    MINGW*|MSYS*|CYGWIN*|Windows_NT|windows*)
      info "Windows is not supported by this installer."
      info "Download the AuroraMP setup.exe from: $RELEASES_URL/latest"
      exit 0
      ;;
    Linux|Darwin) ;;
    *)
      die "Unsupported operating system '$OS'. This installer supports Linux and macOS; Windows users should download setup.exe from $RELEASES_URL/latest."
      ;;
  esac
}

detect_arch() {
  ARCH_RAW="${AURORAMP_UNAME_M:-$(uname -m)}"
  case "$ARCH_RAW" in
    x86_64|amd64|x64) ARCH_KIND="x86_64" ;;
    aarch64|arm64) ARCH_KIND="aarch64" ;;
    *) ARCH_KIND="$ARCH_RAW" ;;
  esac
  if [ "$OS" = "Darwin" ] && [ "$ARCH_KIND" = "x86_64" ]; then
    _arm64="${AURORAMP_HW_ARM64:-}"
    if [ -z "$_arm64" ] && have sysctl; then
      _arm64=$(sysctl -n hw.optional.arm64 2>/dev/null || true)
    fi
    if [ "$_arm64" = "1" ]; then
      ARCH_KIND="aarch64"
    fi
  fi
  if [ "$OS" = "Linux" ] && [ "$ARCH_KIND" != "x86_64" ]; then
    die "No prebuilt AuroraMP Linux asset exists for architecture '$ARCH_RAW' (only x86_64 is published). On ARM Linux, build from source or use a distribution package when available."
  fi
}

detect_init() {
  if [ -n "${AURORAMP_PROC1_COMM:-}" ]; then
    _p1="$AURORAMP_PROC1_COMM"
  elif [ -r /proc/1/comm ]; then
    _p1=$(tr -d '\r\n' < /proc/1/comm 2>/dev/null || true)
  else
    _p1=""
  fi
  if [ -d "$RUN_ROOT/dinit" ] || { [ -d "$ETC_ROOT/dinit.d" ] && have dinitctl; }; then
    INIT_SYSTEM="dinit"
  elif [ -d "$RUN_ROOT/runit" ] || [ "$_p1" = "runit" ] || [ "$_p1" = "runsvdir" ]; then
    INIT_SYSTEM="runit"
  elif [ -d "$RUN_ROOT/s6" ] || [ -d "$RUN_ROOT/s6-rc" ] || [ "$_p1" = "s6-svscan" ]; then
    INIT_SYSTEM="s6"
  elif [ -d "$RUN_ROOT/openrc" ]; then
    INIT_SYSTEM="openrc"
  elif [ -d "$RUN_ROOT/systemd/system" ]; then
    INIT_SYSTEM="systemd"
  elif [ "$_p1" = "shepherd" ] || [ -d "$VAR_RUN_ROOT/shepherd" ]; then
    INIT_SYSTEM="shepherd"
  elif [ -e "$RUN_ROOT/initctl" ] || { [ -f "$ETC_ROOT/inittab" ] && [ "$_p1" = "init" ]; }; then
    INIT_SYSTEM="sysvinit"
  elif [ -n "$_p1" ]; then
    INIT_SYSTEM="unknown/custom ($_p1)"
  else
    INIT_SYSTEM="unknown/custom"
  fi
}

detect_distro() {
  _os_release="${AURORAMP_OS_RELEASE_FILE:-/etc/os-release}"
  DISTRO_ID=""
  DISTRO_LIKE=""
  DISTRO_NAME=""
  DISTRO_VARIANT=""
  if [ -r "$_os_release" ]; then
    DISTRO_ID=$(awk -F= '$1=="ID"{sub(/^[^=]*=/,""); print; exit}' "$_os_release" | strip_quotes | tr '[:upper:]' '[:lower:]')
    DISTRO_LIKE=$(awk -F= '$1=="ID_LIKE"{sub(/^[^=]*=/,""); print; exit}' "$_os_release" | strip_quotes | tr '[:upper:]' '[:lower:]')
    DISTRO_VARIANT=$(awk -F= '$1=="VARIANT_ID"{sub(/^[^=]*=/,""); print; exit}' "$_os_release" | strip_quotes | tr '[:upper:]' '[:lower:]')
    DISTRO_NAME=$(awk -F= '$1=="PRETTY_NAME"{sub(/^[^=]*=/,""); print; exit}' "$_os_release" | strip_quotes)
  fi
  [ -n "$DISTRO_NAME" ] || DISTRO_NAME="${DISTRO_ID:-Linux}"
  IS_NIXOS=0
  case " $DISTRO_ID $DISTRO_LIKE " in
    *" nixos "*) IS_NIXOS=1 ;;
  esac
}

detect_libc() {
  LIBC="glibc"
  IS_MUSL=0
  if ls /lib/ld-musl-*.so.* >/dev/null 2>&1; then
    IS_MUSL=1
    LIBC="musl"
  elif have ldd; then
    if ldd --version 2>&1 | grep -qi musl; then
      IS_MUSL=1
      LIBC="musl"
    fi
  fi
}

detect_package_manager() {
  PKG_MANAGER=""
  PKG_TOOL=""
  METHOD_REASON=""
  [ "$OS" = "Linux" ] || return 0
  _family=" $DISTRO_ID $DISTRO_LIKE $DISTRO_VARIANT "
  case "$_family" in
    *" artix "*|*" arch "*|*" cachyos "*|*" endeavouros "*|*" manjaro "*|*" garuda "*|*" arcolinux "*)
      if have pacman; then
        PKG_MANAGER="pacman"
        PKG_TOOL="pacman"
      fi
      ;;
    *" debian "*|*" ubuntu "*|*" devuan "*|*" linuxmint "*|*" pop "*|*" mx "*|*" antix "*)
      if have apt-get; then
        PKG_MANAGER="deb"
        PKG_TOOL="apt-get"
      elif have dpkg; then
        PKG_MANAGER="deb"
        PKG_TOOL="dpkg"
      fi
      ;;
    *" bazzite "*|*" silverblue "*|*" kinoite "*|*" bluefin "*|*" aurora "*)
      if have rpm-ostree; then
        PKG_MANAGER="rpm-ostree"
        PKG_TOOL="rpm-ostree"
      fi
      ;;
    *" fedora "*|*" nobara "*|*" rhel "*|*" centos "*|*" alma "*|*" rocky "*|*" opensuse "*|*" suse "*|*" sles "*)
      if [ -e "$RUN_ROOT/ostree-booted" ] && have rpm-ostree; then
        PKG_MANAGER="rpm-ostree"
        PKG_TOOL="rpm-ostree"
      else
        case "$_family" in
          *" opensuse "*|*" suse "*|*" sles "*)
            if have zypper; then
              PKG_MANAGER="rpm"
              PKG_TOOL="zypper"
            fi
            ;;
        esac
        if [ -z "$PKG_MANAGER" ]; then
          if have dnf; then
            PKG_MANAGER="rpm"
            PKG_TOOL="dnf"
          elif have yum; then
            PKG_MANAGER="rpm"
            PKG_TOOL="yum"
          elif have zypper; then
            PKG_MANAGER="rpm"
            PKG_TOOL="zypper"
          fi
        fi
      fi
      ;;
  esac
  if [ -z "$PKG_MANAGER" ]; then
    if [ "$IS_MUSL" = "1" ] || [ "$IS_NIXOS" = "1" ]; then
      if have flatpak; then
        PKG_MANAGER="flatpak"
        PKG_TOOL="flatpak"
        METHOD_REASON="Flatpak fallback for musl/NixOS"
      fi
    else
      if have flatpak; then
        PKG_MANAGER="flatpak"
        PKG_TOOL="flatpak"
        METHOD_REASON="Flatpak fallback"
      elif [ "$ARCH_KIND" = "x86_64" ]; then
        PKG_MANAGER="appimage"
        PKG_TOOL="appimage"
        METHOD_REASON="AppImage fallback"
      fi
    fi
  fi
}

resolve_method() {
  METHOD_REASON="${METHOD_REASON:-}"
  if [ "$OS" = "Darwin" ]; then
    case "$METHOD" in
      auto|dmg)
        EFFECTIVE_METHOD="dmg"
        PKG_MANAGER=""
        PKG_TOOL=""
        ;;
      *)
        die "--method $METHOD is for Linux; on macOS use dmg or leave --method auto."
        ;;
    esac
    return 0
  fi
  case "$METHOD" in
    auto)
      if [ -n "$PKG_MANAGER" ]; then
        EFFECTIVE_METHOD="$PKG_MANAGER"
      elif [ "$IS_MUSL" = "1" ] || [ "$IS_NIXOS" = "1" ]; then
        die "Detected ${LIBC}/NixOS without Flatpak. AuroraMP's prebuilt Linux binaries target glibc; install Flatpak (recommended), or rerun with an explicit --method appimage or --method tarball if you understand the glibc compatibility risk."
      else
        die "No supported native package manager or fallback was detected. Install Flatpak, or rerun with --method appimage or --method tarball."
      fi
      ;;
    pacman)
      have pacman || die "Selected --method pacman, but pacman is not installed."
      EFFECTIVE_METHOD="pacman"
      PKG_TOOL="pacman"
      ;;
    deb)
      if have apt-get; then
        PKG_TOOL="apt-get"
      elif have dpkg; then
        PKG_TOOL="dpkg"
      else
        die "Selected --method deb, but neither apt-get nor dpkg is installed."
      fi
      EFFECTIVE_METHOD="deb"
      ;;
    rpm)
      if have dnf; then
        PKG_TOOL="dnf"
      elif have yum; then
        PKG_TOOL="yum"
      elif have zypper; then
        PKG_TOOL="zypper"
      else
        die "Selected --method rpm, but none of dnf, yum, or zypper is installed."
      fi
      EFFECTIVE_METHOD="rpm"
      ;;
    rpm-ostree)
      have rpm-ostree || die "Selected --method rpm-ostree, but rpm-ostree is not installed."
      EFFECTIVE_METHOD="rpm-ostree"
      PKG_TOOL="rpm-ostree"
      ;;
    flatpak)
      have flatpak || die "Selected --method flatpak, but flatpak is not installed."
      EFFECTIVE_METHOD="flatpak"
      PKG_TOOL="flatpak"
      ;;
    appimage)
      EFFECTIVE_METHOD="appimage"
      PKG_TOOL="appimage"
      ;;
    tarball)
      EFFECTIVE_METHOD="tarball"
      PKG_TOOL="tarball"
      ;;
    dmg)
      die "--method dmg is only valid on macOS."
      ;;
  esac
  if [ "$IS_MUSL" = "1" ] || [ "$IS_NIXOS" = "1" ]; then
    if [ "$EFFECTIVE_METHOD" = "appimage" ] || [ "$EFFECTIVE_METHOD" = "tarball" ]; then
      warn "Detected ${LIBC}/NixOS: AuroraMP's prebuilt Linux binary targets glibc and may not run here. Flatpak is recommended when available."
    fi
  fi
}

detect_privilege_tool() {
  if [ "$(id -u)" = "0" ]; then
    IS_ROOT=1
    PRIV_TOOL="root"
    return 0
  fi
  IS_ROOT=0
  if have sudo; then
    PRIV_TOOL="sudo"
  elif have doas; then
    PRIV_TOOL="doas"
  else
    PRIV_TOOL="none"
  fi
}

download_stdout() {
  _url=$1
  if have curl; then
    curl -fsSL --retry 3 --retry-delay 1 --connect-timeout 20 "$_url"
  elif have wget; then
    wget -qO- --tries=3 --timeout=30 "$_url"
  else
    die "Neither curl nor wget is installed; cannot download AuroraMP."
  fi
}

download_file() {
  _url=$1
  _dest=$2
  if have curl; then
    curl -fsSL --retry 3 --retry-delay 1 --connect-timeout 20 -o "$_dest" "$_url"
  elif have wget; then
    wget -q --tries=3 --timeout=30 -O "$_dest" "$_url"
  else
    die "Neither curl nor wget is installed; cannot download AuroraMP."
  fi
}

url_exists() {
  _url=$1
  if have curl; then
    curl -fsSIL --retry 2 --retry-delay 1 --connect-timeout 15 -o /dev/null "$_url" >/dev/null 2>&1
  elif have wget; then
    wget --spider -q --tries=2 --timeout=20 "$_url" >/dev/null 2>&1
  else
    return 1
  fi
}

resolve_latest_tag_fallback() {
  if have curl; then
    _effective=$(curl -fsSL -o /dev/null -w '%{url_effective}' "$RELEASES_URL/latest" 2>/dev/null || true)
  else
    _effective=$(wget --server-response --max-redirect=0 -O /dev/null "$RELEASES_URL/latest" 2>&1 | awk 'tolower($1)=="location:" {gsub(/\r$/,"",$2); loc=$2} END {print loc}')
  fi
  _tag=${_effective##*/}
  _tag=${_tag%%\?*}
  _tag=${_tag%%#*}
  case "$_tag" in
    ""|latest|*[!A-Za-z0-9._-]*)
      die "Could not determine the latest release tag from GitHub."
      ;;
  esac
  printf '%s\n' "$_tag"
}

parse_release_json() {
  _json=$1
  if have python3; then
    python3 - "$_json" > "$RELEASE_META" <<'PY'
import json
import sys

try:
    with open(sys.argv[1], "r", encoding="utf-8") as handle:
        data = json.load(handle)
except Exception:
    sys.exit(1)
tag = data.get("tag_name") or ""
if not tag:
    sys.exit(1)
print("TAG\t" + tag)
for asset in data.get("assets") or []:
    name = asset.get("name") or ""
    url = asset.get("browser_download_url") or ""
    if name and url:
        print("ASSET\t" + name + "\t" + url)
PY
  else
    awk '
      function extract(rec, key,    re, s) {
        re = "\"" key "\"[[:space:]]*:[[:space:]]*\"[^\"]*\""
        if (match(rec, re)) {
          s = substr(rec, RSTART, RLENGTH)
          sub("^\"" key "\"[[:space:]]*:[[:space:]]*\"", "", s)
          sub(/"$/, "", s)
          return s
        }
        return ""
      }
      BEGIN { tag=""; name="" }
      {
        line=$0
        gsub(/},[[:blank:]]*[{]/, "}\n{", line)
        gsub(/"assets"[[:blank:]]*:[[:blank:]]*\[[{]/, "\"assets\":[\n{", line)
        n = split(line, parts, "\n")
        for (i=1; i<=n; i++) {
          rec=parts[i]
          if (tag == "" && index(rec, "\"tag_name\"")) {
            v = extract(rec, "tag_name")
            if (v != "") {
              tag=v
              print "TAG\t" v
            }
          }
          if (index(rec, "\"name\"")) {
            v = extract(rec, "name")
            if (v != "") name=v
          }
          if (index(rec, "\"browser_download_url\"")) {
            v = extract(rec, "browser_download_url")
            if (v != "" && name != "") print "ASSET\t" name "\t" v
          }
        }
      }
      END { if (tag == "") exit 1 }
    ' "$_json" > "$RELEASE_META"
  fi
}

fetch_release_assets_html() {
  download_stdout "$REPO_URL/releases/expanded_assets/$RELEASE_TAG" > "$STAGING_DIR/assets.html" 2>/dev/null || return 1
  [ -s "$STAGING_DIR/assets.html" ] || return 1
  sed -n 's/.*href="\([^"]*\/releases\/download\/[^"]*\)".*/\1/p' "$STAGING_DIR/assets.html" | while IFS= read -r _path; do
    case "$_path" in
      *"/releases/download/$RELEASE_TAG/"*)
        _name=${_path##*/}
        _name=${_name%%\?*}
        case "$_path" in
          http*) _url=$_path ;;
          /*) _url="https://github.com$_path" ;;
          *) _url="$REPO_URL/$_path" ;;
        esac
        printf 'ASSET\t%s\t%s\n' "$_name" "$_url" >> "$RELEASE_META"
        ;;
    esac
  done
}

fetch_release_metadata() {
  RELEASE_META="$STAGING_DIR/release-meta.tsv"
  : > "$RELEASE_META"
  _api_url="$API_BASE/latest"
  if [ -n "$TAG" ]; then
    _api_url="$API_BASE/tags/$TAG"
  fi
  if download_stdout "$_api_url" > "$STAGING_DIR/release.json" 2>/dev/null && [ -s "$STAGING_DIR/release.json" ] && parse_release_json "$STAGING_DIR/release.json"; then
    RELEASE_TAG=$(awk -F '\t' '$1=="TAG" {print $2; exit}' "$RELEASE_META")
  else
    warn "GitHub API lookup failed; falling back to the release redirect and asset page."
    if [ -n "$TAG" ]; then
      RELEASE_TAG="$TAG"
    else
      RELEASE_TAG=$(resolve_latest_tag_fallback)
    fi
    : > "$RELEASE_META"
    printf 'TAG\t%s\n' "$RELEASE_TAG" >> "$RELEASE_META"
    fetch_release_assets_html || true
  fi
  [ -n "$RELEASE_TAG" ] || die "Could not resolve a GitHub release tag."
  RELEASE_VERSION=${RELEASE_TAG#v}
}

select_asset_from_meta() {
  ASSET_NAME=""
  ASSET_URL=""
  _ver="$RELEASE_VERSION"
  case "$EFFECTIVE_METHOD" in
    pacman)
      _selection=$(awk -F '\t' -v ver="$_ver" '
        $1=="ASSET" && index($2,"auroramp-" ver "-")==1 && $2 ~ /-x86_64\.pkg\.tar\.zst$/ {print $2 "|" $3; exit}
      ' "$RELEASE_META")
      ;;
    deb)
      _selection=$(awk -F '\t' -v ver="$_ver" '
        $1=="ASSET" && index($2,"auroramp_" ver)==1 && $2 ~ /_amd64\.deb$/ {print $2 "|" $3; exit}
      ' "$RELEASE_META")
      ;;
    rpm|rpm-ostree)
      _selection=$(awk -F '\t' -v ver="$_ver" '
        $1=="ASSET" && index($2,"auroramp-" ver "-")==1 && $2 ~ /\.x86_64\.rpm$/ {print $2 "|" $3; exit}
      ' "$RELEASE_META")
      ;;
    appimage)
      _selection=$(awk -F '\t' -v ver="$_ver" '
        $1=="ASSET" && index($2,"auroramp-" ver "-")==1 && $2 ~ /-x86_64\.AppImage$/ {print $2 "|" $3; exit}
      ' "$RELEASE_META")
      ;;
    tarball)
      _selection=$(awk -F '\t' -v ver="$_ver" '
        $1=="ASSET" && index($2,"auroramp-" ver "-")==1 && $2 ~ /-linux-x86_64\.tar\.gz$/ {print $2 "|" $3; exit}
      ' "$RELEASE_META")
      ;;
    flatpak)
      _selection=$(awk -F '\t' -v ver="$_ver" '
        $1=="ASSET" && index($2,"AuroraMP-" ver "-")==1 && $2 ~ /-x86_64\.flatpak$/ {print $2 "|" $3; exit}
      ' "$RELEASE_META")
      if [ -z "$_selection" ]; then
        _selection=$(awk -F '\t' '
          $1=="ASSET" && $2=="app.auroramp.desktop.flatpakref" {print $2 "|" $3; exit}
        ' "$RELEASE_META")
      fi
      ;;
    dmg)
      _selection=$(awk -F '\t' -v ver="$_ver" -v arch="$ARCH_KIND" '
        $1=="ASSET" && index($2,"AuroraMP-" ver "-")==1 && $2 ~ ("-" arch "\\.dmg$") {print $2 "|" $3; exit}
      ' "$RELEASE_META")
      ;;
    *)
      _selection=""
      ;;
  esac
  if [ -n "$_selection" ]; then
    ASSET_NAME=${_selection%%|*}
    ASSET_URL=${_selection#*|}
  fi
}

resolve_asset_by_head() {
  _ver="$RELEASE_VERSION"
  _candidates=""
  case "$EFFECTIVE_METHOD" in
    pacman)
      _i=1
      while [ "$_i" -le 12 ]; do
        _candidates="${_candidates}auroramp-${_ver}-${_i}-x86_64.pkg.tar.zst
"
        _i=$((_i + 1))
      done
      _candidates="${_candidates}auroramp-${_ver}-x86_64.pkg.tar.zst
"
      ;;
    deb)
      _candidates="auroramp_${_ver}_amd64.deb
auroramp_${_ver}-1_amd64.deb
"
      ;;
    rpm|rpm-ostree)
      _i=1
      while [ "$_i" -le 12 ]; do
        _candidates="${_candidates}auroramp-${_ver}-${_i}.x86_64.rpm
"
        _i=$((_i + 1))
      done
      _candidates="${_candidates}auroramp-${_ver}.x86_64.rpm
"
      ;;
    appimage)
      _candidates="auroramp-${_ver}-x86_64.AppImage
"
      ;;
    tarball)
      _candidates="auroramp-${_ver}-linux-x86_64.tar.gz
"
      ;;
    flatpak)
      _candidates="AuroraMP-${_ver}-x86_64.flatpak
app.auroramp.desktop.flatpakref
"
      ;;
    dmg)
      _candidates="AuroraMP-${_ver}-${ARCH_KIND}.dmg
"
      ;;
  esac
  while IFS= read -r _candidate; do
    [ -n "$_candidate" ] || continue
    _url="$RELEASES_URL/download/$RELEASE_TAG/$_candidate"
    if url_exists "$_url"; then
      ASSET_NAME="$_candidate"
      ASSET_URL="$_url"
      return 0
    fi
  done <<EOF
$_candidates
EOF
  return 1
}

select_asset() {
  select_asset_from_meta
  if [ -z "$ASSET_NAME" ]; then
    info "Asset was not listed in release metadata; probing expected filenames via HEAD."
    resolve_asset_by_head || true
  fi
  if [ -z "$ASSET_NAME" ]; then
    die "No matching AuroraMP asset found for method '$EFFECTIVE_METHOD' and architecture '$ARCH_KIND' in release $RELEASE_TAG."
  fi
  CHECKSUM_NAME=""
  CHECKSUM_URL=""
  _selection=$(awk -F '\t' '
    $1=="ASSET" && (tolower($2) ~ /sha256sums/ || tolower($2) ~ /\.sha256$/) {print $2 "|" $3; exit}
  ' "$RELEASE_META")
  if [ -n "$_selection" ]; then
    CHECKSUM_NAME=${_selection%%|*}
    CHECKSUM_URL=${_selection#*|}
  fi
}

sha256_file() {
  _file=$1
  if have sha256sum; then
    sha256sum "$_file" | awk '{print tolower($1)}'
  elif have shasum; then
    shasum -a 256 "$_file" | awk '{print tolower($1)}'
  elif have openssl; then
    openssl dgst -sha256 "$_file" | awk '{print tolower($NF)}'
  else
    die "No SHA-256 tool found (need sha256sum, shasum, or openssl)."
  fi
}

verify_checksum() {
  _file=$1
  _name=$2
  if [ -z "$CHECKSUM_URL" ]; then
    info "No SHA-256 checksum asset is published for $RELEASE_TAG; continuing without checksum verification."
    return 0
  fi
  _checksum_file="$STAGING_DIR/checksum.txt"
  download_file "$CHECKSUM_URL" "$_checksum_file" || die "Could not download checksum file $CHECKSUM_NAME."
  _expected=$(awk -v name="$_name" 'tolower($2)==tolower(name) {print tolower($1); exit}' "$_checksum_file")
  if [ -z "$_expected" ]; then
    _expected=$(awk 'NF {print tolower($1); exit}' "$_checksum_file")
  fi
  case "$_expected" in
    ""|*[!0-9a-f]*) die "Checksum file $CHECKSUM_NAME did not contain a valid SHA-256 hash for $_name." ;;
  esac
  if [ "${#_expected}" -ne 64 ]; then
    die "Checksum file $CHECKSUM_NAME contained an invalid SHA-256 hash length."
  fi
  _actual=$(sha256_file "$_file")
  if [ "$_actual" != "$_expected" ]; then
    die "SHA-256 verification failed for $_name (expected $_expected, got $_actual)."
  fi
  info "SHA-256 verified: $_name"
}

detect_existing() {
  INSTALL_METHOD=""
  INSTALL_VERSION=""
  INSTALL_PATH=""
  if [ "$OS" = "Darwin" ]; then
    for _app in "/Applications/AuroraMP.app" "$HOME/Applications/AuroraMP.app"; do
      if [ -d "$_app" ]; then
        INSTALL_METHOD="dmg"
        INSTALL_PATH="$_app"
        INSTALL_VERSION="unknown"
        if have defaults; then
          _ver=$(defaults read "$_app/Contents/Info" CFBundleShortVersionString 2>/dev/null || true)
          [ -n "$_ver" ] && INSTALL_VERSION="$_ver"
        fi
        return 0
      fi
    done
    return 0
  fi
  if have pacman && pacman -Q auroramp >/dev/null 2>&1; then
    INSTALL_METHOD="pacman"
    INSTALL_VERSION=$(pacman -Q auroramp 2>/dev/null | awk '{print $2; exit}')
    INSTALL_PATH="/usr/bin/auroramp"
    return 0
  fi
  if have dpkg-query; then
    _ver=$(dpkg-query -W -f='${Status}\t${Version}\n' auroramp 2>/dev/null | awk -F '\t' '$1 ~ /install ok installed/ {print $2; exit}' || true)
    if [ -n "$_ver" ]; then
      INSTALL_METHOD="deb"
      INSTALL_VERSION="$_ver"
      INSTALL_PATH="/usr/bin/auroramp"
      return 0
    fi
  fi
  if have rpm && rpm -q auroramp >/dev/null 2>&1; then
    INSTALL_VERSION=$(rpm -q --qf '%{VERSION}-%{RELEASE}\n' auroramp 2>/dev/null | head -n 1 || true)
    if [ -e "$RUN_ROOT/ostree-booted" ] && have rpm-ostree; then
      INSTALL_METHOD="rpm-ostree"
    else
      INSTALL_METHOD="rpm"
    fi
    INSTALL_PATH="rpmdb"
    return 0
  fi
  if have flatpak && flatpak info app.auroramp.desktop >/dev/null 2>&1; then
    INSTALL_METHOD="flatpak"
    INSTALL_VERSION=$(flatpak info app.auroramp.desktop 2>/dev/null | awk -F': *' '/^[[:space:]]*Version:/ {print $2; exit}' || true)
    [ -n "$INSTALL_VERSION" ] || INSTALL_VERSION="installed"
    INSTALL_PATH="app.auroramp.desktop"
    return 0
  fi
  _local_bin=""
  if [ -e "$HOME/.local/bin/auroramp" ] || [ -L "$HOME/.local/bin/auroramp" ]; then
    _local_bin="$HOME/.local/bin/auroramp"
  elif [ -e "/usr/local/bin/auroramp" ] || [ -L "/usr/local/bin/auroramp" ]; then
    _local_bin="/usr/local/bin/auroramp"
  fi
  if [ -n "$_local_bin" ]; then
    INSTALL_VERSION="installed"
    INSTALL_PATH="$_local_bin"
    if [ -d "$HOME/.local/share/auroramp" ] || [ -d "/usr/local/share/auroramp" ]; then
      INSTALL_METHOD="tarball"
    elif [ -L "$_local_bin" ] && readlink "$_local_bin" 2>/dev/null | grep -q '/auroramp/'; then
      INSTALL_METHOD="tarball"
    else
      INSTALL_METHOD="appimage"
    fi
    return 0
  fi
  if [ -d "$HOME/.local/share/auroramp" ] || [ -d "/usr/local/share/auroramp" ]; then
    INSTALL_METHOD="tarball"
    INSTALL_VERSION="installed"
    if [ -d "$HOME/.local/share/auroramp" ]; then
      INSTALL_PATH="$HOME/.local/share/auroramp"
    else
      INSTALL_PATH="/usr/local/share/auroramp"
    fi
  fi
}

privilege_label() {
  case "$PRIV_TOOL" in
    root) printf 'root (already privilege 0)' ;;
    none) printf 'none found (sudo/doas unavailable)' ;;
    *) printf '%s' "$PRIV_TOOL" ;;
  esac
}

planned_action() {
  _ver="$RELEASE_VERSION"
  set_local_prefix
  _pacman_yes=""
  if [ "$ASSUME_YES" = "1" ]; then
    _pacman_yes=" --noconfirm"
  fi
  case "$EFFECTIVE_METHOD" in
    pacman)
      if [ -n "$INSTALL_METHOD" ]; then
        printf 'Download and verify %s first, then upgrade/replace the installed package with pacman -U%s /path/to/%s' "$ASSET_NAME" "$_pacman_yes" "$ASSET_NAME"
      else
        printf 'Download and verify %s, then install with pacman -U%s /path/to/%s' "$ASSET_NAME" "$_pacman_yes" "$ASSET_NAME"
      fi
      ;;
    deb)
      if [ -n "$INSTALL_METHOD" ]; then
        printf 'Download and verify %s first, then upgrade the installed package with %s' "$ASSET_NAME" "$PKG_TOOL"
      else
        printf 'Download and verify %s, then install with %s' "$ASSET_NAME" "$PKG_TOOL"
      fi
      ;;
    rpm-ostree)
      if [ -n "$INSTALL_METHOD" ]; then
        printf 'Download and verify %s first, then uninstall auroramp and install the new RPM with rpm-ostree (atomic uninstall --install when supported; reboot required)' "$ASSET_NAME"
      else
        printf 'Download and verify %s, then install the RPM with rpm-ostree (reboot required)' "$ASSET_NAME"
      fi
      ;;
    rpm)
      if [ -n "$INSTALL_METHOD" ]; then
        printf 'Download and verify %s first, then remove old auroramp with %s and install the new RPM with %s' "$ASSET_NAME" "$PKG_TOOL" "$PKG_TOOL"
      else
        printf 'Download and verify %s, then install the RPM with %s' "$ASSET_NAME" "$PKG_TOOL"
      fi
      ;;
    flatpak)
      printf 'Download and verify %s, then install/reinstall app.auroramp.desktop with flatpak --user' "$ASSET_NAME"
      ;;
    appimage)
      printf 'Download and verify %s, install executable to %s/auroramp, and add a desktop entry' "$ASSET_NAME" "$LOCAL_BIN_DIR"
      ;;
    tarball)
      printf 'Download and verify %s, extract into %s/auroramp with staging swap, and link %s/auroramp' "$ASSET_NAME" "$LOCAL_SHARE_DIR" "$LOCAL_BIN_DIR"
      ;;
    dmg)
      printf 'Download and verify %s, mount it read-only, then copy AuroraMP.app to /Applications (or ~/Applications)' "$ASSET_NAME"
      ;;
    *)
      printf 'Install %s using method %s' "$ASSET_NAME" "$EFFECTIVE_METHOD"
      ;;
  esac
}

print_dry_run() {
  info "AuroraMP installer plan (dry-run)"
  note "OS: $OS ($ARCH_RAW -> $ARCH_KIND)"
  if [ "$OS" = "Linux" ]; then
    note "Distro: $DISTRO_NAME (ID=${DISTRO_ID:-unknown}${DISTRO_LIKE:+; ID_LIKE=$DISTRO_LIKE})"
    note "Init system: $INIT_SYSTEM (no daemon or service setup required)"
    note "Package manager/tool: ${PKG_TOOL:-unknown} (method: $EFFECTIVE_METHOD${METHOD_REASON:+; $METHOD_REASON})"
    if [ "$LIBC" = "musl" ]; then
      note "Libc: musl (prebuilt binaries target glibc; Flatpak is recommended when available)"
    elif [ "$IS_NIXOS" = "1" ]; then
      note "NixOS detected (Flatpak is recommended when available)"
    fi
    note "Privilege escalation: $(privilege_label)"
  else
    note "Install method: $EFFECTIVE_METHOD ($ARCH_KIND)"
    note "Privilege escalation: $(privilege_label)"
  fi
  note "Release: $RELEASE_TAG"
  note "Matched asset: $ASSET_NAME"
  note "Asset URL: $ASSET_URL"
  if [ -n "$CHECKSUM_URL" ]; then
    note "Checksum asset: $CHECKSUM_NAME (will be verified before installation)"
  else
    note "Checksum asset: none published for $RELEASE_TAG (continuing without SHA-256 verification)"
  fi
  if [ -n "$INSTALL_METHOD" ]; then
    note "Existing AuroraMP install: $INSTALL_METHOD ($INSTALL_VERSION) at $INSTALL_PATH"
  else
    note "Existing AuroraMP install: none detected"
  fi
  note "Planned action: $(planned_action)"
  info "Dry-run complete; nothing was changed."
}

print_uninstall_dry_run() {
  info "AuroraMP uninstall plan (dry-run)"
  if [ "$OS" = "Linux" ]; then
    note "Init system: $INIT_SYSTEM (no daemon or service setup involved)"
  fi
  if [ -z "$INSTALL_METHOD" ]; then
    note "No existing AuroraMP installation detected."
  else
    note "Detected install: $INSTALL_METHOD ($INSTALL_VERSION) at $INSTALL_PATH"
    note "Planned action: $(planned_uninstall)"
    note "User library, playlists, settings, and cover cache data will be preserved."
  fi
  info "Dry-run complete; nothing was changed."
}

run_priv() {
  if [ "$IS_ROOT" = "1" ]; then
    "$@"
  elif [ "$PRIV_TOOL" = "sudo" ]; then
    sudo "$@"
  elif [ "$PRIV_TOOL" = "doas" ]; then
    doas "$@"
  else
    die "Root privileges are required, but neither sudo nor doas is installed. Rerun as root, or use --method appimage, --method tarball, or flatpak --user on Linux."
  fi
}

fetch_asset() {
  DOWNLOADED_FILE="$STAGING_DIR/$ASSET_NAME"
  info "Downloading $ASSET_URL"
  download_file "$ASSET_URL" "$DOWNLOADED_FILE" || die "Download failed: $ASSET_URL"
  [ -s "$DOWNLOADED_FILE" ] || die "Downloaded file is empty: $ASSET_NAME"
  verify_checksum "$DOWNLOADED_FILE" "$ASSET_NAME"
}

version_matches() {
  _installed=$1
  _target=$2
  _installed=${_installed#*:}
  _installed_base=${_installed%%-*}
  [ "$_installed_base" = "$_target" ]
}

confirm_action() {
  _message=$1
  if [ "$ACTION_CONFIRMED" = "1" ] || [ "$ASSUME_YES" = "1" ]; then
    return 0
  fi
  require_confirm "$_message"
  ACTION_CONFIRMED=1
}

check_same_version() {
  SAME_VERSION=0
  if [ "$INSTALL_METHOD" != "$EFFECTIVE_METHOD" ]; then
    return 0
  fi
  if ! version_matches "$INSTALL_VERSION" "$RELEASE_VERSION"; then
    return 0
  fi
  SAME_VERSION=1
  warn "AuroraMP $INSTALL_VERSION is already installed and matches target $RELEASE_TAG."
  if [ "$ASSUME_YES" = "1" ]; then
    return 0
  fi
  if [ "$HAS_INTERACTIVE" = "1" ]; then
    if confirm "Reinstall AuroraMP $RELEASE_TAG?"; then
      ACTION_CONFIRMED=1
      return 0
    fi
    info "Keeping the existing installation."
    return 1
  fi
  info "Skipping reinstall (non-interactive; pass --yes to reinstall)."
  return 1
}

install_pacman() {
  fetch_asset
  if ! check_same_version; then
    return 0
  fi
  confirm_action "Install AuroraMP $RELEASE_TAG with pacman -U?"
  info "Installing $ASSET_NAME with pacman -U..."
  if [ "$ASSUME_YES" = "1" ]; then
    run_priv pacman -U --noconfirm "$DOWNLOADED_FILE"
  else
    run_priv pacman -U "$DOWNLOADED_FILE"
  fi
  info "AuroraMP $RELEASE_TAG installed."
}

apt_install_file() {
  _reinstall=$1
  if [ "$ASSUME_YES" = "1" ] && [ "$_reinstall" = "1" ]; then
    run_priv apt-get install -y --reinstall "$DOWNLOADED_FILE"
  elif [ "$ASSUME_YES" = "1" ]; then
    run_priv apt-get install -y "$DOWNLOADED_FILE"
  elif [ "$_reinstall" = "1" ]; then
    run_priv apt-get install --reinstall "$DOWNLOADED_FILE"
  else
    run_priv apt-get install "$DOWNLOADED_FILE"
  fi
}

deb_fallback() {
  if ! have dpkg; then
    die "apt-get could not install the local .deb directly and dpkg is not installed."
  fi
  warn "apt-get could not install the local .deb directly; trying dpkg -i followed by apt-get install -f."
  if ! run_priv dpkg -i "$DOWNLOADED_FILE"; then
    warn "dpkg -i reported dependency or setup errors; repairing with apt-get install -f."
  fi
  if [ "$ASSUME_YES" = "1" ]; then
    run_priv apt-get install -y -f
  else
    run_priv apt-get install -f
  fi
  if have dpkg-query; then
    _deb_status=$(dpkg-query -W -f='${Status}\n' auroramp 2>/dev/null || true)
    case "$_deb_status" in
      *"install ok installed"*) ;;
      *) die "dpkg fallback did not finish installing auroramp." ;;
    esac
  fi
}

install_deb() {
  fetch_asset
  if ! check_same_version; then
    return 0
  fi
  confirm_action "Install AuroraMP $RELEASE_TAG with $PKG_TOOL?"
  if [ "$PKG_TOOL" = "apt-get" ]; then
    info "Installing $ASSET_NAME with apt-get..."
    if [ "$SAME_VERSION" = "1" ]; then
      if ! apt_install_file 1; then
        deb_fallback
      fi
    else
      if ! apt_install_file 0; then
        deb_fallback
      fi
    fi
  else
    info "Installing $ASSET_NAME with dpkg -i..."
    if ! run_priv dpkg -i "$DOWNLOADED_FILE"; then
      die "dpkg -i failed; install apt-get or resolve package dependencies manually."
    fi
  fi
  info "AuroraMP $RELEASE_TAG installed."
}

install_rpm_ostree() {
  fetch_asset
  if ! check_same_version; then
    return 0
  fi
  _old_pkg=""
  if have rpm && rpm -q auroramp >/dev/null 2>&1; then
    _old_pkg="auroramp"
  fi
  if [ -n "$_old_pkg" ]; then
    confirm_action "Download is complete. Remove existing auroramp and install $RELEASE_TAG with rpm-ostree? A reboot will be required."
    info "Replacing existing auroramp via rpm-ostree (new RPM already downloaded and verified)."
    _atomic_supported=0
    if rpm-ostree uninstall --help 2>&1 | grep -q -- '--install'; then
      _atomic_supported=1
    fi
    if [ "$_atomic_supported" = "1" ]; then
      info "Running atomic rpm-ostree uninstall auroramp --install..."
      run_priv rpm-ostree uninstall auroramp --install "$DOWNLOADED_FILE"
    else
      info "Removing old auroramp with rpm-ostree uninstall..."
      run_priv rpm-ostree uninstall auroramp
      info "Installing new RPM with rpm-ostree install..."
      run_priv rpm-ostree install "$DOWNLOADED_FILE"
    fi
  else
    confirm_action "Install AuroraMP $RELEASE_TAG with rpm-ostree? A reboot will be required."
    info "Installing $ASSET_NAME with rpm-ostree install..."
    run_priv rpm-ostree install "$DOWNLOADED_FILE"
  fi
  info "rpm-ostree deployment staged. Reboot to activate AuroraMP $RELEASE_TAG."
  info "Optional hint: 'rpm-ostree apply-live' may apply changes without a reboot when supported."
}

install_rpm() {
  fetch_asset
  if ! check_same_version; then
    return 0
  fi
  _old_pkg=""
  if have rpm && rpm -q auroramp >/dev/null 2>&1; then
    _old_pkg="auroramp"
  fi
  if [ -n "$_old_pkg" ]; then
    confirm_action "Download is complete. Remove existing auroramp with $PKG_TOOL, then install $RELEASE_TAG?"
    info "Removing old auroramp with $PKG_TOOL..."
    if [ "$PKG_TOOL" = "zypper" ]; then
      if [ "$ASSUME_YES" = "1" ]; then
        run_priv zypper --non-interactive remove auroramp
      else
        run_priv zypper remove auroramp
      fi
    else
      if [ "$ASSUME_YES" = "1" ]; then
        run_priv "$PKG_TOOL" remove -y auroramp
      else
        run_priv "$PKG_TOOL" remove auroramp
      fi
    fi
    info "Installing $ASSET_NAME with $PKG_TOOL..."
    if [ "$PKG_TOOL" = "zypper" ]; then
      if [ "$ASSUME_YES" = "1" ]; then
        run_priv zypper --non-interactive install "$DOWNLOADED_FILE"
      else
        run_priv zypper install "$DOWNLOADED_FILE"
      fi
    else
      if [ "$ASSUME_YES" = "1" ]; then
        run_priv "$PKG_TOOL" install -y "$DOWNLOADED_FILE"
      else
        run_priv "$PKG_TOOL" install "$DOWNLOADED_FILE"
      fi
    fi
  else
    confirm_action "Install AuroraMP $RELEASE_TAG with $PKG_TOOL?"
    info "Installing $ASSET_NAME with $PKG_TOOL..."
    if [ "$PKG_TOOL" = "zypper" ]; then
      if [ "$ASSUME_YES" = "1" ]; then
        run_priv zypper --non-interactive install "$DOWNLOADED_FILE"
      else
        run_priv zypper install "$DOWNLOADED_FILE"
      fi
    else
      if [ "$ASSUME_YES" = "1" ]; then
        run_priv "$PKG_TOOL" install -y "$DOWNLOADED_FILE"
      else
        run_priv "$PKG_TOOL" install "$DOWNLOADED_FILE"
      fi
    fi
  fi
  info "AuroraMP $RELEASE_TAG installed."
}

set_local_prefix() {
  if [ "$IS_ROOT" = "1" ]; then
    LOCAL_BIN_DIR="/usr/local/bin"
    LOCAL_SHARE_DIR="/usr/local/share"
  else
    LOCAL_BIN_DIR="$HOME/.local/bin"
    LOCAL_SHARE_DIR="$HOME/.local/share"
  fi
  LOCAL_APPS_DIR="$LOCAL_SHARE_DIR/applications"
  LOCAL_ICON_BASE="$LOCAL_SHARE_DIR/icons/hicolor"
  LOCAL_ICON_SCALABLE="$LOCAL_ICON_BASE/scalable/apps"
  LOCAL_ICON_PNG="$LOCAL_ICON_BASE/256x256/apps"
}

refresh_desktop_caches() {
  if have update-desktop-database && [ -d "$LOCAL_APPS_DIR" ]; then
    update-desktop-database "$LOCAL_APPS_DIR" >/dev/null 2>&1 || true
  fi
  if have gtk-update-icon-cache && [ -d "$LOCAL_ICON_BASE" ]; then
    gtk-update-icon-cache -q -t "$LOCAL_ICON_BASE" >/dev/null 2>&1 || true
  fi
}

write_local_desktop_entry() {
  _marker=$1
  _entry="$LOCAL_APPS_DIR/app.auroramp.desktop.desktop"
  mkdir -p "$LOCAL_APPS_DIR"
  cat > "$_entry" <<EOF
[Desktop Entry]
Type=Application
Name=AuroraMP
GenericName=Music Player
Comment=Local-first pure-Rust music player
Exec="$LOCAL_BIN_DIR/auroramp" %U
Icon=app.auroramp.desktop
Terminal=false
Categories=AudioVideo;Audio;Player;
MimeType=audio/mpeg;audio/flac;audio/ogg;audio/wav;audio/mp4;audio/aac;audio/opus;audio/webm;
StartupWMClass=app.auroramp.desktop
X-AuroraMP-Installer=$_marker
EOF
  chmod 644 "$_entry" 2>/dev/null || true
}

install_flatpak() {
  fetch_asset
  if ! check_same_version; then
    return 0
  fi
  confirm_action "Install AuroraMP $RELEASE_TAG with Flatpak (user installation)?"
  info "Installing $ASSET_NAME with Flatpak..."
  if ! flatpak install --user --reinstall -y "$DOWNLOADED_FILE"; then
    die "Flatpak installation failed."
  fi
  info "AuroraMP $RELEASE_TAG installed with Flatpak (app.auroramp.desktop)."
}

install_appimage() {
  fetch_asset
  if ! check_same_version; then
    return 0
  fi
  set_local_prefix
  confirm_action "Install AuroraMP $RELEASE_TAG as an AppImage to $LOCAL_BIN_DIR/auroramp?"
  mkdir -p "$LOCAL_BIN_DIR" "$LOCAL_APPS_DIR"
  _tmp="$LOCAL_BIN_DIR/.auroramp.tmp.$$"
  cp "$DOWNLOADED_FILE" "$_tmp"
  chmod 755 "$_tmp"
  mv -f "$_tmp" "$LOCAL_BIN_DIR/auroramp"
  if [ ! -f "$LOCAL_APPS_DIR/app.auroramp.desktop.desktop" ]; then
    write_local_desktop_entry appimage
  else
    info "Keeping existing desktop entry: $LOCAL_APPS_DIR/app.auroramp.desktop.desktop"
  fi
  refresh_desktop_caches
  info "Installed AuroraMP $RELEASE_TAG to $LOCAL_BIN_DIR/auroramp"
  case ":${PATH:-}:" in
    *":$LOCAL_BIN_DIR:"*) ;;
    *) warn "$LOCAL_BIN_DIR is not in your PATH. Add it to PATH or run $LOCAL_BIN_DIR/auroramp directly." ;;
  esac
  _fuse_ok=0
  if have fusermount || have fusermount3; then
    _fuse_ok=1
  fi
  if [ "$_fuse_ok" = "0" ] && have ldconfig && ldconfig -p 2>/dev/null | grep -q 'libfuse\.so\.2'; then
    _fuse_ok=1
  fi
  if [ "$_fuse_ok" = "0" ]; then
    for _fuse_path in /usr/lib/libfuse.so.2 /usr/lib64/libfuse.so.2 /lib/x86_64-linux-gnu/libfuse.so.2 /usr/lib/x86_64-linux-gnu/libfuse.so.2; do
      if [ -e "$_fuse_path" ]; then
        _fuse_ok=1
        break
      fi
    done
  fi
  if [ "$_fuse_ok" = "0" ]; then
    warn "FUSE/libfuse2 was not detected. If the AppImage fails to mount, install libfuse2 (or fuse2), or run: $LOCAL_BIN_DIR/auroramp --appimage-extract-and-run"
  fi
}

install_tarball() {
  fetch_asset
  if ! check_same_version; then
    return 0
  fi
  set_local_prefix
  confirm_action "Install AuroraMP $RELEASE_TAG from the portable tarball into $LOCAL_SHARE_DIR/auroramp?"
  mkdir -p "$LOCAL_SHARE_DIR" "$LOCAL_BIN_DIR" "$LOCAL_APPS_DIR"
  _stage=$(mktemp -d "$LOCAL_SHARE_DIR/.auroramp-stage.XXXXXX")
  if ! tar -xzf "$DOWNLOADED_FILE" -C "$_stage"; then
    rm -rf "$_stage"
    die "Could not extract $ASSET_NAME."
  fi
  _root=""
  for _cand in "$_stage/auroramp-linux-x86_64" "$_stage/auroramp" "$_stage"; do
    if [ -x "$_cand/auroramp" ]; then
      _root="$_cand"
      break
    fi
  done
  if [ -z "$_root" ]; then
    _found=$(find "$_stage" -maxdepth 3 -type f -name auroramp -perm -111 2>/dev/null | head -n 1 || true)
    if [ -n "$_found" ]; then
      _root=$(dirname "$_found")
    fi
  fi
  if [ -z "$_root" ] || [ ! -x "$_root/auroramp" ]; then
    rm -rf "$_stage"
    die "The extracted tarball does not contain an executable auroramp binary."
  fi
  _target="$LOCAL_SHARE_DIR/auroramp"
  _old="$LOCAL_SHARE_DIR/.auroramp-old.$$"
  rm -rf "$_old"
  if [ -e "$_target" ] || [ -L "$_target" ]; then
    mv "$_target" "$_old"
  fi
  if ! mv "$_root" "$_target"; then
    if [ -e "$_old" ] || [ -L "$_old" ]; then
      mv "$_old" "$_target" 2>/dev/null || true
    fi
    rm -rf "$_stage"
    die "Could not move the new AuroraMP files into $_target; the previous installation was restored."
  fi
  rm -rf "$_old" "$_stage"
  ln -sf "$_target/auroramp" "$LOCAL_BIN_DIR/auroramp"
  if [ -f "$_target/assets/icons/logo.svg" ]; then
    mkdir -p "$LOCAL_ICON_SCALABLE"
    cp "$_target/assets/icons/logo.svg" "$LOCAL_ICON_SCALABLE/app.auroramp.desktop.svg"
  fi
  if [ -f "$_target/assets/icons/icon.png" ]; then
    mkdir -p "$LOCAL_ICON_PNG"
    cp "$_target/assets/icons/icon.png" "$LOCAL_ICON_PNG/app.auroramp.desktop.png"
  fi
  if [ ! -f "$LOCAL_APPS_DIR/app.auroramp.desktop.desktop" ] || grep -q '^X-AuroraMP-Installer=' "$LOCAL_APPS_DIR/app.auroramp.desktop.desktop" 2>/dev/null; then
    write_local_desktop_entry tarball
  else
    info "Keeping existing desktop entry: $LOCAL_APPS_DIR/app.auroramp.desktop.desktop"
  fi
  refresh_desktop_caches
  info "Installed AuroraMP $RELEASE_TAG to $_target (linked at $LOCAL_BIN_DIR/auroramp)"
  case ":${PATH:-}:" in
    *":$LOCAL_BIN_DIR:"*) ;;
    *) warn "$LOCAL_BIN_DIR is not in your PATH. Add it to PATH or run $LOCAL_BIN_DIR/auroramp directly." ;;
  esac
}

planned_uninstall() {
  set_local_prefix
  _yes_suffix=""
  if [ "$ASSUME_YES" = "1" ]; then
    _yes_suffix=" --noconfirm"
  fi
  case "$INSTALL_METHOD" in
    pacman)
      printf 'pacman -R%s auroramp (user data preserved)' "$_yes_suffix"
      ;;
    deb)
      if [ "$PKG_TOOL" = "apt-get" ]; then
        if [ "$ASSUME_YES" = "1" ]; then
          printf 'apt-get remove -y auroramp (user data preserved)'
        else
          printf 'apt-get remove auroramp (user data preserved)'
        fi
      else
        printf 'dpkg -r auroramp (user data preserved)'
      fi
      ;;
    rpm-ostree)
      printf 'rpm-ostree uninstall auroramp (reboot required; user data preserved)'
      ;;
    rpm)
      case "$PKG_TOOL" in
        zypper)
          if [ "$ASSUME_YES" = "1" ]; then
            printf 'zypper --non-interactive remove auroramp (user data preserved)'
          else
            printf 'zypper remove auroramp (user data preserved)'
          fi
          ;;
        *)
          if [ "$ASSUME_YES" = "1" ]; then
            printf '%s remove -y auroramp (user data preserved)' "${PKG_TOOL:-rpm}"
          else
            printf '%s remove auroramp (user data preserved)' "${PKG_TOOL:-rpm}"
          fi
          ;;
      esac
      ;;
    flatpak)
      printf 'flatpak uninstall --user -y app.auroramp.desktop (user data preserved)'
      ;;
    appimage)
      printf 'remove %s and the local AuroraMP desktop entry (user data preserved)' "${INSTALL_PATH:-$LOCAL_BIN_DIR/auroramp}"
      ;;
    tarball)
      printf 'remove %s/auroramp, the %s/auroramp symlink, and local desktop/icon entries (user data preserved)' "$LOCAL_SHARE_DIR" "$LOCAL_BIN_DIR"
      ;;
    dmg)
      printf 'remove %s (user data preserved)' "${INSTALL_PATH:-/Applications/AuroraMP.app}"
      ;;
    *)
      printf 'remove the AuroraMP installation (%s)' "$INSTALL_METHOD"
      ;;
  esac
}

remove_path() {
  _path=$1
  if [ -e "$_path" ] || [ -L "$_path" ]; then
    _parent=$(dirname "$_path")
    if [ -w "$_parent" ]; then
      rm -rf "$_path"
    else
      run_priv rm -rf "$_path"
    fi
  fi
}

uninstall_existing() {
  if [ -z "$INSTALL_METHOD" ]; then
    info "No existing AuroraMP installation detected; nothing to uninstall."
    return 0
  fi
  require_confirm "Uninstall AuroraMP ($INSTALL_METHOD $INSTALL_VERSION)? User data will be preserved."
  info "Uninstalling AuroraMP ($INSTALL_METHOD)..."
  case "$INSTALL_METHOD" in
    pacman)
      if [ "$ASSUME_YES" = "1" ]; then
        run_priv pacman -R --noconfirm auroramp
      else
        run_priv pacman -R auroramp
      fi
      ;;
    deb)
      if [ "$PKG_TOOL" = "apt-get" ]; then
        if [ "$ASSUME_YES" = "1" ]; then
          run_priv apt-get remove -y auroramp
        else
          run_priv apt-get remove auroramp
        fi
      elif have dpkg; then
        run_priv dpkg -r auroramp
      else
        die "Cannot remove the Debian package: neither apt-get nor dpkg is installed."
      fi
      ;;
    rpm-ostree)
      run_priv rpm-ostree uninstall auroramp
      info "rpm-ostree deployment updated. Reboot to complete removal; 'rpm-ostree apply-live' may apply it without a reboot when supported."
      ;;
    rpm)
      if [ "$PKG_TOOL" = "zypper" ]; then
        if [ "$ASSUME_YES" = "1" ]; then
          run_priv zypper --non-interactive remove auroramp
        else
          run_priv zypper remove auroramp
        fi
      elif [ -n "$PKG_TOOL" ]; then
        if [ "$ASSUME_YES" = "1" ]; then
          run_priv "$PKG_TOOL" remove -y auroramp
        else
          run_priv "$PKG_TOOL" remove auroramp
        fi
      else
        die "Cannot remove the RPM package: no dnf, yum, or zypper command is available."
      fi
      ;;
    flatpak)
      flatpak uninstall --user -y app.auroramp.desktop
      ;;
    appimage|tarball)
      set_local_prefix
      _share_root="$LOCAL_SHARE_DIR"
      _bin_root="$LOCAL_BIN_DIR"
      case "$INSTALL_PATH" in
        /usr/local/*)
          _share_root="/usr/local/share"
          _bin_root="/usr/local/bin"
          ;;
      esac
      if [ "$INSTALL_METHOD" = "tarball" ]; then
        remove_path "$_share_root/auroramp"
        remove_path "/usr/local/share/auroramp"
      fi
      remove_path "$_bin_root/auroramp"
      remove_path "$HOME/.local/bin/auroramp"
      remove_path "/usr/local/bin/auroramp"
      for _dir in "$HOME/.local/share/applications" "/usr/local/share/applications"; do
        _entry="$_dir/app.auroramp.desktop.desktop"
        if [ -f "$_entry" ] && grep -q '^X-AuroraMP-Installer=' "$_entry" 2>/dev/null; then
          remove_path "$_entry"
        fi
      done
      for _icon_dir in "$_share_root/icons/hicolor/scalable/apps" "$_share_root/icons/hicolor/256x256/apps" "$HOME/.local/share/icons/hicolor/scalable/apps" "$HOME/.local/share/icons/hicolor/256x256/apps" "/usr/local/share/icons/hicolor/scalable/apps" "/usr/local/share/icons/hicolor/256x256/apps"; do
        remove_path "$_icon_dir/app.auroramp.desktop.svg"
        remove_path "$_icon_dir/app.auroramp.desktop.png"
      done
      refresh_desktop_caches
      ;;
    dmg)
      remove_path "$INSTALL_PATH"
      ;;
    *)
      die "Unsupported uninstall method: $INSTALL_METHOD"
      ;;
  esac
  info "AuroraMP uninstalled. User library, playlists, settings, and cover cache data were preserved."
}

run_dest_cmd() {
  _needs_priv=$1
  shift
  if [ "$_needs_priv" = "1" ]; then
    run_priv "$@"
  else
    "$@"
  fi
}

macos_app_running() {
  if have pgrep; then
    if pgrep -x auroramp >/dev/null 2>&1; then
      return 0
    fi
    if pgrep -x AuroraMP >/dev/null 2>&1; then
      return 0
    fi
  fi
  return 1
}

install_dmg() {
  [ "$OS" = "Darwin" ] || die "The dmg method is only supported on macOS."
  if macos_app_running; then
    if [ "$HAS_INTERACTIVE" = "1" ] && [ "$ASSUME_YES" != "1" ]; then
      if ! confirm "AuroraMP is running. Quit AuroraMP, then continue?"; then
        info "Cancelled. Quit AuroraMP and rerun the installer."
        exit 0
      fi
      if macos_app_running; then
        die "AuroraMP is still running. Quit it completely and rerun the installer."
      fi
    else
      die "AuroraMP is currently running. Quit AuroraMP and rerun the installer; a running app is not replaced automatically."
    fi
  fi
  fetch_asset
  if ! check_same_version; then
    return 0
  fi

  _dest_dir="$HOME/Applications"
  _needs_priv=0
  if [ -d "/Applications" ]; then
    if [ -w "/Applications" ] || [ "$IS_ROOT" = "1" ] || [ "$PRIV_TOOL" = "sudo" ] || [ "$PRIV_TOOL" = "doas" ]; then
      _dest_dir="/Applications"
    fi
  fi
  if [ "$_dest_dir" = "/Applications" ] && [ ! -w "/Applications" ] && [ "$IS_ROOT" != "1" ]; then
    _needs_priv=1
  fi
  _dest_app="$_dest_dir/AuroraMP.app"
  confirm_action "Install AuroraMP $RELEASE_TAG to $_dest_app?"

  MOUNT_DIR="$STAGING_DIR/auroramp-mnt"
  mkdir -p "$MOUNT_DIR"
  DMG_ATTACHED=1
  info "Mounting $ASSET_NAME read-only..."
  if ! hdiutil attach -nobrowse -readonly -quiet -mountpoint "$MOUNT_DIR" "$DOWNLOADED_FILE"; then
    die "Could not mount $ASSET_NAME."
  fi
  _src_app="$MOUNT_DIR/AuroraMP.app"
  if [ ! -d "$_src_app" ]; then
    _found=$(find "$MOUNT_DIR" -maxdepth 3 -type d -name "AuroraMP.app" 2>/dev/null | head -n 1 || true)
    if [ -n "$_found" ]; then
      _src_app="$_found"
    fi
  fi
  if [ ! -d "$_src_app" ]; then
    die "AuroraMP.app was not found inside $ASSET_NAME."
  fi
  if [ ! -f "$_src_app/Contents/Info.plist" ] || [ ! -x "$_src_app/Contents/MacOS/auroramp" ]; then
    die "The AuroraMP.app inside $ASSET_NAME failed sanity checks (Info.plist or executable missing)."
  fi

  run_dest_cmd "$_needs_priv" mkdir -p "$_dest_dir"
  _stage_app="$_dest_dir/.AuroraMP.app.new.$$"
  _old_app="$_dest_dir/.AuroraMP.app.old.$$"
  run_dest_cmd "$_needs_priv" rm -rf "$_stage_app" "$_old_app"
  if ! run_dest_cmd "$_needs_priv" ditto "$_src_app" "$_stage_app"; then
    run_dest_cmd "$_needs_priv" rm -rf "$_stage_app" 2>/dev/null || true
    die "Could not copy AuroraMP.app to $_dest_dir."
  fi
  if [ ! -x "$_stage_app/Contents/MacOS/auroramp" ]; then
    run_dest_cmd "$_needs_priv" rm -rf "$_stage_app" 2>/dev/null || true
    die "Copied AuroraMP.app failed the executable sanity check; existing installation was left untouched."
  fi
  _had_old=0
  if [ -d "$_dest_app" ] || [ -L "$_dest_app" ]; then
    _had_old=1
    if ! run_dest_cmd "$_needs_priv" mv "$_dest_app" "$_old_app"; then
      run_dest_cmd "$_needs_priv" rm -rf "$_stage_app" 2>/dev/null || true
      die "Could not stage the existing AuroraMP.app for replacement; existing installation was left untouched."
    fi
  fi
  if ! run_dest_cmd "$_needs_priv" mv "$_stage_app" "$_dest_app"; then
    if [ "$_had_old" = "1" ]; then
      run_dest_cmd "$_needs_priv" mv "$_old_app" "$_dest_app" 2>/dev/null || true
    fi
    run_dest_cmd "$_needs_priv" rm -rf "$_stage_app" 2>/dev/null || true
    die "Could not replace $_dest_app; previous installation was restored where possible."
  fi
  if [ "$_had_old" = "1" ]; then
    run_dest_cmd "$_needs_priv" rm -rf "$_old_app" 2>/dev/null || true
  fi

  info "Note: current AuroraMP macOS builds are unsigned/not notarized by Apple. Gatekeeper may block the first launch; use Right-click > Open or allow AuroraMP in System Settings > Privacy & Security."
  if have xattr; then
    run_dest_cmd "$_needs_priv" xattr -dr com.apple.quarantine "$_dest_app" >/dev/null 2>&1 || true
  fi
  info "Installed AuroraMP $RELEASE_TAG to $_dest_app."
}

install_selected() {
  case "$EFFECTIVE_METHOD" in
    pacman) install_pacman ;;
    deb) install_deb ;;
    rpm-ostree) install_rpm_ostree ;;
    rpm) install_rpm ;;
    flatpak) install_flatpak ;;
    appimage) install_appimage ;;
    tarball) install_tarball ;;
    dmg) install_dmg ;;
    *)
      die "Unsupported installation method: $EFFECTIVE_METHOD"
      ;;
  esac
}

main() {
  parse_args "$@"
  detect_os
  detect_arch
  RUN_ROOT="${AURORAMP_RUN_ROOT:-/run}"
  VAR_RUN_ROOT="${AURORAMP_VAR_RUN_ROOT:-/var/run}"
  ETC_ROOT="${AURORAMP_ETC_ROOT:-/etc}"
  detect_init
  detect_distro
  detect_libc
  detect_package_manager
  resolve_method
  detect_privilege_tool
  detect_interactive

  STAGING_DIR=$(mktemp -d "${TMPDIR:-/tmp}/auroramp-install.XXXXXX")
  trap cleanup EXIT

  if [ "$UNINSTALL" = "1" ]; then
    detect_existing
    if [ "$DRY_RUN" = "1" ]; then
      print_uninstall_dry_run
      return 0
    fi
    uninstall_existing
    return 0
  fi

  fetch_release_metadata
  select_asset
  detect_existing
  if [ "$DRY_RUN" = "1" ]; then
    print_dry_run
    return 0
  fi
  if [ "$OS" = "Linux" ] && [ "$EFFECTIVE_METHOD" != "appimage" ] && [ "$EFFECTIVE_METHOD" != "tarball" ]; then
    if [ "$LIBC" = "musl" ]; then
      warn "musl-based Linux detected: AuroraMP's prebuilt Linux binary targets glibc. Flatpak is recommended when available."
    elif [ "$IS_NIXOS" = "1" ]; then
      warn "NixOS detected: Flatpak is recommended when available; direct glibc binaries may require compatibility setup."
    fi
  fi
  install_selected
}

main "$@"
