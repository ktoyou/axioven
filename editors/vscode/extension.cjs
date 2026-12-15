const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");
const path = require("node:path");

let client;
async function activate(context) {
  if (!vscode.workspace.isTrusted) return;
  const setting = vscode.workspace
    .getConfiguration("axioven")
    .inspect("executablePath");
  const executable = setting?.globalValue || "axioven";
  if (setting?.globalValue && !path.isAbsolute(executable)) {
    throw new Error(
      "Set axioven.executablePath to an absolute path or leave it empty.",
    );
  }

  const watch = vscode.workspace.createFileSystemWatcher(
    "**/{*.axv,axioven.toml}",
  );
  context.subscriptions.push(
    watch,
    vscode.debug.registerDebugAdapterDescriptorFactory("axioven", {
      createDebugAdapterDescriptor() {
        return new vscode.DebugAdapterExecutable(executable, ["debug"]);
      },
    }),
    vscode.debug.registerDebugConfigurationProvider("axioven", {
      resolveDebugConfiguration(folder, configuration) {
        if (
          !configuration.type &&
          folder &&
          vscode.window.activeTextEditor?.document.languageId === "axioven"
        ) {
          return {
            type: "axioven",
            request: "launch",
            name: "Debug project",
            project: folder.uri.fsPath,
            stopOnEntry: true,
          };
        }
        return configuration;
      },
    }),
  );
  client = new LanguageClient(
    "axioven",
    "Axioven",
    { command: executable, args: ["lsp"] },
    {
      documentSelector: [{ scheme: "file", language: "axioven" }],
      synchronize: { fileEvents: watch },
    },
  );
  await client.start();
}

async function deactivate() {
  if (client) await client.stop();
}
module.exports = { activate, deactivate };
