#!/bin/sh
# Installs sowa, the compiler of the Sowa language (https://sowalang.org):
#
#   curl -fsSL https://sowalang.org/install | sh
#
# It downloads one program from https://github.com/sowalang/sowa/releases, checks its SHA-256 and puts it in
# ~/.local/bin. It changes nothing else, does not need sudo and sends no data. To update, run it again.
# To uninstall, delete ~/.local/bin/sowa.
#
#   SOWA_VERSION=v0.3.0         installs this release instead of the newest one
#   SOWA_INSTALL_DIR=/some/dir  installs to another directory

set -eu

releases=https://github.com/sowalang/sowa/releases
source_help="To build it yourself, see https://github.com/sowalang/sowa/blob/main/compiler/README.md"

fail() {
  echo "sowa was not installed: $1" >&2
  echo "$source_help" >&2
  exit 1
}

# The name of the file for this computer, e.g. macos-arm64.
platform() {
  arch=$(uname -m)
  case $(uname -s) in
    Darwin)
      os=macos
      # A terminal running under Rosetta says x86_64 on Apple Silicon too.
      if [ "$(sysctl -n hw.optional.arm64 2> /dev/null)" = 1 ]; then arch=arm64; fi
      ;;
    Linux)
      os=linux
      for musl in /lib/ld-musl-*; do
        if [ -e "$musl" ]; then fail "there is no ready file for Linux with musl, such as Alpine."; fi
      done
      ;;
    *) fail "there are ready files only for macOS and Linux. On Windows, use WSL." ;;
  esac
  case $arch in
    arm64 | aarch64) arch=arm64 ;;
    x86_64 | amd64) arch=x86_64 ;;
    *) fail "there is no ready file for the $arch processor." ;;
  esac
  echo "$os-$arch"
}

# The command that adds the directory to PATH for good, for the shell the user works in.
path_help() {
  case ${SHELL:-} in
    */fish) echo "  fish_add_path \"$1\"" ;;
    */zsh) echo "  echo 'export PATH=\"$1:\$PATH\"' >> ~/.zshrc && exec zsh" ;;
    */bash)
      if [ "$(uname -s)" = Darwin ]; then rc=.bash_profile; else rc=.bashrc; fi
      echo "  echo 'export PATH=\"$1:\$PATH\"' >> ~/$rc && exec bash -l"
      ;;
    *) echo "  export PATH=\"$1:\$PATH\"" ;;
  esac
}

# Everything is in functions, so an interrupted download of this script runs nothing.
main() {
  name=$(platform)
  file=sowa-$name.tar.gz
  if [ -n "${SOWA_VERSION:-}" ]; then
    from=$releases/download/$SOWA_VERSION
  else
    from=$releases/latest/download
  fi
  # Another source, for testing the files before they are released.
  from=${SOWA_DOWNLOAD:-$from}
  dir=${SOWA_INSTALL_DIR:-$HOME/.local/bin}

  mkdir -p "$dir" || fail "cannot create $dir."
  tmp=$(mktemp -d "$dir/.sowa-install.XXXXXX") || fail "cannot write to $dir."
  trap 'rm -rf "$tmp"' EXIT
  trap 'exit 1' HUP INT TERM

  echo "Downloading sowa for $name"
  for f in "$file" "$file.sha256"; do
    curl -fsSL --retry 3 --proto-redir =https -o "$tmp/$f" "$from/$f" || fail "cannot download $from/$f"
  done
  if command -v sha256sum > /dev/null; then sum=sha256sum; else sum="shasum -a 256"; fi
  (cd "$tmp" && $sum -c "$file.sha256" > /dev/null 2>&1) || fail "the SHA-256 of $file does not match."

  tar -xzf "$tmp/$file" -C "$tmp" sowa || fail "cannot unpack $file."
  version=$("$tmp/sowa" --version) || fail "the program does not start on this system."
  mv -f "$tmp/sowa" "$dir/sowa" || fail "cannot write $dir/sowa."
  echo "$version is installed in $dir/sowa"

  found=$(command -v sowa || true)
  if [ -z "$found" ]; then
    echo
    echo "Your shell does not look for programs in $dir yet. To add it, run:"
    path_help "$dir"
  elif [ "$found" != "$dir/sowa" ]; then
    echo
    echo "Note: the command sowa still runs another file, $found"
  fi
  echo
  echo "Try it:"
  echo "  git clone https://github.com/sowalang/sowa"
  echo "  sowa run sowa/examples/hello"
}

main
