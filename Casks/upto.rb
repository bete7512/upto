# Homebrew cask for Upto. Updated by the release workflow; do not edit by hand.
#   brew tap bete7512/upto https://github.com/bete7512/upto
#   brew trust --cask bete7512/upto/upto
#   brew install --cask bete7512/upto/upto
cask "upto" do
  arch arm: "aarch64", intel: "x64"

  version "0.1.0"
  sha256 arm:   "62f31d714d6fc24d1e1292e6d7238b5aea57f2d79c3eb14407994baabf632a6d",
         intel: "f1491139235f9f339ed5a555a79aaf6a91421e48882a39228978362d0c1c98a8"

  url "https://github.com/bete7512/upto/releases/download/v#{version}/Upto_#{version}_#{arch}.dmg"
  name "Upto"
  desc "Private, local timeline of your computer use"
  homepage "https://github.com/bete7512/upto"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on :macos

  app "Upto.app"
  binary "#{appdir}/Upto.app/Contents/MacOS/upto"

  # Upto is ad-hoc signed, not notarized yet.
  postflight_steps do
    run "/usr/bin/xattr", args: ["-dr", "com.apple.quarantine", "{{appdir}}/Upto.app"], must_succeed: false
  end

  zap trash: [
    "~/Library/Application Support/upto",
    "~/Library/Caches/io.github.bete7512.upto",
    "~/Library/WebKit/io.github.bete7512.upto",
  ]
end
