#!/usr/bin/env bash
# Hosted Ubuntu 24.04 only. Use signed official Ubuntu repositories; no global source edits.
set -euo pipefail
[[ "$(uname -s)" == Linux && "$(uname -m)" == x86_64 ]]
. /etc/os-release
[[ "$ID" == ubuntu && "$VERSION_CODENAME" == noble && "${GITHUB_ACTIONS:-}" == true ]]
sources="$(mktemp)"
trap 'rm -f "$sources"' EXIT
chmod 644 "$sources"
packages=(xdotool x11-utils imagemagick openbox xcompmgr dbus-x11 python3-pil
  libgl1-mesa-dri mesa-vulkan-drivers xfce4-panel libglib2.0-bin python3-evdev
  acl xvfb xauth libasound2t64 libfontconfig1 libxkbcommon-x11-0 libxcb-shape0
  libxcb-xfixes0 libxcb-render0 libxcb-randr0 libxcb-keysyms1 libegl1 libvulkan1
  fonts-dejavu-core)
opts=(-o "Dir::Etc::sourcelist=$sources" -o Dir::Etc::sourceparts=-
  -o Acquire::Retries=1 -o Acquire::http::Timeout=12 -o Acquire::https::Timeout=12
  -o APT::Update::Error-Mode=any)
for mirror in https://archive.ubuntu.com/ubuntu https://mirrors.edge.kernel.org/ubuntu; do
  printf 'deb [signed-by=/usr/share/keyrings/ubuntu-archive-keyring.gpg] %s noble main restricted universe multiverse\n' "$mirror" > "$sources"
  for suite in noble-updates noble-security; do
    printf 'deb [signed-by=/usr/share/keyrings/ubuntu-archive-keyring.gpg] %s %s main restricted universe multiverse\n' "$mirror" "$suite" >> "$sources"
  done
  echo "Attempting signed Ubuntu dependency download from $mirror"
  if sudo timeout --kill-after=10s 100s apt-get "${opts[@]}" update &&
     sudo timeout --kill-after=10s 240s apt-get "${opts[@]}" install -y --no-install-recommends --download-only "${packages[@]}"; then
    # No timeout on dpkg mutation. All required downloads must already be present.
    sudo env DEBIAN_FRONTEND=noninteractive apt-get "${opts[@]}" install -y --no-install-recommends --no-download "${packages[@]}"
    echo "Linux runtime and desktop prerequisites installed"
    exit 0
  fi
  echo "::warning::Ubuntu mirror download failed or exceeded its deadline: $mirror"
done
echo "::error::Both signed Ubuntu mirrors failed to provide the desktop prerequisites"
exit 1
