#!/usr/bin/env sh
set -eu

# ==========================================
# KONFIGURASI REPO & VERSI
# ==========================================
OBSCAT_REPO="xlients112/obscat"
OBSCAT_VERSION="${OBSCAT_VERSION:-v0.4.0}"
INSTALL_DIR="/usr/local/bin"

echo "Obscat container engine binary installer"
echo "VERSION: ${OBSCAT_VERSION}"
echo "read docs on github: https://${REPO_HOST:-github.com}/${OBSCAT_REPO}"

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
# 2. CEK DEPENDENSI DASAR (curl & tar)
# ==========================================
for cmd in curl tar; do
    if ! command -v "$cmd" >/dev/null 2>&1; then
        echo "Error: '$cmd' not found. Install $cmd first." >&2
        exit 1
    fi
done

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
GITHUB_DOMAIN="github.com"
OBSCAT_URL="https://${GITHUB_DOMAIN}/${OBSCAT_REPO}/releases/download/${OBSCAT_VERSION}/${OBSCAT_TAR}"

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
echo "Installation complete! (${ARCH}-linux-${LIBC})"
echo "TIPS: try obscat daemon-start"
