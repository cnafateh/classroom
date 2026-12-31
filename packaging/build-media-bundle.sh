#!/usr/bin/env bash
set -euo pipefail

# Run from the repo root with the source media Compose files active.
destination="${1:?Pass the output directory}"
version="$(sed -n 's/^version = "\([0-9.]*\)"$/\1/p' Cargo.toml)"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
app_source="${CLASSROOM_IMAGE:-classroom:local}"
livekit_source="$(docker compose config --images livekit)"
app_image="classroom:$version"
livekit_image="classroom-livekit:$version"
name=classroom-media-linux-amd64
mkdir -p "$destination/$name"
bundle="$destination/$name"

platforms="$(docker image inspect --format '{{.Os}}/{{.Architecture}}' "$app_source" "$livekit_source")"
if [[ "$platforms" != $'linux/amd64\nlinux/amd64' ]]; then
  printf 'The media package requires two Linux amd64 images. Found %s\n' "$platforms" >&2
  exit 1
fi
docker image tag "$app_source" "$app_image"
docker image tag "$livekit_source" "$livekit_image"
docker image save "$app_image" "$livekit_image" | gzip -n > "$bundle/images.tar.gz"
cp compose.yml compose.media.yml compose.bridge.yml LICENSE "$bundle"
cp packaging/compose.package.yml packaging/INSTALL.md packaging/INSTALL.fa.md "$bundle"
sed "s|^CLASSROOM_IMAGE=.*|CLASSROOM_IMAGE=$app_image|" .env.example > "$bundle/.env.example"
printf '\nCLASSROOM_PACKAGE_LIVEKIT_IMAGE=%s\n' "$livekit_image" >> "$bundle/.env.example"
(
  cd "$destination"
  tar -czf "$name.tar.gz" "$name"
  sha256sum "$name.tar.gz" > "$name.tar.gz.sha256"
)
