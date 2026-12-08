# Julka

Desktop app that orchestrates coding agents (Claude Code, Codex, Gemini) across multiple accounts.

## Install

### 1. Prerequisites (once)

**macOS**

```sh
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
brew install node pnpm
cargo install cargo-llvm-cov
```

**Windows**

1. [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/): select **Desktop development with C++**.
2. [Rust](https://rustup.rs): run `rustup-init.exe`, keep the defaults.
3. Node and pnpm:
   ```powershell
   winget install OpenJS.NodeJS.LTS pnpm.pnpm
   ```
4. WebView2 is already included in Windows 10/11.

### 2. Get the project

```sh
git clone https://github.com/MultimodLabs/julka.git
cd julka
pnpm install
```

`pnpm install` also installs the git hooks. The right Rust version is installed automatically on the first build (`rust-toolchain.toml`).

### 3. Run

```sh
pnpm dev
```

The first build takes a few minutes. The next ones are fast.

## Contributing

Read [AGENTS.md](AGENTS.md): stack, architecture, commands and team rules.
