#!/usr/bin/env bash

# Builds ZONOS3-Mini's native ggml runtime (zonos3-server and spk-encoder-cli, with Metal on Apple Silicon) from
# Zyphra's repository at a pinned commit into models/zonos/runtime/. Does nothing when the binaries of that commit are
# there. Needs git, CMake, a C++ compiler and cargo (the runtime links Zyphra's Rust text normalizer).
#
# Usage:
#   ./scripts/build/build-zonos-runtime.sh

set -euo pipefail

readonly SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
readonly RUNTIME_DIR="${REPO_ROOT}/models/zonos/runtime"
readonly SOURCE_DIR="${RUNTIME_DIR}/source"
readonly BUILD_DIR="${SOURCE_DIR}/servers/ggml/build"
readonly COMMIT_PATH="${RUNTIME_DIR}/COMMIT"

# Must match ZONOS_RUNTIME_COMMIT in tools/course_builder/src/zonos/zonos_models.rs.
readonly ZONOS_REPOSITORY_URL="https://github.com/Zyphra/ZONOS3-Mini.git"
readonly ZONOS_COMMIT="afa8e4b23138a195817116ac0ae2dc572f5e0131"

function fail {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

for required_command in git cmake cargo; do
    installed_command="$(command -v "${required_command}" || true)"

    if test -z "${installed_command}"; then
        fail "${required_command} is not installed"
    fi
done

built_commit="$(cat "${COMMIT_PATH}" 2> /dev/null || true)"

if test "${built_commit}" = "${ZONOS_COMMIT}" && test -x "${BUILD_DIR}/zonos3-server" && test -x "${BUILD_DIR}/spk-encoder-cli"; then
    printf 'the ZONOS runtime is built; [commit=%s directory=%s]\n' "${ZONOS_COMMIT}" "${BUILD_DIR}"
    exit 0
fi

mkdir -p "${RUNTIME_DIR}"

if ! test -d "${SOURCE_DIR}/.git"; then
    git clone --no-checkout "${ZONOS_REPOSITORY_URL}" "${SOURCE_DIR}"
fi

git -C "${SOURCE_DIR}" fetch origin "${ZONOS_COMMIT}"
git -C "${SOURCE_DIR}" checkout --force "${ZONOS_COMMIT}"
git -C "${SOURCE_DIR}" submodule update --init servers/ggml/ggml third_party/zyphra-textnorm

printf 'building the ZONOS runtime; [commit=%s directory=%s]\n' "${ZONOS_COMMIT}" "${BUILD_DIR}"
cmake -S "${SOURCE_DIR}/servers/ggml" -B "${BUILD_DIR}" -DCMAKE_BUILD_TYPE=Release
cmake --build "${BUILD_DIR}" --parallel --target zonos3-server spk-encoder-cli zonos3-cli

printf '%s\n' "${ZONOS_COMMIT}" > "${COMMIT_PATH}"
printf 'built the ZONOS runtime; [commit=%s directory=%s]\n' "${ZONOS_COMMIT}" "${BUILD_DIR}"
