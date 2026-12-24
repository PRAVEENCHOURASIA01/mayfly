import json
import sys
from pathlib import Path

RELEASES = "https://github.com/PRAVEENCHOURASIA01/mayfly/releases"
TARGET = "aarch64-apple-darwin"
FORMULA = """class Mayfly < Formula
  desc "Disposable private desktop sessions whose only path out is the Tor network"
  homepage "https://github.com/PRAVEENCHOURASIA01/mayfly"
  url "{releases}/download/v{version}/arm64-mayfly-{target}"
  version "{version}"
  sha256 "{sha256}"
  license "GPL-3.0-or-later"

  depends_on arch: :arm64
  depends_on :macos
  depends_on "qemu"

  def install
    bin.install "arm64-mayfly-{target}" => "mayfly"
    chmod 0755, bin/"mayfly"
    generate_completions_from_executable(bin/"mayfly", "completions")
    (buildpath/"manual").mkpath
    system bin/"mayfly", "manual", buildpath/"manual"
    man1.install Dir[buildpath/"manual/*.1"]
  end

  def caveats
    <<~TEXT
      Download the system images once, before the first session:
        mayfly update --direct
      This first download does not use the Tor network, so your network can see it.

      Before you remove this formula, `mayfly uninstall` removes the images.
      Mayfly is not independently audited.
    TEXT
  end

  test do
    assert_match "mayfly", shell_output("#{{bin}}/mayfly --version")
  end
end
"""


def main():
    if len(sys.argv) not in (3, 4):
        raise SystemExit("usage: make_formula.py <arm64-manifest.json> <formula.rb> [test-server]")
    manifest = json.loads(Path(sys.argv[1]).read_text())
    program = manifest["programs"].get(TARGET)
    if program is None:
        raise SystemExit(f"{sys.argv[1]} has no program for {TARGET}")
    releases = sys.argv[3] if len(sys.argv) == 4 else RELEASES
    text = FORMULA.format(releases=releases, version=manifest["version"], target=TARGET, sha256=program["sha256"])
    formula = Path(sys.argv[2])
    formula.parent.mkdir(parents=True, exist_ok=True)
    formula.write_text(text)


if __name__ == "__main__":
    main()
