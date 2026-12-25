//! Installing what needs more than one command.

/// The newest long-term version from nodejs.org, checked against its published sums.
pub const NODE: &str = r#"V=$(curl -fsSL https://nodejs.org/dist/index.json | tr '}' '\n' | grep -v '"lts":false' | grep -o '"version":"v[^"]*' | head -1 | cut -d'"' -f4)
F=node-$V-linux-$(dpkg --print-architecture | sed s/amd64/x64/).tar.gz
cd /tmp
pkg libatomic1
echo "Fetching Node.js $V"
curl -fL --progress-bar -o "$F" "https://nodejs.org/dist/$V/$F"
curl -fsSL "https://nodejs.org/dist/$V/SHASUMS256.txt" | grep " $F\$" | sha256sum -c -
tar -xzf "$F" -C /usr/local --strip-components=1 --no-same-owner
rm "$F"
echo "node $(node -v), npm $(npm -v)""#;
pub const NODE_GONE: &str =
    "rm -rf /usr/local/bin/node /usr/local/bin/npm /usr/local/bin/npx /usr/local/bin/corepack \
/usr/local/lib/node_modules /usr/local/include/node /usr/local/share/doc/node; \
find /usr/local/bin -xtype l -delete";
pub const RUST: &str = "pkg build-essential\ncurl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal";
/// llama.cpp's own build for this processor.
pub const LLAMA: &str = r#"A=$(dpkg --print-architecture | sed s/amd64/x64/)
U=$(curl -fsSL "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10" | grep -o "https://[^\"]*bin-ubuntu-$A.tar.gz" | head -1)
pkg libgomp1 libssl3t64
echo "Fetching $U"
mkdir -p /opt/llama
curl -fL --progress-bar "$U" | tar -xz -C /opt/llama --strip-components=1 --no-same-owner
for f in /opt/llama/llama-*; do ln -sf "$f" /usr/local/bin/; done
echo "For example: llama-server -hf ggml-org/gemma-3-270m-it-GGUF""#;
/// PowerPoint comes from PyPI; everything it needs is taken from the system, ready built.
pub const OFFICE: &str = "pkg python3 python3-pip python3-docx python3-openpyxl python3-xlsxwriter python3-pil python3-lxml\npy python-pptx";
pub const OFFICE_GONE: &str =
    "pip uninstall -y python-pptx\nnopkg python3-docx python3-openpyxl python3-xlsxwriter";
/// LaTeX in one program, which loads the packages a document names when it needs them.
pub const LATEX: &str = r#"case $(dpkg --print-architecture) in
arm64) A=aarch64; S=b10954a95404f3ab2328d2fa59a5ebab8e657f893fab096f98be8db7c0c979b8 ;;
amd64) A=x86_64; S=8533d07f9ccbd7a65824b9e0459041bca34af1eb33daba48f59215593753a3b7 ;;
*) echo "There is no LaTeX for this processor"; exit 1 ;;
esac
F=tectonic-0.17.0-$A-unknown-linux-musl.tar.gz
cd /tmp
pkg ca-certificates poppler-utils
echo "Fetching Tectonic 0.17.0"
curl -fL --progress-bar -o "$F" "https://github.com/tectonic-typesetting/tectonic/releases/download/tectonic%400.17.0/$F"
echo "$S  $F" | sha256sum -c -
tar -xzf "$F" -C /usr/local/bin --no-same-owner tectonic
rm "$F"
tectonic --version"#;
pub const LATEX_GONE: &str = "rm -rf /usr/local/bin/tectonic /root/.cache/Tectonic";
