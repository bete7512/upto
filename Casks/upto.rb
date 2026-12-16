# Homebrew cask for Upto. Updated by the release workflow; do not edit by hand.
#   brew tap bete7512/upto https://github.com/bete7512/upto
#   brew trust --cask bete7512/upto/upto
#   brew install --cask bete7512/upto/upto
cask "upto" do
  arch arm: "aarch64", intel: "x64"

  version "0.1.1"
  sha256 arm:   "1e263c482a5cfd55a8eda7b4b22892a80ebc79188630fa5fc8c3ad679fded273",
         intel: "2e95a2e562ef8fc5fd8627206d88fe561e5cb85015c85b34e6adb6968de7fcb1"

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
    "~/Library/LaunchAgents/io.github.bete7512.upto.plist",
    "~/Library/WebKit/io.github.bete7512.upto",
  ]
end
