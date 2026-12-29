class GraftLang < Formula
  desc "Small compiled language for programs written by AI agents"
  homepage "https://github.com/tranhoangtu-it/graft-lang"
  url "https://github.com/tranhoangtu-it/graft-lang/releases/download/v@VERSION@/graft-linux-x86_64.tar.gz"
  sha256 "@SHA_LINUX@"
  license "MIT"

  # Graft has no macOS or ARM build.
  depends_on arch: :x86_64
  depends_on :linux

  def install
    bin.install "graft"
  end

  test do
    (testpath/"hello.gft").write("fn main() { print(\"hello\"); }\n")
    assert_equal "hello\n", shell_output("#{bin}/graft run hello.gft")
  end
end
