# Axioven for VS Code

Edit implementations and specifications in the same project. The extension adds syntax highlighting, live project diagnostics, document formatting, public symbols and a source debugger.

## Setup

Use a trusted local folder on macOS or Linux. Install the matching Axioven 0.7 CLI first. From the repository root, run `cargo install --path crates/axioven-cli --locked` or build the workspace and point the user setting `axioven.executablePath` at the absolute executable path. Leave it empty to use axioven on PATH. Reload the editor after changing it. The CLI is separate from the extension.

Install the local VSIX with **Extensions → Install from VSIX**. Open a folder containing axioven.toml. Open a .axv or .spec.axv file to start the language service. Use **Format Document** to format a valid project buffer and **Go to Symbol in Editor** to navigate public declarations. The service uses unsaved text. It never runs the application.

## Debugging

Open the bank example as a workspace and choose **Run and Debug → Axioven**. Set a breakpoint on the line containing `ensures result == balance - amount`. Continue to that line and inspect result in Locals. The debugger runs saved code. It summarizes aggregate values and hides protected data.

```json
{
  "version": "0.2.0",
  "configurations": [
    {
      "type": "axioven",
      "request": "launch",
      "name": "Debug project",
      "project": "${workspaceFolder}",
      "stopOnEntry": true
    }
  ]
}
```

The debugger supports continue, step into, step over, step out and disconnect while paused. Use the interpreter for debugging. Native executables and WASI modules are outside the current adapter.

## Development

From the repository root, run `cargo build --workspace`, then `npm ci --prefix editors/vscode --ignore-scripts`. Run `node tools/test-vscode.mjs` with code on PATH or set VSCODE_BIN to its executable. The integration harness creates its own profile, extension directory and sample workspace.

To package the extension, run `npx @vscode/vsce@4.1.1 package --out ../../target/axioven-0.7.0.vsix` inside editors/vscode. From the repository root, build the release CLI with `cargo build --release --workspace --locked`. Run `node tools/test-vscode.mjs --packaged` to test the extracted VSIX with the release CLI. Both host tests use an isolated window with trust prompts disabled for the copied bank fixture only.
