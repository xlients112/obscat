#!/usr/bin/env sh
set -eu

# ==========================================
# KONFIGURASI REPO & VERSI
# ==========================================
OBSCAT_REPO="xlients112/obscat"
INSTALL_DIR="/usr/local/bin"
REPO_HOST="github.com"

# Deteksi otomatis tag versi terbaru jika OBSCAT_VERSION tidak diisi manual
if [ -z "${OBSCAT_VERSION:-}" ]; then
    OBSCAT_VERSION="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://${REPO_HOST}/${OBSCAT_REPO}/releases/latest" | sed 's#.*/##')"
    if [ -z "$OBSCAT_VERSION" ] || [ "$OBSCAT_VERSION" = "latest" ]; then
        echo "Error: Failed to detect latest version from GitHub Releases." >&2
        exit 1
    fi
fi

echo "Obscat container engine binary installer"
echo "VERSION: ${OBSCAT_VERSION}"
echo "read docs on github: https://${REPO_HOST}/${OBSCAT_REPO}"

# ==========================================
# 1. CEK AKSES ROOT / SUDO
# ==========================================
if [ "$(id -u)" -ne 0 ]; then
    if command -v sudo >/dev/null 2>&1; then
        SUDO="sudo"
        echo "Using sudo..."
    else
        echo "Error: Make sure you have sudo first." >&2
        exit 1
    fi
else
    SUDO=""
fi

# ==========================================
# 2. DETEKSI DISTRO & INSTALL DEPENDENSI OTOMATIS
# ==========================================
DISTRO="unknown"
if [ -r /etc/os-release ]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    DISTRO="${ID:-unknown}"
fi

echo "Detected distro: ${DISTRO}"
echo "Checking runtime dependencies (curl, tar, ip, iptables)..."

NEED_INSTALL=0
for cmd in curl tar ip iptables; do
    if ! command -v "$cmd" >/dev/null 2>&1; then
        NEED_INSTALL=1
        break
    fi
done

if [ "$NEED_INSTALL" -eq 1 ]; then
    echo "Installing missing system dependencies..."
    if command -v apk >/dev/null 2>&1; then
        $SUDO apk update
        $SUDO apk add --no-cache curl tar iproute2 iptables ip6tables
    elif command -v apt-get >/dev/null 2>&1; then
        $SUDO apt-get update
        $SUDO apt-get install -y curl tar iproute2 iptables
    elif command -v dnf >/dev/null 2>&1; then
        $SUDO dnf install -y curl tar iproute iptables
    elif command -v yum >/dev/null 2>&1; then
        $SUDO yum install -y curl tar iproute iptables
    elif command -v pacman >/dev/null 2>&1; then
        $SUDO pacman -Sy --noconfirm curl tar iproute2 iptables
    elif command -v zypper >/dev/null 2>&1; then
        $SUDO zypper install -y curl tar iproute2 iptables
    else
        echo "Warning: Package manager not recognized. Please install curl, tar, iproute2, and iptables manually." >&2
    fi
else
    echo "All required dependencies are already installed."
fi

# ==========================================
# 3. DETEKSI ARSITEKTUR & LIBC (GNU / MUSL)
# ==========================================
RAW_ARCH="$(uname -m)"
case "$RAW_ARCH" in
    x86_64|amd64)
        ARCH="x86_64"
        ;;
    aarch64|arm64)
        ARCH="aarch64"
        ;;
    *)
        echo "Error: Arch '$RAW_ARCH' is not compatible (only x86_64 and aarch64)." >&2
        exit 1
        ;;
esac

LIBC="gnu"
if ldd --version 2>&1 | grep -qi "musl"; then
    LIBC="musl"
elif ls /lib/ld-musl-*.so* >/dev/null 2>&1; then
    LIBC="musl"
fi

echo "Target detection: ${ARCH}-linux-${LIBC}"

# ==========================================
# 4. PERSIAPAN DIREKTORI SEMENTARA & CLEANUP
# ==========================================
TMP_DIR="$(mktemp -d)"
cleanup() {
    rm -rf "$TMP_DIR"
}
trap cleanup EXIT INT TERM

# ==========================================
# 5. DOWNLOAD & EKSTRAK OBSCAT
# ==========================================
OBSCAT_TAR="obscat-${ARCH}-linux-${LIBC}.tar.gz"
OBSCAT_URL="https://${REPO_HOST}/${OBSCAT_REPO}/releases/download/${OBSCAT_VERSION}/${OBSCAT_TAR}"

echo "Downloading obscat ${OBSCAT_URL}..."
curl -fL --progress-bar "$OBSCAT_URL" -o "${TMP_DIR}/${OBSCAT_TAR}"

echo "Unzip obscat to ${INSTALL_DIR}..."
tar -xzf "${TMP_DIR}/${OBSCAT_TAR}" -C "$TMP_DIR"
$SUDO install -m 755 "${TMP_DIR}/obscat" "${INSTALL_DIR}/obscat"
$SUDO install -m 755 "${TMP_DIR}/obscatd" "${INSTALL_DIR}/obscatd"

# ==========================================
# 6. VERIFIKASI INSTALASI
# ==========================================
echo ""
echo "Installation complete! (${ARCH}-linux-${LIBC} - ${OBSCAT_VERSION})"
echo "TIPS: try sudo obscat daemon-start"
