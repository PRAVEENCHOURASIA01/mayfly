class Mayfly < Formula
  desc "Disposable private desktop sessions whose only path out is the Tor network"
  homepage "https://github.com/PRAVEENCHOURASIA01/mayfly"
  url "https://github.com/PRAVEENCHOURASIA01/mayfly/releases/download/v0.1.0/arm64-mayfly-aarch64-apple-darwin"
  version "0.1.0"
  sha256 "d035e1b08b595831640581dc60add1c5a8b2a3cb4d1c94e28ed72eed24623581"
  license "GPL-3.0-or-later"

  depends_on arch: :arm64
  depends_on :macos
  depends_on "qemu"

  def install
    bin.install "arm64-mayfly-aarch64-apple-darwin" => "mayfly"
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
    assert_match "mayfly", shell_output("#{bin}/mayfly --version")
  end
end
